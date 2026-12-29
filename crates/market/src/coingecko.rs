//! CoinGecko, without a key: few requests per minute, and one year of history.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp, ToSpan, civil::Date, tz::TimeZone};
use portfolio_core::{
    PriceHistory, PriceRequest,
    domain::{Amount, AssetKind, Currency, Listing, Name, Source},
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    Error, FearAndGreed, Found, Result,
    http::{Server, encode},
    number::price,
    quote::{At, Moment, Quote, QuoteTime, Step},
    text,
};

/// Oldest prices it gives without a key.
const MAX_DAYS: i64 = 365;
/// The limit moves on while the request travels.
const MARGIN: SignedDuration = SignedDuration::from_mins(10);
/// Several values, even if one is missing.
const LOOK_BACK: SignedDuration = SignedDuration::from_hours(6);
/// Between the values five minutes apart and those one hour apart.
const SHORT_STEP: SignedDuration = SignedDuration::from_mins(15);
/// The most valuable coins come first; many worthless ones have the same name.
const MAX_COINS: usize = 5;

#[derive(Deserialize)]
struct SearchAnswer {
    coins: Vec<Coin>,
}

#[derive(Deserialize)]
struct Coin {
    id: String,
    name: String,
    symbol: String,
}

#[derive(Deserialize)]
struct ChartAnswer {
    /// Time in milliseconds, and price at that time.
    prices: Vec<(i64, f64)>,
}

#[derive(Deserialize)]
struct GlobalAnswer {
    data: Global,
}

#[derive(Deserialize)]
struct Global {
    updated_at: i64,
    fear_and_greed_index: Index,
}

#[derive(Deserialize)]
struct Index {
    value: u8,
    /// Not needed to understand the value, so it is not checked before.
    #[serde(default)]
    sentiment: Value,
}

/// How late the clock of the user can be.
const LATE_CLOCK: SignedDuration = SignedDuration::from_hours(24);

/// Classes of the index, from <https://docs.coingecko.com/reference/crypto-global>.
const SENTIMENTS: [&str; 5] = ["extreme_fear", "fear", "neutral", "greed", "extreme_greed"];

pub(crate) fn fear_and_greed(server: &Server, now: Timestamp) -> Result<FearAndGreed> {
    let GlobalAnswer { data } = server.get("/api/v3/global", &[])?;
    let Index { value, sentiment } = data.fear_and_greed_index;
    if value > 100 {
        return Err(Error::Unexpected);
    }
    let sentiment = SENTIMENTS.into_iter().find(|&known| sentiment == known);
    let time = Timestamp::from_second(data.updated_at).map_err(|_| Error::Unexpected)?;
    if time.duration_since(now) > LATE_CLOCK {
        return Err(Error::Unexpected);
    }
    Ok(FearAndGreed {
        value,
        sentiment,
        time,
    })
}

/// A coin has a price in every currency: it is found once in euros and once in dollars.
pub(crate) fn search(server: &Server, text: &str) -> Result<Vec<Found>> {
    let answer: SearchAnswer = server.get("/api/v3/search", &[("query", text)])?;
    let mut found = Vec::new();
    for coin in answer.coins.into_iter().take(MAX_COINS) {
        let (Some(id), Some(ticker), Some(name)) = (
            text::code(&coin.id).and_then(|id| Name::new(&id).ok()),
            text::code(&coin.symbol),
            text::name(&coin.name),
        ) else {
            continue;
        };
        for currency in [Currency::Eur, Currency::Usd] {
            found.push(Found {
                listing: Listing {
                    source: Source::CoinGecko,
                    symbol: id.clone(),
                },
                ticker: ticker.clone(),
                name: name.clone(),
                kind: AssetKind::Crypto,
                exchange: None,
                currency: Some(currency.code().to_owned()),
                only_current: false,
            });
        }
    }
    Ok(found)
}

/// Prices of several coins now and their times, by identifier. Unknown ones are left out.
pub(crate) fn current(
    server: &Server,
    ids: &[&str],
    currency: Currency,
) -> Result<BTreeMap<String, (Timestamp, Amount)>> {
    let code = currency.code().to_lowercase();
    let ids = ids.join(",");
    let query = [
        ("ids", &*ids),
        ("vs_currencies", &*code),
        ("include_last_updated_at", "true"),
        ("precision", "full"),
    ];
    let answer: BTreeMap<String, BTreeMap<String, Option<f64>>> =
        server.get("/api/v3/simple/price", &query)?;
    let mut prices = BTreeMap::new();
    for (id, values) in answer {
        // A coin that is no longer traded has no price.
        let value = |key: &str| values.get(key).copied().flatten();
        let (Some(last), Some(time)) = (value(&code), value("last_updated_at")) else {
            continue;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole seconds, checked below"
        )]
        let time = Timestamp::from_second(time as i64).map_err(|_| Error::Unexpected)?;
        if let Some(price) = price(last)? {
            prices.insert(id, (time, price));
        }
    }
    Ok(prices)
}

