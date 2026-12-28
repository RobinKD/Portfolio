//! Updates of the prices and exchange rates. The interface runs one step after the other, so that it
//! can show how far the update is.
//!
//! The portfolio is never locked while a source answers. The demo asks nothing.

use std::collections::BTreeMap;

use jiff::civil::Date;
use portfolio_core::{
    PriceHistory, PriceRequest, RateRequest, Recorded, Store,
    domain::{Amount, AssetId, Currency, Rate, Source},
};
use portfolio_market::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State, async_runtime::spawn_blocking, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, parse},
};

type Result<T> = std::result::Result<T, ApiError>;

/// The portfolio can change during a request, which is then asked again.
const ATTEMPTS: usize = 3;

/// A part of an update that takes one or a few requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    Prices {
        asset: String,
    },
    /// All coins of CoinGecko, because one request gives their current prices.
    Coins,
    Rates,
}

/// What an update reads the requests from and records the answers in: the open portfolio, or a check
/// in the background.
pub trait Updated {
    fn today(&self) -> Date;

    /// Whether the prices of this asset are asked for.
    fn wants(&self, asset: AssetId) -> bool;

    /// The asset the portfolio is compared with, which needs older prices.
    fn index(&self) -> Option<AssetId> {
        None
    }

    /// Called before each request. An error stops the update.
    fn read<T>(&self, read: impl FnOnce(&Store) -> Result<T>) -> Result<T>;

    fn record_prices(&self, request: &PriceRequest, history: &PriceHistory) -> Result<Recorded>;

    fn record_rates(&self, request: RateRequest, rates: BTreeMap<Date, Rate>) -> Result<Recorded>;
}

/// The open portfolio, with the asset it is compared with.
struct Open<'a> {
    portfolio: &'a Portfolio,
    index: Option<AssetId>,
}

impl<'a> Open<'a> {
    /// `index` comes from the settings of the device. One that cannot be read counts as none: it must
    /// not stop the update of everything else.
    fn new(portfolio: &'a Portfolio, index: Option<&str>) -> Self {
        let index = index.and_then(|id| id.parse().ok());
        Self { portfolio, index }
    }
}

impl Updated for Open<'_> {
    fn today(&self) -> Date {
        self.portfolio.today()
    }

    fn index(&self) -> Option<AssetId> {
        self.index
    }

    fn wants(&self, _asset: AssetId) -> bool {
        true
    }

    fn read<T>(&self, read: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        self.portfolio.with(|store| read(store))
    }

    fn record_prices(&self, request: &PriceRequest, history: &PriceHistory) -> Result<Recorded> {
        self.portfolio
            .with(|store| Ok(store.record_prices(request, history)?))
    }

    fn record_rates(&self, request: RateRequest, rates: BTreeMap<Date, Rate>) -> Result<Recorded> {
        self.portfolio
            .with(|store| Ok(store.record_rates(request, &rates)?))
    }
}

/// What a step could not update, or that its listing has no history. The rest of it is saved.
#[derive(Debug, Serialize)]
pub struct Failure {
    /// `None` for the exchange rates.
    asset: Option<String>,
    pub error: ApiError,
}

/// What an update consists of. `currency` is the one of the results, and `index` the asset the
/// portfolio is compared with, if there is one.
#[command(async)]
pub fn update_steps(
    portfolio: State<'_, Portfolio>,
    currency: &str,
    index: Option<&str>,
) -> Result<Vec<Step>> {
    if portfolio.is_demo() {
        return Err(ApiError::Demo);
    }
    let currency = parse_currency(currency)?;
    let open = Open::new(&portfolio, index);
    let today = open.today();
    let mut steps = Vec::new();
    let request = open.read(|store| Ok(store.rate_request_with(currency, today, open.index)?))?;
    if request.is_some() {
        steps.push(Step::Rates);
    }
    steps.extend(price_steps(&open)?);
    Ok(steps)
}

/// Those for the assets that are asked for.
pub fn price_steps(target: &impl Updated) -> Result<Vec<Step>> {
    let mut links = target.read(|store| Ok(store.links()?))?;
    links.retain(|&asset, _| target.wants(asset));
    let mut steps = Vec::new();
    for (asset, listing) in &links {
        if listing.source == Source::Yahoo {
            let asset = asset.to_string();
            steps.push(Step::Prices { asset });
        }
    }
    if links.values().any(|link| link.source == Source::CoinGecko) {
        steps.push(Step::Coins);
    }
    Ok(steps)
}

