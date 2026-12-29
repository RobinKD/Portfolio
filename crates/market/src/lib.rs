//! Client of the services that prices and exchange rates come from: Yahoo Finance and CoinGecko.
//!
//! Only the text of a search, symbols, dates and times leave the device. What comes back is not trusted:
//! an answer that does not look exactly as expected is refused as a whole, never guessed.

mod coingecko;
mod http;
mod number;
mod quote;
mod text;
mod yahoo;

use std::{collections::BTreeMap, time::Duration};

use jiff::{Timestamp, civil::Date};
use portfolio_core::{
    PriceHistory, PriceRequest,
    domain::{Amount, AssetId, AssetKind, Currency, Listing, Rate, Source},
};

use http::Server;

pub use quote::{Moment, Quote, QuoteTime, Step};

const YAHOO: &str = "https://query1.finance.yahoo.com";
const COINGECKO: &str = "https://api.coingecko.com";
/// For a whole answer, however slowly it comes.
const TIMEOUT: Duration = Duration::from_secs(20);

pub type Result<T> = std::result::Result<T, Error>;

/// Why a source gave nothing usable. The texts name neither the request nor the answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("the source cannot be reached securely")]
    Offline,
    #[error("the source asks to wait")]
    Throttled,
    #[error("the source has a problem")]
    Unavailable,
    #[error("the source does not know this listing")]
    NotFound,
    #[error("the source has no price for these days")]
    NoPrices,
    #[error("the source no longer has prices this old")]
    TooOld,
    #[error("the moment is in the future")]
    Future,
    /// Neither the currency asked for nor one that could be converted.
    #[error("the prices are in {0}")]
    Currency(String),
    #[error("the source answered in an unexpected way")]
    Unexpected,
}

/// A listing found by a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub listing: Listing,
    /// Symbol to show, which is not always what the source uses.
    pub ticker: String,
    pub name: String,
    pub kind: AssetKind,
    pub exchange: Option<String>,
    /// Code the source gives, such as `EUR`, or `GBp` for pence. `None` if it is not known.
    pub currency: Option<String>,
    /// The source gives its current price and no other: its charts would stay empty.
    pub only_current: bool,
}

/// How nervous or confident those who trade cryptocurrencies are, according to CoinGecko.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FearAndGreed {
    /// From 0, fear, to 100, greed.
    pub value: u8,
    /// The class the source gives, as its code. `None` for one that is not known here.
    pub sentiment: Option<&'static str>,
    pub time: Timestamp,
}

/// Both sources. Requests block, one answer at a time.
#[derive(Debug)]
pub struct Client {
    yahoo: Server,
    coingecko: Server,
    /// For the mood of the markets, which never delays the prices.
    yahoo_extras: Server,
    coingecko_extras: Server,
}

impl Default for Client {
    fn default() -> Self {
        Self::with_servers(YAHOO, COINGECKO, TIMEOUT)
    }
}

impl Client {
    /// Asks other servers, to test without the real ones. Only then can an address be plain HTTP.
    #[must_use]
    pub fn with_servers(yahoo: &str, coingecko: &str, timeout: Duration) -> Self {
        let (yahoo, coingecko) = (Server::new(yahoo, timeout), Server::new(coingecko, timeout));
        Self {
            yahoo_extras: yahoo.for_extras(),
            coingecko_extras: coingecko.for_extras(),
            yahoo,
            coingecko,
        }
    }

    /// Finds listings by name, symbol or ISIN. Those the application cannot use because of their
    /// currency are included; what cannot be held, such as an index, is not.
    pub fn search(&self, source: Source, text: &str) -> Result<Vec<Found>> {
        match source {
            Source::Yahoo => yahoo::search(&self.yahoo, text),
            Source::CoinGecko => coingecko::search(&self.coingecko, text),
        }
    }

    /// Checks that the listing exists and has prices in this currency.
    pub fn check(&self, listing: &Listing, currency: Currency) -> Result<()> {
        match listing.source {
            Source::Yahoo => yahoo::check(&self.yahoo, listing.symbol.as_str(), currency),
            Source::CoinGecko => {
                let id = listing.symbol.as_str();
                let found = coingecko::current(&self.coingecko, &[id], currency)?;
                found.contains_key(id).then_some(()).ok_or(Error::NotFound)
            }
        }
    }

    /// Closing prices, splits and dividends of a listing. CoinGecko reports only prices.
    pub fn prices(&self, request: &PriceRequest) -> Result<PriceHistory> {
        let history = match request.listing.source {
            Source::Yahoo => yahoo::prices(&self.yahoo, request),
            Source::CoinGecko => coingecko::prices(&self.coingecko, request),
        }?;
        // Even a short request goes back a week, so nothing at all means it is no longer listed.
        (!history.closes.is_empty())
            .then_some(history)
            .ok_or(Error::NoPrices)
    }

    /// The last price known at a moment, as precise as the source still has it.
    pub fn quote(&self, listing: &Listing, currency: Currency, moment: &Moment) -> Result<Quote> {
        let symbol = listing.symbol.as_str();
        match listing.source {
            Source::Yahoo => yahoo::quote(&self.yahoo, symbol, currency, moment),
            Source::CoinGecko => coingecko::quote(&self.coingecko, symbol, currency, moment),
        }
    }

    /// Prices of all the coins now, in one request per currency because CoinGecko accepts few.
    /// Coins it does not know, and other listings, are left out.
    pub fn current_coins(
        &self,
        requests: &[PriceRequest],
    ) -> Result<BTreeMap<AssetId, (Date, Amount)>> {
        let mut prices = BTreeMap::new();
        for currency in [Currency::Eur, Currency::Usd] {
            let coins = requests.iter().filter(|request| {
                request.listing.source == Source::CoinGecko && request.currency == currency
            });
            let coins: BTreeMap<_, _> = coins.map(|coin| (coin.asset, &coin.listing)).collect();
            let ids: Vec<_> = coins.values().map(|coin| coin.symbol.as_str()).collect();
            if ids.is_empty() {
                continue;
            }
            let current = coingecko::current(&self.coingecko, &ids, currency)?;
            for (asset, coin) in coins {
                let price = current.get(coin.symbol.as_str());
                prices.extend(price.map(|&(time, price)| (asset, (coingecko::day(time), price))));
            }
        }
        Ok(prices)
    }

    /// US dollars for one euro at the close of each day. It can already be tomorrow at the source.
    pub fn rates(&self, from: Date, today: Date) -> Result<BTreeMap<Date, Rate>> {
        yahoo::rates(&self.yahoo, from, today)
    }

    /// How much the American market is expected to move: closes of the VIX over the past year. The
    /// request is the same for everyone. It is not an asset, so nothing else ever returns it.
    pub fn volatility(&self, today: Date) -> Result<BTreeMap<Date, Amount>> {
        let closes = yahoo::volatility(&self.yahoo_extras, today)?;
        (!closes.is_empty())
            .then_some(closes)
            .ok_or(Error::NoPrices)
    }

    /// The index of cryptocurrencies now. The request is the same for everyone.
    pub fn fear_and_greed(&self, now: Timestamp) -> Result<FearAndGreed> {
        coingecko::fear_and_greed(&self.coingecko_extras, now)
    }
}
