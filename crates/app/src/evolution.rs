//! Commands of the charts: how results and prices evolve over a period.

use std::collections::BTreeSet;

use jiff::civil::Date;
use portfolio_core::{
    LateHistory, NetWorth, OldPrices, Performance, Period, Scope, Series, SeriesInput, Store,
    Trade,
    domain::{AccountId, Amount, AssetId},
    rounded_price,
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, date as parse_date, decimal_text, parse},
    overview::{
        OldRateData, PeriodChoice, first_day, first_worth, is_old, known_units, old_rates_data,
        period_of,
    },
};

type Result<T> = std::result::Result<T, ApiError>;

/// The part of the period a chart shows.
#[derive(Debug, Deserialize)]
pub struct Visible {
    start: String,
    end: String,
}

/// The whole period, unless the chart only shows a part of it.
pub fn window(visible: Option<&Visible>, period: Period) -> Result<Period> {
    let Some(Visible { start, end }) = visible else {
        return Ok(period);
    };
    Ok(Period::new(parse_date(start)?, parse_date(end)?)?)
}

/// How the days with an old price show.
#[derive(Clone, Copy)]
pub enum Old<T> {
    /// The value counts other assets too.
    Marked,
    /// The value is only about this asset, so it says nothing: what is left of it.
    Left(fn(T) -> Option<T>),
}

/// Days of a chart: the first one, then one every `step` days, and the last one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesData<T> {
    step: i32,
    points: Vec<PointData<T>>,
    /// A reported split waits for the user, like in the overview.
    uncertain: bool,
    /// Assets whose last value uses an old price, like in the overview.
    old: Vec<OldPrice>,
    /// Old exchange rates used for the last day.
    old_rates: Vec<OldRateData>,
    /// Old prices the gains and returns count from.
    old_opening: Vec<OldPrice>,
}

#[derive(Debug, Serialize)]
pub struct OldPrice {
    asset: String,
    /// Day of the price.
    date: String,
}

#[derive(Debug, Serialize)]
struct PointData<T> {
    date: String,
    /// `None` if data is missing: a gap, never zero.
    value: Option<T>,
    /// Assets whose price is old on this day.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    old: Vec<String>,
}

/// The figures of the overview for the period from the same start to one day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultData {
    /// `None` for one asset without a recent price, like the gain.
    market_value: Option<String>,
    invested_capital: String,
    /// What the units owed were sold for.
    sold_short: String,
    net_gain: Option<String>,
    return_percent: Option<String>,
}