#[command]
pub async fn run_update_step<R: Runtime>(
    app: AppHandle<R>,
    step: Step,
    currency: String,
    index: Option<String>,
) -> Result<Vec<Failure>> {
    in_background(app, move |portfolio, client| {
        let open = Open::new(portfolio, index.as_deref());
        run_step(&open, client, &step, &currency)
    })
    .await
}

/// `currency` is the one of the results, for the rates.
pub fn run_step(
    target: &impl Updated,
    client: &Client,
    step: &Step,
    currency: &str,
) -> Result<Vec<Failure>> {
    match step {
        Step::Rates => {
            let updated = parse_currency(currency);
            let updated = updated.and_then(|currency| update_rates(target, client, currency));
            Ok(failure(None, updated).into_iter().collect())
        }
        Step::Prices { asset } => {
            let id = parse(asset, "asset")?;
            let updated = update_prices(target, client, id, None);
            Ok(failure(Some(id), updated).into_iter().collect())
        }
        Step::Coins => update_coins(target, client),
    }
}

/// Runs what can wait for a source outside the threads that answer the other commands.
pub async fn in_background<R: Runtime, T: Send + 'static>(
    app: AppHandle<R>,
    work: impl FnOnce(&Portfolio, &Client) -> Result<T> + Send + 'static,
) -> Result<T> {
    let work = move || {
        let portfolio = app.state::<Portfolio>();
        if portfolio.is_demo() {
            return Err(ApiError::Demo);
        }
        work(&portfolio, &app.state::<Client>())
    };
    // Only a panic gives this error.
    let done = spawn_blocking(work).await;
    done.unwrap_or(Err(ApiError::SourceChanged))
}

/// `last` is the current price, if it is already known.
fn update_prices(
    target: &impl Updated,
    client: &Client,
    asset: AssetId,
    last: Option<(Date, Amount)>,
) -> Result<()> {
    let mut whole = false;
    let index = target.index();
    for _ in 0..ATTEMPTS {
        let today = target.today();
        let request = target.read(|store| Ok(store.price_request_with(asset, today, index)?))?;
        // Deleted or unlinked in the meantime.
        let Some(mut request) = request else {
            return Ok(());
        };
        if whole {
            request = request.whole();
        }
        let history = match last {
            Some((day, price)) if request.needs_only(day) => PriceHistory {
                closes: [(day, price)].into(),
                ..PriceHistory::default()
            },
            _ => client.prices(&request)?,
        };
        match target.record_prices(&request, &history)? {
            Recorded::Saved => {
                let only_current = |name| Err(ApiError::OnlyCurrentPrice { name });
                return history.only_current.map_or(Ok(()), only_current);
            }
            Recorded::WholeNeeded => whole = true,
            Recorded::Outdated => {}
        }
    }
    Ok(())
}

fn update_coins(target: &impl Updated, client: &Client) -> Result<Vec<Failure>> {
    let today = target.today();
    let requests = target.read(|store| {
        let mut requests = Vec::new();
        for (asset, listing) in store.links()? {
            if listing.source == Source::CoinGecko && target.wants(asset) {
                requests.extend(store.price_request_with(asset, today, target.index())?);
            }
        }
        Ok(requests)
    })?;
    // The others need their history, which ends with the current price.
    let known = requests.iter().filter(|request| request.needs_only(today));
    let current = client.current_coins(&known.cloned().collect::<Vec<_>>());
    let failures = requests.iter().filter_map(|request| {
        let updated = match &current {
            Ok(current) => {
                let last = current.get(&request.asset).copied();
                update_prices(target, client, request.asset, last)
            }
            Err(error) => Err(error.clone().into()),
        };
        failure(Some(request.asset), updated)
    });
    Ok(failures.collect())
}

fn update_rates(target: &impl Updated, client: &Client, currency: Currency) -> Result<()> {
    for _ in 0..ATTEMPTS {
        let today = target.today();
        let request =
            target.read(|store| Ok(store.rate_request_with(currency, today, target.index())?))?;
        let Some(request) = request else {
            return Ok(());
        };
        let rates = client.rates(request.from, request.today)?;
        if target.record_rates(request, rates)? == Recorded::Saved {
            return Ok(());
        }
    }
    Ok(())
}

fn failure(asset: Option<AssetId>, updated: Result<()>) -> Option<Failure> {
    let asset = asset.map(|asset| asset.to_string());
    updated.err().map(|error| Failure { asset, error })
}
