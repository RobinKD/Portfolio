//! Proposes the price of a purchase or sale from its asset, day and time. Nothing is stored.

use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    domain::{AssetId, Rate},
    rounded_price,
};
use portfolio_market::{Client, Moment, QuoteTime, Step};
use serde::Serialize;
use tauri::{AppHandle, Runtime, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, date as parse_date, decimal_text, parse, time},
    update::in_background,
};

type Result<T> = std::result::Result<T, ApiError>;

/// Weekends and holidays have no rate: the last one before them is that of the day.
const LAST_RATES: i32 = 7;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    price: String,
    currency: &'static str,
    /// Day of the price: where the user is with a time, at the exchange without.
    date: String,
    /// `None` for the close of the day.
    time: Option<String>,
    precision: &'static str,
    /// Whether the source reports a split since then, whose effect on the price was undone.
    before_split: bool,
    /// The price before its conversion, if it needed one.
    converted: Option<Converted>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Converted {
    price: String,
    currency: &'static str,
    usd_per_eur: String,
    rate_date: String,
}

/// The last price of a linked asset at a moment, in one of the currencies.
#[command]
pub async fn propose_price<R: Runtime>(
    app: AppHandle<R>,
    asset: String,
    date: String,
    at: Option<String>,
    currency: String,
) -> Result<Proposal> {
    in_background(app, move |portfolio, client| {
        let asset: AssetId = parse(&asset, "asset")?;
        let (date, at) = (parse_date(&date)?, time(at)?);
        let currency = parse_currency(&currency)?;
        let now = portfolio.now();
        let moment = Moment::new(date, at, &now)?;
        let (own_currency, listing) = portfolio
            .with(|store| Ok((store.asset(asset)?.currency, store.links()?.remove(&asset))))?;
        let listing = listing.ok_or(ApiError::NotFound { entity: "link" })?;

        let quote = client.quote(&listing, own_currency, &moment)?;
        let mut price = quote.price;
        let mut converted = None;
        if currency != own_currency {
            let (rate_date, rate) = rate_of(portfolio, client, date)?;
            converted = Some(Converted {
                price: decimal_text(rounded_price(price)),
                currency: own_currency.code(),
                usd_per_eur: decimal_text(rate.get()),
                rate_date: rate_date.to_string(),
            });
            price = rate.exchange(price, own_currency)?;
        }
        let (date, time, precision) = match quote.time {
            QuoteTime::Close(date) => (date, None, "day"),
            QuoteTime::At(time, step) => {
                let time = now.time_zone().to_datetime(time);
                let precision = match step {
                    Step::Latest => "latest",
                    Step::Minute => "minute",
                    Step::FiveMinutes => "five_minutes",
                    _ => "hour",
                };
                let minute = time.strftime("%H:%M").to_string();
                (time.date(), Some(minute), precision)
            }
        };
        Ok(Proposal {
            price: decimal_text(rounded_price(price)),
            currency: currency.code(),
            date: date.to_string(),
            time,
            precision,
            before_split: quote.before_split,
            converted,
        })
    })
    .await
}

/// The exchange rate of the day: the one in the portfolio, or else from the source. If the source
/// does not answer, the last one in the portfolio is good enough for a proposal.
fn rate_of(portfolio: &Portfolio, client: &Client, date: Date) -> Result<(Date, Rate)> {
    let from = date.saturating_sub(LAST_RATES.days());
    let stored = portfolio.with(|store| Ok(store.exchange_rates()?))?;
    let stored = stored
        .iter()
        .filter(|rate| (from..=date).contains(&rate.date));
    let stored = stored.max_by_key(|rate| rate.date);
    let stored = stored.map(|rate| (rate.date, rate.usd_per_eur));
    if let Some(rate) = stored.filter(|(day, _)| *day == date) {
        return Ok(rate);
    }
    match client.rates(from, date) {
        Ok(rates) => {
            // The source can add the day after, which has begun elsewhere.
            let last = rates
                .range(..=date)
                .next_back()
                .map(|(&date, &rate)| (date, rate));
            last.or(stored).ok_or(ApiError::NoRate)
        }
        Err(error) => stored.ok_or_else(|| error.into()),
    }
}
