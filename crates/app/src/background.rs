//! Checking the alerts without a window: on Android, in a job of the system (`android.rs`); on Linux, in
//! a process that a timer starts (`linux.rs`).
//!
//! The application can be open at the same time, in this process or another one. So nothing is written
//! before the end, in one step that lasts a moment, and only the file of a portfolio that needs no
//! upgrade is opened. The network is only asked for what the alerts look at.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Write as _},
    path::Path,
    time::{Duration, Instant},
};

use jiff::{Timestamp, ZonedDateTime, civil::Date};
use portfolio_core::{
    Answers, FiredAlert, PriceHistory, PriceRequest, RateRequest, Recorded, Store,
    domain::{AssetId, Currency, Rate},
    replace_file,
};
use portfolio_market::Client;
use serde::{Deserialize, Serialize};

use crate::{
    ApiError, Language, Notice, Notices, store_file,
    update::{Failure, Step, Updated, price_steps, run_step},
};

type Result<T> = std::result::Result<T, ApiError>;

const SETTINGS: &str = "background.json";

/// How long a check asks the sources, besides the end of the last request.
pub const TIME_LIMIT: Duration = Duration::from_secs(120);

/// After this many steps in a row without a network, the others would only take time.
const MAX_OFFLINE: usize = 2;

/// What a check needs to know of the settings of the page, which only the page can read. They are in
/// a file next to the database: a backup or a synchronisation never contains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Whether the user wants checks, and there is something to check.
    pub on: bool,
    pub language: Language,
}

impl Settings {
    pub fn save(self, folder: &Path) -> Result<()> {
        let content = serde_json::to_vec(&self).map_err(|_| ApiError::StoreUnavailable)?;
        replace_file(&folder.join(SETTINGS), |file| Ok(file.write_all(&content)?))
            .map_err(|_| ApiError::StoreUnavailable)
    }

    pub fn remove(folder: &Path) -> Result<()> {
        match fs::remove_file(folder.join(SETTINGS)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(ApiError::StoreUnavailable),
            _ => Ok(()),
        }
    }

    /// Without a file that can be read, the user has asked for nothing.
    pub(crate) fn load(folder: &Path) -> Option<Self> {
        let content = fs::read(folder.join(SETTINGS)).ok()?;
        serde_json::from_slice(&content).ok()
    }
}

/// What starts the checks where the application sets it up itself, on Linux. On Android, the page asks
/// `MainActivity`.
pub trait Schedule: Send + Sync {
    /// Whether this computer can start them.
    fn is_possible(&self) -> bool;
    /// To call again when the application opens: it repairs what is there.
    fn start(&self) -> Result<()>;
    /// Leaves nothing.
    fn stop(&self) -> Result<()>;
}

/// Managed by the application if there is one.
#[expect(missing_debug_implementations, reason = "it holds any implementation")]
pub struct Scheduler(pub Box<dyn Schedule>);

/// How a check ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    /// The checks are off, or no alert is left: the next ones are useless until the application is
    /// opened again.
    Useless,
    /// What to tell the user, often nothing.
    Done(Notices),
    /// The portfolio could not be read or written. The next check is soon, and the application shows
    /// the failure when it is open.
    Failed,
}

/// Checks the alerts of the portfolio in the folder once, with new prices as far as the sources give
/// them within the limit. Nothing is recorded if `is_stopped` before the end.
pub fn check(
    folder: &Path,
    client: &Client,
    now: fn() -> ZonedDateTime,
    limit: Duration,
    is_stopped: &dyn Fn() -> bool,
) -> Checked {
    let Some(settings) = Settings::load(folder).filter(|settings| settings.on) else {
        return Checked::Useless;
    };
    let limits = Limits::new(limit, is_stopped);
    match check_file(folder, client, now, &limits, settings.language) {
        Ok(None) => Checked::Useless,
        Ok(Some(notices)) => Checked::Done(Notices::new(notices, settings.language)),
        Err(_) => Checked::Failed,
    }
}

/// When to stop asking.
pub(crate) struct Limits<'a> {
    started: Instant,
    limit: Duration,
    is_stopped: &'a dyn Fn() -> bool,
}

impl<'a> Limits<'a> {
    pub(crate) fn new(limit: Duration, is_stopped: &'a dyn Fn() -> bool) -> Self {
        Self {
            started: Instant::now(),
            limit,
            is_stopped,
        }
    }

    fn are_reached(&self) -> bool {
        self.started.elapsed() >= self.limit || (self.is_stopped)()
    }
}

