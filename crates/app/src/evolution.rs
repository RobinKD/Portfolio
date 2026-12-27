//! Commands of the charts: how results and prices evolve over a period.

use std::collections::BTreeSet;

use portfolio_core::{
    Performance, Period, Scope, Series, Store, Trade,
    domain::{Amount, AssetId},
};
use serde::Serialize;
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, parse, rounded},
    overview::{PeriodChoice, period_of},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Days of a chart: the first one, then one every `step` days, and the last one.
#[derive(Debug, Serialize)]
pub struct SeriesData<T> {
    step: i32,
    points: Vec<PointData<T>>,
    /// A reported split waits for the user, like in the overview.
    uncertain: bool,
}

#[derive(Debug, Serialize)]
struct PointData<T> {
    date: String,
    /// `None` if data is missing: a gap, never zero.
    value: Option<T>,
}

/// The figures of the overview for the period from the same start to one day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultData {
    market_value: String,
    invested_capital: String,
    net_gain: String,
    return_percent: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PriceEvolution {
    prices: SeriesData<String>,
    /// Purchases and sales in all accounts, in the units of today, like the prices.
    trades: Vec<TradeData>,
    /// Whether a split changed the quantity and price of one of them.
    adjusted: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TradeData {
    date: String,
    time: Option<String>,
    kind: &'static str,
    quantity: String,
    /// In the currency of the asset. `None` without the exchange rate that converts it.
    unit_price: Option<String>,
    /// What the user entered, if it was in the other currency.
    entered: Option<EnteredData>,
}

#[derive(Debug, Serialize)]
struct EnteredData {
    price: String,
    currency: &'static str,
}

impl From<Performance> for ResultData {
    fn from(performance: Performance) -> Self {
        Self {
            market_value: decimal_text(performance.market_value),
            invested_capital: decimal_text(performance.invested_capital),
            net_gain: decimal_text(performance.net_gain),
            return_percent: performance.return_percent.map(decimal_text),
        }
    }
}

impl From<Trade> for TradeData {
    fn from(trade: Trade) -> Self {
        Self {
            date: trade.date.to_string(),
            time: trade.time.map(|time| time.to_string()),
            kind: trade.kind.code(),
            quantity: decimal_text(trade.quantity),
            unit_price: trade.unit_price.map(|price| {
                decimal_text(if trade.entered.is_some() {
                    rounded(price)
                } else {
                    price
                })
            }),
            entered: trade.entered.map(|(price, currency)| EnteredData {
                price: decimal_text(price.get()),
                currency: currency.code(),
            }),
        }
    }
}

impl<T> SeriesData<T> {
    fn new<U>(series: Series<U>, uncertain: bool, convert: fn(U) -> T) -> Self {
        let points = series.points.into_iter().map(|(date, value)| PointData {
            date: date.to_string(),
            value: value.map(convert),
        });
        Self {
            step: series.step,
            points: points.collect(),
            uncertain,
        }
    }
}

/// Evolution of the portfolio, or of an account, or of one of its holdings.
#[command(async)]
pub fn evolution(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    asset: Option<&str>,
    period: PeriodChoice,
    currency: &str,
) -> Result<SeriesData<ResultData>> {
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let asset = asset.map(|id| parse(id, "asset")).transpose()?;
    let scope = match (account, asset) {
        (None, None) => Scope::Portfolio,
        (Some(account), None) => Scope::Account(account),
        (None, Some(asset)) => Scope::Asset(asset),
        (Some(account), Some(asset)) => Scope::Holding(account, asset),
    };
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    let (input, uncertain) = portfolio.with(|store| {
        // The same period as the overview, even for an account that opened later.
        let first = store.transactions(Scope::Portfolio)?;
        let period = period_of(&period, today, first.first().map(|t| t.date))?;
        let input = store.series_input(scope, period, currency)?;
        Ok((input, is_uncertain(store, scope, period)?))
    })?;
    // The other commands do not wait for the calculation.
    let series = input.compute()?;
    Ok(SeriesData::new(series, uncertain, ResultData::from))
}

/// Evolution of the price of an asset, in its currency, with its purchases and sales.
#[command(async)]
pub fn price_evolution(
    portfolio: State<'_, Portfolio>,
    asset: &str,
    period: PeriodChoice,
) -> Result<PriceEvolution> {
    let asset: AssetId = parse(asset, "asset")?;
    let today = portfolio.today();
    portfolio.with(|store| {
        let transactions = store.transactions(Scope::Asset(asset))?;
        let first = match transactions.first() {
            Some(transaction) => Some(transaction.date),
            // Its prices can still be compared before a first purchase.
            None => store.prices(asset)?.first().map(|price| price.date),
        };
        let period = period_of(&period, today, first)?;
        let (prices, trades) = store.price_series(asset, period)?;
        let mut pending = store.pending_splits()?.into_iter();
        let uncertain = pending.any(|pending| pending.split.asset == asset);
        Ok(PriceEvolution {
            prices: SeriesData::new(prices, uncertain, |price: Amount| decimal_text(price.get())),
            adjusted: trades.iter().any(|trade| trade.adjusted),
            trades: trades.into_iter().map(TradeData::from).collect(),
        })
    })
}

/// Whether a split waits for the user on an asset the scope held during the period.
fn is_uncertain(store: &Store, scope: Scope, period: Period) -> Result<bool> {
    let pending = store.pending_splits()?.into_iter();
    let assets: BTreeSet<_> = pending.map(|pending| pending.split.asset).collect();
    if assets.is_empty() {
        return Ok(false);
    }
    let mut older = BTreeSet::new();
    for transaction in store.transactions(scope)? {
        if !assets.contains(&transaction.asset) || transaction.date > period.end() {
            continue;
        }
        if transaction.date >= period.start() {
            return Ok(true);
        }
        older.insert((transaction.account, transaction.asset));
    }
    for (account, asset) in older {
        if !store.held_quantity(account, asset, period.end())?.is_zero() {
            return Ok(true);
        }
    }
    Ok(false)
}
