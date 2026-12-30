//! Performance of everything held, for one period and currency.

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    NetWorth, OldRates, Performance, Period, Report, Scope, Store, Units,
    domain::{AccountId, AssetId, CashKind, Currency},
    is_old_price,
};
use serde::{Deserialize, Serialize};

use crate::{
    ApiError,
    data::{CashBalanceData, ProposedDividendData, SplitData, date, decimal_text},
    manual_commands::{OldItem, first_value, old_items},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Period to report. All but `Custom` end today.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PeriodChoice {
    /// Since the close of the same day one month ago.
    Month,
    YearToDate,
    Year,
    FiveYears,
    /// Since the first transaction, dividend, interest or known balance, or without any, since the
    /// first value of a manual item.
    All,
    Custom {
        start: String,
        end: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    start: String,
    end: String,
    portfolio: Outcome,
    /// `None` if there is nothing else than holdings.
    net_worth: Option<Worth>,
    accounts: Vec<AccountResult>,
    holdings: Vec<HoldingResult>,
    /// Totals of the assets with holdings in several accounts.
    assets: Vec<AssetResult>,
    /// Manual items that count with an old value in the net worth.
    old_items: Vec<OldItem>,
    /// Splits to apply or ignore. The results of their assets are uncertain until then.
    splits: Vec<PendingSplitData>,
    /// Reported dividends to confirm or ignore, of any date. No result counts them.
    dividends: Vec<ProposedDividendData>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingSplitData {
    #[serde(flatten)]
    split: SplitData,
    held_before: String,
    held_after: String,
    owed_before: String,
    owed_after: String,
}

/// An exchange rate from more than a week before the day it converts on.
#[derive(Debug, Serialize)]
pub struct OldRateData {
    on: String,
    /// Day of the rate.
    rate: String,
}

pub fn old_rates_data(old: &OldRates) -> Vec<OldRateData> {
    let data = |(on, rate): (&Date, &Date)| OldRateData {
        on: on.to_string(),
        rate: rate.to_string(),
    };
    old.iter().map(data).collect()
}

/// Day of the price a result uses.
#[derive(Debug, Serialize)]
struct PriceDay {
    date: String,
    /// More than a week before the end of the period.
    old: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountResult {
    account: String,
    outcome: Outcome,
    /// At the end of the period, in the currencies with a known balance by then.
    cash: Vec<CashBalanceData>,
    net_worth: Option<Worth>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HoldingResult {
    account: String,
    asset: String,
    /// Units held or owed at the end of the period. Known even if a price is missing. `None` if the
    /// transactions of the holding cannot have happened, which a merge can leave.
    quantity: Option<String>,
    /// The units are owed: they were sold short.
    short: bool,
    /// `None` without a price, or once everything is sold.
    price: Option<PriceDay>,
    /// Day of the price that values it when the period starts, if it is held then and this price is
    /// old.
    old_opening: Option<String>,
    outcome: Outcome,
    /// `None` without a result, once everything is sold, or if the asset is in the displayed currency.
    parts: Option<Parts>,
}

/// One asset over all the accounts that hold it.
#[derive(Debug, Serialize)]
struct AssetResult {
    asset: String,
    outcome: Outcome,
    /// Units held, and units owed in other accounts, at the end of the period. `None` without a
    /// result.
    held: Option<String>,
    owed: Option<String>,
}

/// The two parts of an unrealised gain, or why they cannot be told apart.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Parts {
    Parts(PartsData),
    Error(ApiError),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PartsData {
    asset: String,
    exchange_rate: String,
    old_rates: Vec<OldRateData>,
}

/// A result, or why this one cannot be computed while others can.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Performance(Box<PerformanceData>),
    Error(ApiError),
}

/// The net worth, or why it cannot be computed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Worth {
    Worth(NetWorthData),
    Error(ApiError),
}

/// At the end of the period.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NetWorthData {
    total: String,
    holdings: String,
    cash: String,
    /// Some of the cash is an estimate.
    estimated: bool,
    manual_assets: String,
    /// Zero or below, so that the parts add up to the total.
    debts: String,
    /// What the exchange rate changed to the money held back for short sales, of either sign.
    short_exchange: String,
    old_rates: Vec<OldRateData>,
}

impl NetWorthData {
    fn new(worth: &NetWorth) -> Self {
        Self {
            old_rates: old_rates_data(&worth.old_rates),
            total: decimal_text(worth.total),
            holdings: decimal_text(worth.holdings),
            cash: decimal_text(worth.cash),
            estimated: worth.estimated,
            manual_assets: decimal_text(worth.manual_assets),
            debts: decimal_text(worth.debts),
            short_exchange: decimal_text(worth.short_exchange),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PerformanceData {
    market_value: String,
    invested_capital: String,
    net_gain: String,
    return_percent: Option<String>,
    realised_gain: String,
    unrealised_gain: String,
    /// Since the purchase, whatever the period.
    unrealised_percent: Option<String>,
    fees: String,
    /// Dividends and interest of the period, net of tax. Part of the net gain.
    income: String,
    income_tax: String,
    average_unit_cost: Option<String>,
    short: ShortData,
    old_rates: Vec<OldRateData>,
}

/// Units sold short, all zero without any.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShortData {
    /// What the units owed at the end were sold for.
    sold: String,
    average_price: Option<String>,
    buy_back_cost: String,
    /// Borrowing fees and dividends owed of the period. Part of the net gain.
    costs: String,
}

impl PerformanceData {
    fn new(performance: &Performance, old_rates: &OldRates) -> Self {
        Self {
            unrealised_percent: performance.unrealised_percent().map(decimal_text),
            old_rates: old_rates_data(old_rates),
            market_value: decimal_text(performance.market_value),
            invested_capital: decimal_text(performance.invested_capital),
            net_gain: decimal_text(performance.net_gain),
            return_percent: performance.return_percent.map(decimal_text),
            realised_gain: decimal_text(performance.realised_gain),
            unrealised_gain: decimal_text(performance.unrealised_gain),
            fees: decimal_text(performance.fees),
            income: decimal_text(performance.income),
            income_tax: decimal_text(performance.income_tax),
            average_unit_cost: performance.average_unit_cost.map(decimal_text),
            short: ShortData {
                sold: decimal_text(performance.short.sold),
                average_price: performance.short.average_price.map(decimal_text),
                buy_back_cost: decimal_text(performance.short.buy_back_cost),
                costs: decimal_text(performance.short.costs),
            },
        }
    }
}

/// The first day something happened in the portfolio. An old home does not lengthen the charts of
/// its holdings: it only counts here if there is nothing else.
pub fn first_day(store: &Store) -> Result<Option<Date>> {
    let transactions = store.transactions(Scope::Portfolio)?;
    let incomes = store.incomes(Scope::Portfolio)?;
    // Deposits before it count nowhere.
    let cash = store.cash_entries(Scope::Portfolio)?.into_iter();
    let mut known = cash.filter(|entry| matches!(entry.kind, CashKind::Balance(_)));
    let first = [
        transactions.first().map(|transaction| transaction.date),
        incomes.first().map(|income| income.date),
        known.next().map(|entry| entry.date),
    ];
    match first.into_iter().flatten().min() {
        None => first_value(store),
        first => Ok(first),
    }
}

/// The first day the portfolio was worth something, manual items included.
pub fn first_worth(store: &Store) -> Result<Option<Date>> {
    let first = [first_day(store)?, first_value(store)?];
    Ok(first.into_iter().flatten().min())
}

/// Holdings closed before the period, or opened after it, are left out, unless they still paid
/// something during the period.
pub fn overview_of(
    store: &Store,
    choice: &PeriodChoice,
    currency: Currency,
    today: Date,
) -> Result<Overview> {
    let transactions = store.transactions(Scope::Portfolio)?;
    let period = period_of(choice, today, first_day(store)?)?;
    let report = store.report(period, currency)?;
    let total = |scope| Ok::<_, ApiError>(outcome(&report, scope)?.0);
    let worth = |scope| worth(&report, scope);

    // With a transaction before the end of the period, and with something in the period.
    let mut traded = BTreeSet::new();
    let mut active = BTreeSet::new();
    for transaction in transactions.iter().filter(|t| t.date <= period.end()) {
        let holding = (transaction.account, transaction.asset);
        traded.insert(holding);
        if transaction.date >= period.start() {
            active.insert(holding);
        }
    }
    for income in store.incomes(Scope::Portfolio)? {
        if let Some(asset) = income.kind.asset()
            && (period.start()..=period.end()).contains(&income.date)
        {
            active.insert((income.account, asset));
        }
    }

    let assets = store.assets()?;
    let cash = store.cash_balances(period.end())?;
    let mut accounts = Vec::new();
    let mut holdings = Vec::new();
    for account in store.accounts()? {
        accounts.push(AccountResult {
            account: account.id.to_string(),
            outcome: total(Scope::Account(account.id))?,
            cash: cash
                .iter()
                .filter(|balance| balance.account == account.id)
                .map(|balance| balance.clone().into())
                .collect(),
            net_worth: worth(Scope::Account(account.id))?,
        });
        for asset in &assets {
            let holding = (account.id, asset.id);
            if !traded.contains(&holding) && !active.contains(&holding) {
                continue;
            }
            let units = possible(report.units(account.id, asset.id))?;
            let is_closed = units.is_some_and(|units| units.quantity.is_zero());
            if is_closed && !active.contains(&holding) {
                continue;
            }
            let price = report.closing_price(asset.id);
            let scope = Scope::Holding(account.id, asset.id);
            let (outcome, parts) = outcome(&report, scope)?;
            holdings.push(HoldingResult {
                account: account.id.to_string(),
                asset: asset.id.to_string(),
                quantity: units.map(|units| decimal_text(units.quantity)),
                short: units.is_some_and(|units| units.short),
                price: price.filter(|_| !is_closed).map(|price| PriceDay {
                    date: price.date.to_string(),
                    old: is_old(price.date, period),
                }),
                old_opening: old_opening(&report, scope, asset.id)?,
                outcome,
                parts,
            });
        }
    }
    let mut shared = Vec::new();
    for asset in assets.iter().map(|asset| asset.id) {
        let id = asset.to_string();
        if holdings.iter().filter(|held| held.asset == id).count() > 1 {
            shared.push(asset_result(&report, asset)?);
        }
    }
    let splits = store.pending_splits()?.into_iter();
    let splits = splits.map(|pending| PendingSplitData {
        split: pending.split.into(),
        held_before: decimal_text(pending.held_before),
        held_after: decimal_text(pending.held_after),
        owed_before: decimal_text(pending.owed_before),
        owed_after: decimal_text(pending.owed_after),
    });
    let dividends = store.proposed_dividends()?.into_iter();
    Ok(Overview {
        start: period.start().to_string(),
        end: period.end().to_string(),
        portfolio: total(Scope::Portfolio)?,
        net_worth: worth(Scope::Portfolio)?,
        accounts,
        holdings,
        assets: shared,
        old_items: old_items(store, period.end())?,
        splits: splits.collect(),
        dividends: dividends.map(Into::into).collect(),
    })
}

fn asset_result(report: &Report, asset: AssetId) -> Result<AssetResult> {
    let found = of_scope(report.performance_with_old(Scope::Asset(asset)))?;
    let units = found.as_ref().ok().map(|(performance, _)| performance);
    Ok(AssetResult {
        asset: asset.to_string(),
        held: units.and_then(|all| all.quantity).map(decimal_text),
        owed: units.and_then(|all| all.short.quantity).map(decimal_text),
        outcome: match &found {
            Ok((performance, old)) => {
                Outcome::Performance(Box::new(PerformanceData::new(performance, old)))
            }
            Err(error) => Outcome::Error(error.clone()),
        },
    })
}

/// Units held or owed at the end of the day. `None` if its transactions cannot have happened.
pub fn known_units(
    store: &Store,
    (account, asset): (AccountId, AssetId),
    day: Date,
) -> Result<Option<Units>> {
    possible(store.units(account, asset, day))
}

fn possible(units: portfolio_core::Result<Units>) -> Result<Option<Units>> {
    match units {
        Err(error) if error.is_impossible_holding() => Ok(None),
        units => Ok(Some(units?)),
    }
}

/// Without a result, there is nothing it counts in.
fn old_opening(report: &Report, scope: Scope, asset: AssetId) -> Result<Option<String>> {
    let old = of_scope(report.old_opening_prices(scope))?.unwrap_or_default();
    Ok(old.get(&asset).map(ToString::to_string))
}

/// Whether a price is too far from the end of the period to use it without a word.
pub fn is_old(price: Date, period: Period) -> bool {
    is_old_price(price, period.end())
}

fn outcome(report: &Report, scope: Scope) -> Result<(Outcome, Option<Parts>)> {
    let (performance, old_rates) = match of_scope(report.performance_with_old(scope))? {
        Ok(found) => found,
        Err(error) => return Ok((Outcome::Error(error), None)),
    };
    let parts = match of_scope(report.gain_parts(scope, &performance))? {
        Ok(parts) => parts.map(|parts| {
            Parts::Parts(PartsData {
                asset: decimal_text(parts.asset),
                exchange_rate: decimal_text(parts.exchange_rate),
                old_rates: old_rates_data(&parts.old_rates),
            })
        }),
        Err(error) => Some(Parts::Error(error)),
    };
    let data = PerformanceData::new(&performance, &old_rates);
    Ok((Outcome::Performance(Box::new(data)), parts))
}

fn worth(report: &Report, scope: Scope) -> Result<Option<Worth>> {
    Ok(match of_scope(report.net_worth(scope))? {
        Ok(worth) => worth.map(|worth| Worth::Worth(NetWorthData::new(&worth))),
        Err(error) => Some(Worth::Error(error)),
    })
}

/// Separates the errors that concern only one scope. Anything else fails the whole overview.
fn of_scope<T>(result: portfolio_core::Result<T>) -> Result<Result<T>> {
    match result.map_err(ApiError::from) {
        Err(
            error @ (ApiError::MissingData { .. }
            | ApiError::Overflow
            | ApiError::Oversell { .. }
            | ApiError::OverBuyBack { .. }
            | ApiError::BuyWhileShort { .. }
            | ApiError::ShortWhileHeld { .. }
            | ApiError::TwoBalances { .. }),
        ) => Ok(Err(error)),
        Err(error) => Err(error),
        Ok(value) => Ok(Ok(value)),
    }
}

pub fn period_of(choice: &PeriodChoice, today: Date, first_day: Option<Date>) -> Result<Period> {
    let since = |span| {
        // The gain is measured from the close of that day, so the period starts on the next one.
        let day = today.checked_sub(span).and_then(Date::tomorrow);
        day.map_err(|_| ApiError::InvalidPeriod)
    };
    let (start, end) = match choice {
        PeriodChoice::Month => (since(1.month())?, today),
        PeriodChoice::YearToDate => (today.first_of_year(), today),
        PeriodChoice::Year => (since(1.year())?, today),
        PeriodChoice::FiveYears => (since(5.years())?, today),
        // A first day in the future leaves a period of today, without any holding.
        PeriodChoice::All => (first_day.unwrap_or(today).min(today), today),
        PeriodChoice::Custom { start, end } => (date(start)?, date(end)?),
    };
    Ok(Period::new(start, end)?)
}
