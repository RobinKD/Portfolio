//! Yahoo Finance. Its interface is not documented and may change: every field used is checked.

use std::collections::BTreeMap;

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use portfolio_core::{
    PriceHistory, PriceRequest,
    domain::{Amount, Currency, Rate, Split},
};
use serde::Deserialize;

use crate::{
    Error, Result,
    http::{Server, encode},
    number::{price, ratio},
};

const EUR_USD: &str = "EURUSD=X";

#[derive(Deserialize)]
struct ChartAnswer {
    chart: Chart,
}

#[derive(Deserialize)]
struct Chart {
    result: (ChartResult,),
}

#[derive(Deserialize)]
struct ChartResult {
    meta: Meta,
    /// Missing if there is no price in the whole range.
    #[serde(default)]
    timestamp: Vec<i64>,
    #[serde(default)]
    events: Events,
    indicators: Indicators,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    currency: String,
    symbol: String,
    exchange_timezone_name: String,
    data_granularity: String,
    regular_market_price: Option<f64>,
    regular_market_time: Option<i64>,
}

#[derive(Deserialize, Default)]
struct Events {
    #[serde(default)]
    splits: BTreeMap<String, SplitEvent>,
}

#[derive(Deserialize)]
struct SplitEvent {
    date: i64,
    numerator: f64,
    denominator: f64,
}

#[derive(Deserialize)]
struct Indicators {
    quote: (Closes,),
}

#[derive(Deserialize)]
struct Closes {
    /// Adjusted for splits but not for dividends, unlike `adjclose`.
    #[serde(default)]
    close: Vec<Option<f64>>,
}

pub(crate) fn prices(server: &Server, request: &PriceRequest) -> Result<PriceHistory> {
    let symbol = request.listing.symbol.as_str();
    let (from, today) = (request.from(), request.today);
    let result = history(server, symbol, request.currency, from, today)?;
    let zone = zone(&result.meta)?;
    let mut splits = Vec::new();
    for event in result.events.splits.values() {
        let (numerator, denominator) = ratio(event.numerator, event.denominator)?;
        splits.push(Split {
            asset: request.asset,
            date: day(event.date, &zone)?,
            numerator,
            denominator,
        });
    }
    splits.retain(|split| split.date >= from);
    splits.sort_by_key(|split| split.date);
    Ok(PriceHistory {
        closes: closes(&result, &zone, from, today)?,
        splits,
    })
}

pub(crate) fn rates(server: &Server, from: Date, today: Date) -> Result<BTreeMap<Date, Rate>> {
    let result = history(server, EUR_USD, Currency::Usd, from, today)?;
    let closes = closes(&result, &zone(&result.meta)?, from, today)?;
    let rates = closes.into_iter().map(|(date, price)| {
        let rate = Rate::new(price.get()).map_err(|_| Error::Unexpected)?;
        Ok((date, rate))
    });
    rates.collect()
}

fn history(
    server: &Server,
    symbol: &str,
    currency: Currency,
    from: Date,
    today: Date,
) -> Result<ChartResult> {
    // A day starts up to 14 hours earlier or 12 hours later elsewhere than in UTC. What is too
    // much is left out below.
    let second = |date: Date| {
        let midnight = TimeZone::UTC.to_timestamp(date.at(0, 0, 0, 0));
        let midnight = midnight.map_err(|_| Error::Unexpected)?;
        Ok(midnight.as_second().to_string())
    };
    let start = second(from.saturating_sub(1.day()))?;
    let end = second(today.saturating_add(2.days()))?;
    let query = [
        ("period1", &*start),
        ("period2", &*end),
        ("interval", "1d"),
        ("events", "split"),
    ];
    chart(server, symbol, currency, &query)
}

fn chart(
    server: &Server,
    symbol: &str,
    currency: Currency,
    query: &[(&str, &str)],
) -> Result<ChartResult> {
    let path = format!("/v8/finance/chart/{}", encode(symbol));
    let answer: ChartAnswer = server.get(&path, query)?;
    let (result,) = answer.chart.result;
    if !result.meta.symbol.eq_ignore_ascii_case(symbol) || result.meta.data_granularity != "1d" {
        return Err(Error::Unexpected);
    }
    // Not converted: "GBp" is a hundredth of a pound.
    if result.meta.currency != currency.code() {
        return Err(Error::Currency(result.meta.currency));
    }
    Ok(result)
}

fn closes(
    result: &ChartResult,
    zone: &TimeZone,
    from: Date,
    today: Date,
) -> Result<BTreeMap<Date, Amount>> {
    let (closes,) = &result.indicators.quote;
    if closes.close.len() != result.timestamp.len() {
        return Err(Error::Unexpected);
    }
    // It can already be tomorrow at the exchange.
    let days = from..=today.saturating_add(1.day());
    let mut prices = BTreeMap::new();
    for (&time, &close) in result.timestamp.iter().zip(&closes.close) {
        let date = day(time, zone)?;
        if let Some(close) = close
            && let Some(price) = price(close)?
            && days.contains(&date)
        {
            prices.insert(date, price);
        }
    }
    // The day in progress may have no close yet.
    let meta = &result.meta;
    if let (Some(time), Some(last)) = (meta.regular_market_time, meta.regular_market_price) {
        let date = day(time, zone)?;
        if let Some(price) = price(last)?
            && days.contains(&date)
        {
            prices.entry(date).or_insert(price);
        }
    }
    Ok(prices)
}

fn zone(meta: &Meta) -> Result<TimeZone> {
    TimeZone::get(&meta.exchange_timezone_name).map_err(|_| Error::Unexpected)
}

/// The day at the exchange.
fn day(second: i64, zone: &TimeZone) -> Result<Date> {
    let time = Timestamp::from_second(second).map_err(|_| Error::Unexpected)?;
    Ok(zone.to_datetime(time).date())
}