/// `None` without any alert to check.
fn check_file(
    folder: &Path,
    client: &Client,
    now: fn() -> ZonedDateTime,
    limits: &Limits<'_>,
    language: Language,
) -> Result<Option<Vec<Notice>>> {
    let database = store_file::database(folder);
    let Some(store) = Store::open_current(&database, Box::new(Timestamp::now))? else {
        // The application upgrades its file when it is opened.
        return Ok(Some(Vec::new()));
    };
    let Some((mut store, answers)) = collect(store, client, now, limits)? else {
        return Ok(None);
    };
    if (limits.is_stopped)() {
        return Ok(Some(Vec::new()));
    }
    record(&mut store, &answers, now().date(), language).map(Some)
}

/// Asks for what the alerts look at, and records nothing. `None` without any alert to check.
pub(crate) fn collect(
    store: Store,
    client: &Client,
    now: fn() -> ZonedDateTime,
    limits: &Limits<'_>,
) -> Result<Option<(Store, Answers)>> {
    let Some(needs) = store.alert_needs(now().date())? else {
        return Ok(None);
    };
    let collected = Collected {
        store,
        now,
        limits,
        wanted: needs.assets,
        answers: RefCell::default(),
    };
    collected.ask(client, &needs.currencies)?;
    let Collected { store, answers, .. } = collected;
    Ok(Some((store, answers.into_inner())))
}

/// Records the answers, checks the alerts in the same step, and returns what to tell.
pub(crate) fn record(
    store: &mut Store,
    answers: &Answers,
    today: Date,
    language: Language,
) -> Result<Vec<Notice>> {
    let fired = store.record_and_check(answers, today)?;
    Ok(notices(store, fired, today, language))
}

/// From now on, no other check tells them: whatever cannot be read is left out of the text.
fn notices(store: &Store, fired: Vec<FiredAlert>, today: Date, language: Language) -> Vec<Notice> {
    if fired.is_empty() {
        return Vec::new();
    }
    let statuses = store.alert_statuses(today).unwrap_or_default();
    let notices = fired.into_iter().map(|FiredAlert { alert, fired }| {
        let status = statuses.iter().find(|status| status.alert.id == alert.id);
        let adjusted = status.and_then(|status| status.adjusted);
        let asset = alert.rule.asset().and_then(|asset| store.asset(asset).ok());
        let name = asset.as_ref().map(|asset| asset.name.as_str());
        Notice::new(&alert, name, adjusted, fired.value, language)
    });
    notices.collect()
}

/// The portfolio as it is, and the answers for it.
struct Collected<'a> {
    store: Store,
    now: fn() -> ZonedDateTime,
    limits: &'a Limits<'a>,
    wanted: BTreeSet<AssetId>,
    answers: RefCell<Answers>,
}

impl Collected<'_> {
    /// Like an update of the interface, for what is wanted. What a source does not give stays as it
    /// is: the rules of the alerts decide whether it is too old.
    fn ask(&self, client: &Client, currencies: &BTreeSet<Currency>) -> Result<()> {
        let rates = currencies.iter();
        let rates = rates.map(|currency| (Step::Rates, currency.code()));
        let prices = price_steps(self)?.into_iter().map(|step| (step, ""));
        let mut offline = 0;
        for (step, currency) in rates.chain(prices) {
            let failures = run_step(self, client, &step, currency);
            let is_offline = failures.is_ok_and(|failures| failures.iter().any(is_offline));
            offline = if is_offline { offline + 1 } else { 0 };
            if offline == MAX_OFFLINE || self.limits.are_reached() {
                break;
            }
        }
        Ok(())
    }
}

/// The only failure that matters here. The answers that count are those recorded, so a step that
/// saved a price and has something to say about it, for the interface, needs nothing more.
fn is_offline(failure: &Failure) -> bool {
    failure.error == ApiError::Offline
}

impl Updated for Collected<'_> {
    fn today(&self) -> Date {
        (self.now)().date()
    }

    fn wants(&self, asset: AssetId) -> bool {
        self.wanted.contains(&asset)
    }

    fn read<T>(&self, read: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        if self.limits.are_reached() {
            return Err(ApiError::SourceUnavailable);
        }
        read(&self.store)
    }

    fn record_prices(&self, request: &PriceRequest, history: &PriceHistory) -> Result<Recorded> {
        let judged = self.store.judge_prices(request, history)?;
        if judged == Recorded::Saved {
            let mut answers = self.answers.borrow_mut();
            answers.prices.push((request.clone(), history.clone()));
        }
        Ok(judged)
    }

    fn record_rates(&self, request: RateRequest, rates: BTreeMap<Date, Rate>) -> Result<Recorded> {
        self.answers.borrow_mut().rates.push((request, rates));
        Ok(Recorded::Saved)
    }
}
