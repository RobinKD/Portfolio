//! Updates of the prices and exchange rates. The interface runs one step after the other, so that it
//! can show how far the update is.
//!
//! The portfolio is never locked while a source answers. The demo asks nothing.

use jiff::civil::Date;
use portfolio_core::{
    PriceHistory, Recorded,
    domain::{Amount, AssetId, Source},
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

/// What a step could not update, or that its listing has no history. The rest of it is saved.
#[derive(Debug, Serialize)]
pub struct Failure {
    /// `None` for the exchange rates.
    asset: Option<String>,
    error: ApiError,
}

/// What an update consists of. `currency` is the one of the results.
#[command(async)]
pub fn update_steps(portfolio: State<'_, Portfolio>, currency: &str) -> Result<Vec<Step>> {
    if portfolio.is_demo() {
        return Err(ApiError::Demo);
    }
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    portfolio.with(|store| {
        let links = store.links()?;
        let mut steps = Vec::new();
        if store.rate_request(currency, today)?.is_some() {
            steps.push(Step::Rates);
        }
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
    })
}

#[command]
pub async fn run_update_step<R: Runtime>(
    app: AppHandle<R>,
    step: Step,
    currency: String,
) -> Result<Vec<Failure>> {
    in_background(app, move |portfolio, client| match step {
        Step::Rates => {
            let updated = update_rates(portfolio, client, &currency);
            Ok(failure(None, updated).into_iter().collect())
        }
        Step::Prices { asset } => {
            let id = parse(&asset, "asset")?;
            let updated = update_prices(portfolio, client, id, None);
            Ok(failure(Some(id), updated).into_iter().collect())
        }
        Step::Coins => update_coins(portfolio, client),
    })
    .await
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
    portfolio: &Portfolio,
    client: &Client,
    asset: AssetId,
    last: Option<(Date, Amount)>,
) -> Result<()> {
    let mut whole = false;
    for _ in 0..ATTEMPTS {
        let today = portfolio.today();
        let request = portfolio.with(|store| Ok(store.price_request(asset, today)?))?;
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
        match portfolio.with(|store| Ok(store.record_prices(&request, &history)?))? {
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

fn update_coins(portfolio: &Portfolio, client: &Client) -> Result<Vec<Failure>> {
    let today = portfolio.today();
    let requests = portfolio.with(|store| {
        let mut requests = Vec::new();
        for (asset, listing) in store.links()? {
            if listing.source == Source::CoinGecko {
                requests.extend(store.price_request(asset, today)?);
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
                update_prices(portfolio, client, request.asset, last)
            }
            Err(error) => Err(error.clone().into()),
        };
        failure(Some(request.asset), updated)
    });
    Ok(failures.collect())
}

fn update_rates(portfolio: &Portfolio, client: &Client, currency: &str) -> Result<()> {
    let currency = parse_currency(currency)?;
    for _ in 0..ATTEMPTS {
        let today = portfolio.today();
        let request = portfolio.with(|store| Ok(store.rate_request(currency, today)?))?;
        let Some(request) = request else {
            return Ok(());
        };
        let rates = client.rates(request.from, request.today)?;
        if portfolio.with(|store| Ok(store.record_rates(request, &rates)?))? == Recorded::Saved {
            return Ok(());
        }
    }
    Ok(())
}

fn failure(asset: Option<AssetId>, updated: Result<()>) -> Option<Failure> {
    let asset = asset.map(|asset| asset.to_string());
    updated.err().map(|error| Failure { asset, error })
}