/// The last price at the moment. A coin is never split, so nothing has to be undone.
///
/// Each value is the price at its own time, unlike the bars of Yahoo. They are five minutes apart
/// for the last day, and one hour before (checked on 2026-12-27).
pub(crate) fn quote(
    server: &Server,
    id: &str,
    currency: Currency,
    moment: &Moment,
) -> Result<Quote> {
    let quote = |time, price: Amount| Quote {
        price: price.get(),
        time,
        before_split: false,
    };
    let limit = match moment.at {
        At::Now => {
            let current = current(server, &[id], currency)?;
            let (time, price) = *current.get(id).ok_or(Error::NotFound)?;
            return Ok(quote(QuoteTime::At(time, Step::Latest), price));
        }
        At::Time(time) => time,
        // The day ends at midnight in UTC. It can be over for the user only.
        At::Close => {
            let midnight = moment.date.saturating_add(1.day()).at(0, 0, 0, 0);
            let midnight = TimeZone::UTC.to_timestamp(midnight);
            midnight.map_err(|_| Error::Unexpected)?.min(moment.now)
        }
    };
    let before = |time: Timestamp, span| time.checked_sub(span).map_err(|_| Error::Unexpected);
    let oldest = before(
        moment.now,
        SignedDuration::from_hours(24 * MAX_DAYS) - MARGIN,
    )?;
    if limit <= oldest {
        return Err(Error::TooOld);
    }
    let start = before(limit, LOOK_BACK)?
        .max(oldest)
        .as_second()
        .to_string();
    let end = limit.as_second().to_string();
    let code = currency.code().to_lowercase();
    let query = [
        ("vs_currency", &*code),
        ("from", &*start),
        ("to", &*end),
        ("precision", "full"),
    ];
    let path = format!("/api/v3/coins/{}/market_chart/range", encode(id));
    let answer: ChartAnswer = server.get(&path, &query)?;
    let mut known = Vec::new();
    for (time, value) in answer.prices {
        let time = Timestamp::from_millisecond(time).map_err(|_| Error::Unexpected)?;
        if let Some(price) = price(value)?
            && time <= limit
        {
            known.push((time, price));
        }
    }
    known.sort_by_key(|(time, _)| *time);
    let &(time, price) = known.last().ok_or(Error::NoPrices)?;
    if moment.at == At::Close && limit < moment.now {
        return Ok(quote(QuoteTime::Close(moment.date), price));
    }
    let step = match &known[..] {
        [.., (previous, _), _] if previous.duration_until(time) < SHORT_STEP => Step::FiveMinutes,
        _ => Step::Hour,
    };
    Ok(quote(QuoteTime::At(time, step), price))
}

/// Its days are those of UTC.
pub(crate) fn day(time: Timestamp) -> Date {
    TimeZone::UTC.to_datetime(time).date()
}

pub(crate) fn prices(server: &Server, request: &PriceRequest) -> Result<PriceHistory> {
    let from = request.from();
    let hours = from.duration_until(request.today).as_hours();
    let days = (hours / 24 + 1).clamp(1, MAX_DAYS).to_string();
    let path = format!(
        "/api/v3/coins/{}/market_chart",
        encode(request.listing.symbol.as_str())
    );
    let code = request.currency.code().to_lowercase();
    let query = [
        ("vs_currency", &*code),
        ("days", &*days),
        ("interval", "daily"),
        ("precision", "full"),
    ];
    let answer: ChartAnswer = server.get(&path, &query)?;
    let days = from..=request.today.saturating_add(1.day());
    let mut closes = BTreeMap::new();
    for (time, value) in answer.prices {
        let time = Timestamp::from_millisecond(time).map_err(|_| Error::Unexpected)?;
        // The price at midnight is the close of the day that ends.
        let before = time
            .saturating_sub(1.millisecond())
            .map_err(|_| Error::Unexpected)?;
        let date = day(before);
        if let Some(price) = price(value)?
            && days.contains(&date)
        {
            closes.insert(date, price);
        }
    }
    Ok(PriceHistory {
        closes,
        ..PriceHistory::default()
    })
}
