//! Checking the alerts about every hour while the window is open, even minimised: the timer then
//! leaves them alone, and the web engine can slow down or suspend a page that nobody sees.
//!
//! This happens in the process of the window. It knows what the user is doing, so nothing is recorded
//! during an update, a synchronisation, a restore or an import, and the page is told what is new.
//! Whatever else checks at the same time, the database lets an alert fire only once.
//!
//! Locks: never take the state while the portfolio is locked.

use std::{
    fmt,
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use jiff::{SignedDuration, Timestamp};
use portfolio_core::Store;
use portfolio_market::Client;
use tauri::{AppHandle, Manager, Runtime, State, command, ipc::Channel};

use super::{Application, Timer};
use crate::{
    ApiError, Language, Notices, Portfolio, Synchroniser,
    background::{self, Limits, Settings, TIME_LIMIT},
    store_file,
};

type Result<T> = std::result::Result<T, ApiError>;

const INTERVAL: SignedDuration = SignedDuration::from_hours(1);

const LONGEST_UPDATE: Duration = Duration::from_secs(60 * 60);

/// How often to look whether it is time. This wait does not go on while the computer sleeps: the
/// network has a moment to come back before the check on waking.
const PAUSE: Duration = Duration::from_secs(60);

/// What the page tells the checks. Managed by Tauri, next to the [`Portfolio`].
pub struct OpenChecks(Mutex<Known>);

struct Known {
    /// Whether the user wants automatic updates.
    automatic: bool,
    /// Since when the page is updating the prices: an alert could fire for a value that never was.
    updating: Option<Instant>,
    /// Number of these updates so far.
    updates: u32,
    /// Time of the last check, or of the last update of everything.
    last: Timestamp,
    /// Told after a check that has something new, with whether prices were fetched.
    page: Option<Channel<bool>>,
}

impl OpenChecks {
    /// The application updates the prices itself when it opens: the first check is an hour later.
    #[must_use]
    pub fn new(opened: Timestamp) -> Self {
        Self(Mutex::new(Known {
            automatic: false,
            updating: None,
            updates: 0,
            last: opened,
            page: None,
        }))
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for OpenChecks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenChecks").finish_non_exhaustive()
    }
}

impl Known {
    /// A page that was suspended in the middle holds the checks for a while only.
    fn is_updating(&self) -> bool {
        self.updating
            .is_some_and(|since| since.elapsed() < LONGEST_UPDATE)
    }

    /// Also if the clock was set back, so that the checks go on. After hours of sleep, once.
    fn is_due(&self, now: Timestamp) -> bool {
        let elapsed = now.duration_since(self.last);
        elapsed >= INTERVAL || elapsed.is_negative()
    }
}

/// Checks from now on, as long as the application is open. Not in the demo.
pub(crate) fn start<R: Runtime>(app: &AppHandle<R>, application: Application) {
    let portfolio = app.state::<Portfolio>();
    app.manage(OpenChecks::new(portfolio.now().timestamp()));
    if portfolio.folder().is_err() {
        return;
    }
    let app = app.clone();
    let timer = Timer::of_user(application);
    thread::spawn(move || {
        loop {
            thread::sleep(PAUSE);
            check_if_due(&app, &timer, &|| is_in_front(&app));
        }
    });
}

/// What the system says: the window has the focus. It does not say whether another one covers it, nor
/// whether the screen is locked.
fn is_in_front<R: Runtime>(app: &AppHandle<R>) -> bool {
    let windows = app.webview_windows();
    let mut windows = windows.values();
    windows.any(|window| {
        window.is_focused().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
    })
}

/// Checks the alerts once if it is time, and tells what fires. Later instead if the user is doing
/// something that changes the data.
pub fn check_if_due<R: Runtime>(app: &AppHandle<R>, timer: &Timer, is_in_front: &dyn Fn() -> bool) {
    let portfolio = app.state::<Portfolio>();
    let checks = app.state::<OpenChecks>();
    let Ok(folder) = portfolio.folder() else {
        return;
    };
    if !checks.known().is_due(portfolio.now().timestamp()) {
        return;
    }
    let updates = checks.known().updates;
    // Those without a window, which can also tell with a notification.
    let without_window = || Settings::load(folder).filter(|settings| settings.on);
    let must_wait = |known: &Known| {
        let is_wanted = known.automatic || without_window().is_some();
        !is_wanted
            || known.is_updating()
            // One that began since may have ended with newer prices than the answers.
            || known.updates != updates
            || portfolio.is_receiving()
            || app.state::<Synchroniser>().is_busy()
    };
    let is_stopped = || must_wait(&checks.known());
    if is_stopped() {
        return;
    }
    let restores = portfolio.restores();
    let limits = Limits::new(TIME_LIMIT, &is_stopped);
    let collected = collect(&portfolio, &app.state::<Client>(), &limits);

    // Held until everything is recorded: an update that starts waits for it.
    let mut known = checks.known();
    if must_wait(&known) {
        return;
    }
    let before = known.last;
    known.last = portfolio.now().timestamp();
    // Nothing to check, or a portfolio that cannot be read, which the page shows.
    let Ok(Some(answers)) = collected else {
        return;
    };
    let has_prices = !answers.prices.is_empty() || !answers.rates.is_empty();
    let settings = without_window();
    let language = settings.map_or(Language::En, |settings| settings.language);
    let today = portfolio.today();
    let recorded = portfolio.with(|store| {
        // The answers are about the portfolio that a backup has replaced.
        if portfolio.restores() != restores {
            return Err(ApiError::ReplacedMeanwhile);
        }
        background::record(store, &answers, today, language)
    });
    if recorded == Err(ApiError::ReplacedMeanwhile) {
        known.last = before;
    }
    let page = known.page.clone();
    drop(known);
    let Ok(fired) = recorded else {
        return;
    };
    if !has_prices && fired.is_empty() {
        return;
    }
    if let Some(page) = page {
        // It fails only without a window.
        let _ = page.send(has_prices);
    }
    if !fired.is_empty() && settings.is_some() && !is_in_front() {
        // Without notifications, they wait in the overview.
        let _ = timer.show(&Notices::new(fired, language));
    }
}

/// What the sources answer for the alerts, or `None` without any to check. It reads the file on its
/// own, so that the commands never wait.
fn collect(
    portfolio: &Portfolio,
    client: &Client,
    limits: &Limits<'_>,
) -> Result<Option<portfolio_core::Answers>> {
    let database = store_file::database(portfolio.folder()?);
    let Some(store) = Store::open_current(&database, Box::new(Timestamp::now))? else {
        return Ok(None);
    };
    let collected = background::collect(store, client, portfolio.clock(), limits)?;
    Ok(collected.map(|(_, answers)| answers))
}

/// Tells the checks whether the user wants automatic updates, and what to call after a check that has
/// something new.
#[command(async)]
pub fn follow_checks(checks: State<'_, OpenChecks>, automatic: bool, interface: Channel<bool>) {
    let mut known = checks.known();
    known.automatic = automatic;
    known.page = Some(interface);
}

/// The page starts an update of the prices. No check records anything until [`end_update`].
#[command(async)]
pub fn begin_update(checks: State<'_, OpenChecks>) {
    let mut known = checks.known();
    known.updating = Some(Instant::now());
    known.updates = known.updates.wrapping_add(1);
}

/// `whole` if everything was updated: the next check is then an hour later.
#[command(async)]
pub fn end_update(portfolio: State<'_, Portfolio>, checks: State<'_, OpenChecks>, whole: bool) {
    let mut known = checks.known();
    known.updating = None;
    if whole {
        known.last = portfolio.now().timestamp();
    }
}
