//! Yahoo Finance. Its interface is not documented and may change: every field used is checked.

mod quote;

use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use portfolio_core::{
    PriceHistory, PriceRequest,
    domain::{Amount, AssetKind, Currency, Listing, Name, Rate, Source, Split},
};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    Error, Found, Result,
    http::{Server, encode},
    number::{price, ratio},
    text,
};

pub(crate) use quote::quote;

const EUR_USD: &str = "EURUSD=X";
/// Volatility that the prices of options expect for the S&P 500, published by Cboe.
const VIX: &str = "^VIX";
const DAILY: &str = "1d";
/// Asked for, and not exceeded whatever comes.
const MAX_RESULTS: usize = 10;

#[derive(Deserialize)]
struct SearchAnswer {
    quotes: Vec<Quote>,
}

#[derive(Deserialize)]
struct Quote {
    /// Missing for what is not listed, such as a private company.
    symbol: Option<String>,
    #[serde(rename = "quoteType")]
    kind: Option<String>,
    longname: Option<String>,
    shortname: Option<String>,
    #[serde(rename = "exchDisp")]
    exchange: Option<String>,
}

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
    /// `null` for a listing without any history, even one that is old. If this is missing, nothing
    /// is known about it.
    #[serde(default)]
    first_trade_date: FirstDay,
    #[serde(rename = "longName")]
    long_name: Option<String>,
    short_name: Option<String>,
    regular_market_price: Option<f64>,
    regular_market_time: Option<i64>,
    current_trading_period: Option<TradingPeriods>,
    /// Sessions of each day, for prices during the day.
    #[serde(default)]
    trading_periods: Vec<Vec<Session>>,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct FirstDay(Value);

impl Default for FirstDay {
    fn default() -> Self {
        Self(Value::Bool(false))
    }
}

#[derive(Deserialize)]
struct TradingPeriods {
    regular: Session,
}

/// Start and end of the trade, in seconds.
#[derive(Deserialize)]
struct Session {
    start: i64,
    end: i64,
}

impl Session {
    fn bounds(&self) -> Result<(Timestamp, Timestamp)> {
        let time = |second| Timestamp::from_second(second).map_err(|_| Error::Unexpected);
        Ok((time(self.start)?, time(self.end)?))
    }
}

/// A split and its first day at the exchange.
struct DatedSplit {
    date: Date,
    numerator: NonZeroU32,
    denominator: NonZeroU32,
}

#[derive(Deserialize, Default)]
struct Events {
    #[serde(default)]
    splits: BTreeMap<String, SplitEvent>,
    /// Read one by one: an odd dividend must not cost the prices that come with it.
    #[serde(default)]
    dividends: Value,
}

#[derive(Deserialize)]
struct SplitEvent {
    date: i64,
    numerator: f64,
    denominator: f64,
}

