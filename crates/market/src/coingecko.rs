//! CoinGecko, without a key: few requests per minute, and one year of history.

use std::collections::BTreeMap;

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use portfolio_core::{
    PriceHistory, PriceRequest,
    domain::{Amount, AssetKind, Currency, Listing, Name, Source},
};
use serde::Deserialize;

use crate::{
    Error, Found, Result,
    http::{Server, encode},
    number::price,
    text,
};

/// Oldest prices it gives without a key.
const MAX_DAYS: i64 = 365;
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
            });
        }
    }
    Ok(found)
}

/// Prices of several coins now, by identifier. Unknown ones are left out.
pub(crate) fn current(
    server: &Server,
    ids: &[&str],
    currency: Currency,
) -> Result<BTreeMap<String, (Date, Amount)>> {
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
            prices.insert(id, (TimeZone::UTC.to_datetime(time).date(), price));
        }
    }
    Ok(prices)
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
        let date = TimeZone::UTC.to_datetime(before).date();
        if let Some(price) = price(value)?
            && days.contains(&date)
        {
            closes.insert(date, price);
        }
    }
    Ok(PriceHistory {
        closes,
        splits: Vec::new(),
    })
}