impl ResultData {
    /// The capital does not depend on the price.
    fn without_price(self) -> Option<Self> {
        Some(Self {
            market_value: None,
            net_gain: None,
            return_percent: None,
            ..self
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetWorthPoint {
    net_worth: String,
    /// Some of the cash is an estimate.
    estimated: bool,
}

impl From<NetWorth> for NetWorthPoint {
    fn from(worth: NetWorth) -> Self {
        Self {
            net_worth: decimal_text(worth.total),
            estimated: worth.estimated,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PriceEvolution {
    prices: SeriesData<String>,
    /// Purchases and sales in all accounts, in the units of today, like the prices.
    trades: Vec<TradeData>,
    /// Whether a split changed the quantity and price of one of them.
    adjusted: bool,
    /// The source has no price around the first purchase.
    late: Option<LateData>,
}

#[derive(Debug, Serialize)]
struct LateData {
    /// Day of the first transaction.
    needed: String,
    /// Day of the first price.
    first: String,
}

impl From<LateHistory> for LateData {
    fn from(late: LateHistory) -> Self {
        Self {
            needed: late.needed.to_string(),
            first: late.first.to_string(),
        }
    }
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
            market_value: Some(decimal_text(performance.market_value)),
            invested_capital: decimal_text(performance.invested_capital),
            sold_short: decimal_text(performance.short.sold),
            net_gain: Some(decimal_text(performance.net_gain)),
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
                    rounded_price(price)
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
    pub fn new<U>(
        series: Series<U>,
        uncertain: bool,
        old: Vec<OldPrice>,
        on_old_days: Old<T>,
        convert: fn(U) -> T,
    ) -> Self {
        let mut old_days = series.old_prices.into_iter();
        let points = series.points.into_iter().map(|(date, value)| {
            // Without a value, no price is used: the day lacks something else.
            let old = old_days.next().filter(|_| value.is_some());
            let old = old.unwrap_or_default();
            let value = value.map(convert);
            PointData {
                date: date.to_string(),
                value: match on_old_days {
                    Old::Left(left) if !old.is_empty() => value.and_then(left),
                    _ => value,
                },
                old: old.keys().map(ToString::to_string).collect(),
            }
        });
        Self {
            old_opening: by_age(series.old_opening),
            old_rates: old_rates_data(&series.old_rates),
            step: series.step,
            points: points.collect(),
            uncertain,
            old,
        }
    }
}

/// Evolution of the portfolio, or of an account, or of one of its holdings, on the visible days.
/// Everything else is about the whole period, which these do not change.
#[command(async)]
pub fn evolution(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    asset: Option<&str>,
    period: PeriodChoice,
    visible: Option<Visible>,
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
    let (input, uncertain, old) = read_series(
        &portfolio,
        scope,
        &period,
        visible.as_ref(),
        currency,
        first_day,
    )?;
    // The other commands do not wait for the calculation.
    let series = input.compute()?;
    let on_old_days = match scope {
        Scope::Portfolio | Scope::Account(_) => Old::Marked,
        Scope::Asset(_) | Scope::Holding(..) => Old::Left(ResultData::without_price),
    };
    Ok(SeriesData::new(
        series,
        uncertain,
        old,
        on_old_days,
        ResultData::from,
    ))
}

/// Evolution of what the portfolio or an account is worth: holdings and cash, and for the portfolio
/// the manual items.
#[command(async)]
pub fn net_worth_evolution(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    period: PeriodChoice,
    visible: Option<Visible>,
    currency: &str,
) -> Result<SeriesData<NetWorthPoint>> {
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let first_day = match scope {
        // Only this total has the manual items, which can be much older than the first purchase.
        Scope::Portfolio => first_worth,
        _ => first_day,
    };
    let (input, uncertain, old) = read_series(
        &portfolio,
        scope,
        &period,
        visible.as_ref(),
        currency,
        first_day,
    )?;
    let series = input.compute_net_worth()?;
    Ok(SeriesData::new(
        series,
        uncertain,
        old,
        Old::Marked,
        NetWorthPoint::from,
    ))
}

/// What a series needs, whether it is uncertain, and its old prices.
fn read_series(
    portfolio: &Portfolio,
    scope: Scope,
    period: &PeriodChoice,
    visible: Option<&Visible>,
    currency: &str,
    first_day: fn(&Store) -> Result<Option<Date>>,
) -> Result<(SeriesInput, bool, Vec<OldPrice>)> {
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    portfolio.with(|store| {
        // The same period as the overview, even for an account that opened later.
        let period = period_of(period, today, first_day(store)?)?;
        let window = window(visible, period)?;
        let input = store.series_input(scope, period, window, currency)?;
        let old = old_prices(store, held(store, scope, period.end())?, period)?;
        Ok((input, is_uncertain(store, scope, period)?, old))
    })
}

/// Evolution of the price of an asset, in its currency, with its purchases and sales.
#[command(async)]
pub fn price_evolution(
    portfolio: State<'_, Portfolio>,
    asset: &str,
    period: PeriodChoice,
    visible: Option<Visible>,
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
        let (prices, trades) =
            store.price_series(asset, period, window(visible.as_ref(), period)?)?;
        let mut pending = store.pending_splits()?.into_iter();
        let uncertain = pending.any(|pending| pending.split.asset == asset);
        let old = old_prices(store, [asset].into(), period)?;
        Ok(PriceEvolution {
            prices: SeriesData::new(
                prices,
                uncertain,
                old,
                Old::Left(|_| None),
                |price: Amount| decimal_text(price.get()),
            ),
            late: store.late_history(asset)?.map(LateData::from),
            adjusted: trades.iter().any(|trade| trade.adjusted),
            trades: trades.into_iter().map(TradeData::from).collect(),
        })
    })
}

/// Assets the scope holds or owes on this day.
pub fn held(store: &Store, scope: Scope, day: Date) -> Result<BTreeSet<AssetId>> {
    let mut held = BTreeSet::new();
    let transactions = store.transactions(scope)?.into_iter();
    let holdings: BTreeSet<_> = transactions.map(|t| (t.account, t.asset)).collect();
    for holding in holdings {
        if !held.contains(&holding.1) && is_open(store, holding, day)? {
            held.insert(holding.1);
        }
    }
    Ok(held)
}

/// A holding whose transactions cannot have happened counts as open.
fn is_open(store: &Store, holding: (AccountId, AssetId), day: Date) -> Result<bool> {
    let units = known_units(store, holding, day)?;
    Ok(units.is_none_or(|units| !units.quantity.is_zero()))
}

/// Those whose last price of the period is old, from the oldest price.
pub fn old_prices(
    store: &Store,
    assets: BTreeSet<AssetId>,
    period: Period,
) -> Result<Vec<OldPrice>> {
    let mut old = OldPrices::new();
    for asset in assets {
        let price = store.price_on(asset, period.end())?;
        let price = price.filter(|price| is_old(price.date, period));
        old.extend(price.map(|price| (asset, price.date)));
    }
    Ok(by_age(old))
}

pub fn by_age(old: OldPrices) -> Vec<OldPrice> {
    let mut old: Vec<_> = old.into_iter().collect();
    old.sort_by_key(|&(_, date)| date);
    let old = old.into_iter().map(|(asset, date)| OldPrice {
        asset: asset.to_string(),
        date: date.to_string(),
    });
    old.collect()
}

/// Whether a split waits for the user on an asset the scope held during the period.
pub fn is_uncertain(store: &Store, scope: Scope, period: Period) -> Result<bool> {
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
    for holding in older {
        if is_open(store, holding, period.end())? {
            return Ok(true);
        }
    }
    Ok(false)
}