/// Adjusted for later splits, like the closes. `date` is on the ex-dividend date.
#[derive(Deserialize)]
struct DividendEvent {
    date: i64,
    amount: f64,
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

pub(crate) fn search(server: &Server, text: &str) -> Result<Vec<Found>> {
    let mut quotes = find(server, text)?;
    // An ISIN, 12 characters with a digit at the end, gives a single listing. Its name gives those
    // on other exchanges.
    if text.len() == 12
        && text.ends_with(|last: char| last.is_ascii_digit())
        && let [only] = &quotes[..]
        && let Some(name) = only.longname.clone()
    {
        let others = find(server, &name).unwrap_or_default();
        let others = others.into_iter().filter(|other| {
            other.longname.as_ref() == Some(&name) && other.symbol != quotes[0].symbol
        });
        let others: Vec<_> = others.collect();
        quotes.extend(others);
    }
    let mut found = Vec::new();
    for quote in quotes {
        let kind = match quote.kind.as_deref() {
            Some("EQUITY") => AssetKind::Stock,
            Some("ETF") => AssetKind::Etf,
            Some("CRYPTOCURRENCY") => AssetKind::Crypto,
            Some("MUTUALFUND") => AssetKind::Other,
            // Indices, exchange rates, futures and options cannot be held here.
            _ => continue,
        };
        let Some(symbol) = quote.symbol.as_deref().and_then(text::code) else {
            continue;
        };
        let names = [quote.longname, quote.shortname].into_iter().flatten();
        let name = names.filter_map(|name| text::name(&name)).next();
        let name = name.unwrap_or_else(|| symbol.clone());
        let exchange = quote.exchange.as_deref().and_then(text::code);
        // The search only gives the price of a coin in dollars.
        let coin = symbol
            .strip_suffix("-USD")
            .filter(|_| kind == AssetKind::Crypto);
        let euros = coin.map(|coin| (format!("{coin}-EUR"), name.replace(" USD", " EUR")));
        for (ticker, name) in [(symbol, name)].into_iter().chain(euros) {
            let Ok(symbol) = Name::new(&ticker) else {
                continue;
            };
            let source = Source::Yahoo;
            found.push(Found {
                listing: Listing { source, symbol },
                ticker,
                name,
                kind,
                exchange: exchange.clone(),
                currency: None,
                only_current: false,
            });
        }
    }
    // Without them, the results are still useful.
    let details = details(server, &found).unwrap_or_default();
    for item in &mut found {
        if let Some((currency, only_current)) = details.get(&item.ticker) {
            item.currency = Some(currency.clone());
            item.only_current = *only_current;
        }
    }
    let mut seen = BTreeSet::new();
    found.retain(|item| {
        // The one in euros is a guess until its currency confirms it.
        let guessed = item.kind == AssetKind::Crypto && item.ticker.ends_with("-EUR");
        seen.insert(item.ticker.clone()) && (!guessed || item.currency.is_some())
    });
    Ok(found)
}

fn find(server: &Server, text: &str) -> Result<Vec<Quote>> {
    let count = MAX_RESULTS.to_string();
    let query = [("q", text), ("quotesCount", &*count), ("newsCount", "0")];
    let mut answer: SearchAnswer = server.get("/v1/finance/search", &query)?;
    answer.quotes.truncate(MAX_RESULTS);
    Ok(answer.quotes)
}

/// The currency of each listing, and whether it only has a current price.
fn details(server: &Server, found: &[Found]) -> Result<BTreeMap<String, (String, bool)>> {
    if found.is_empty() {
        return Ok(BTreeMap::new());
    }
    let symbols: BTreeSet<_> = found.iter().map(|item| item.ticker.as_str()).collect();
    let symbols = symbols.into_iter().collect::<Vec<_>>().join(",");
    let query = [("symbols", &*symbols), ("range", "1d"), ("interval", "1d")];
    let answer: Value = server.get("/v7/finance/spark", &query)?;
    let results = answer.pointer("/spark/result").and_then(Value::as_array);
    let details = results.into_iter().flatten().filter_map(|result| {
        let chart = result.pointer("/response/0")?;
        let currency = text::code(chart.pointer("/meta/currency")?.as_str()?)?;
        // Said in so many words, unlike in an answer that lacks what it used to have.
        let no_first_day = chart
            .pointer("/meta/firstTradeDate")
            .is_some_and(Value::is_null);
        let only_current = no_first_day && chart.get("timestamp").is_none();
        let symbol = result.get("symbol")?.as_str()?.to_owned();
        Some((symbol, (currency, only_current)))
    });
    Ok(details.collect())
}

pub(crate) fn check(server: &Server, symbol: &str, currency: Currency) -> Result<()> {
    let query = [("range", "1d"), ("interval", DAILY)];
    chart(server, symbol, currency, &query).map(|_| ())
}

pub(crate) fn prices(server: &Server, request: &PriceRequest) -> Result<PriceHistory> {
    let symbol = request.listing.symbol.as_str();
    let (from, today) = (request.from(), request.today);
    let events = "div,split";
    let result = history(server, symbol, request.currency, (from, today), events)?;
    let zone = zone(&result.meta)?;
    let splits = splits(&result, &zone)?.into_iter();
    let splits = splits.map(|split| Split {
        asset: request.asset,
        date: split.date,
        numerator: split.numerator,
        denominator: split.denominator,
    });
    let mut splits: Vec<_> = splits.filter(|split| split.date >= from).collect();
    splits.sort_by_key(|split| split.date);
    Ok(PriceHistory {
        closes: closes(&result, &zone, from, today)?,
        splits,
        dividends: dividends(&result, &zone, from),
        only_current: only_current(&result),
    })
}

/// The name of a listing without history: a price now, no day before, and no first day. One that is
/// new has a first day, and one that stopped has it too.
fn only_current(result: &ChartResult) -> Option<String> {
    let meta = &result.meta;
    let is_so = meta.first_trade_date.0.is_null()
        && result.timestamp.is_empty()
        && meta.regular_market_price.is_some();
    let names = [&meta.long_name, &meta.short_name].into_iter().flatten();
    let name = names.filter_map(|name| text::name(name)).next();
    is_so.then(|| name.unwrap_or_else(|| meta.symbol.clone()))
}

/// Two dividends of the same day are paid together. What makes no sense is left out.
fn dividends(result: &ChartResult, zone: &TimeZone, from: Date) -> BTreeMap<Date, Amount> {
    let mut dividends = BTreeMap::new();
    let events = result.events.dividends.as_object().into_iter().flatten();
    let read = |event: &Value| {
        let event = DividendEvent::deserialize(event).ok()?;
        let amount = price(event.amount).ok()??;
        Some((day(event.date, zone).ok()?, amount))
    };
    for (date, amount) in events.filter_map(|(_, event)| read(event)) {
        if date < from {
            continue;
        }
        let other = dividends
            .get(&date)
            .copied()
            .map_or(Decimal::ZERO, Amount::get);
        let sum = other.checked_add(amount.get()).map(Amount::new);
        if let Some(Ok(sum)) = sum {
            dividends.insert(date, sum);
        }
    }
    dividends
}

fn splits(result: &ChartResult, zone: &TimeZone) -> Result<Vec<DatedSplit>> {
    let events = result.events.splits.values().map(|event| {
        let (numerator, denominator) = ratio(event.numerator, event.denominator)?;
        Ok(DatedSplit {
            date: day(event.date, zone)?,
            numerator,
            denominator,
        })
    });
    events.collect()
}

pub(crate) fn rates(server: &Server, from: Date, today: Date) -> Result<BTreeMap<Date, Rate>> {
    let result = history(server, EUR_USD, Currency::Usd, (from, today), "split")?;
    let closes = closes(&result, &zone(&result.meta)?, from, today)?;
    let rates = closes.into_iter().map(|(date, price)| {
        let rate = Rate::new(price.get()).map_err(|_| Error::Unexpected)?;
        Ok((date, rate))
    });
    rates.collect()
}

/// Closes of the past year of the [`VIX`]. The day in progress is left out: its value still moves.
pub(crate) fn volatility(server: &Server, today: Date) -> Result<BTreeMap<Date, Amount>> {
    let query = [("range", "1y"), ("interval", DAILY)];
    let result = chart(server, VIX, Currency::Usd, &query)?;
    let zone = zone(&result.meta)?;
    let mut closes = closes(&result, &zone, today.saturating_sub(1.year()), today)?;
    let meta = &result.meta;
    // Without them, nobody knows whether the last value is a close.
    let time = meta.regular_market_time.ok_or(Error::Unexpected)?;
    let periods = meta.current_trading_period.as_ref();
    let session = &periods.ok_or(Error::Unexpected)?.regular;
    // After the close, that time is the one of the close.
    if time < session.end {
        closes.remove(&day(session.start, &zone)?);
    }
    Ok(closes)
}

fn history(
    server: &Server,
    symbol: &str,
    currency: Currency,
    (from, today): (Date, Date),
    events: &str,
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
        ("interval", DAILY),
        ("events", events),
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
    // It can answer with longer intervals than those asked for.
    let interval = query.iter().find(|(name, _)| *name == "interval");
    let is_interval = interval.is_some_and(|(_, asked)| *asked == result.meta.data_granularity);
    if !result.meta.symbol.eq_ignore_ascii_case(symbol) || !is_interval {
        return Err(Error::Unexpected);
    }
    // Not converted: "GBp" is a hundredth of a pound.
    if result.meta.currency != currency.code() {
        let currency = text::code(&result.meta.currency).ok_or(Error::Unexpected)?;
        return Err(Error::Currency(currency));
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
