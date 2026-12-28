//! Performance of everything held, for one period and currency.

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};
use portfolio_core::{Performance, Period, Report, Scope, Store, domain::Currency};
use serde::{Deserialize, Serialize};

use crate::{
    ApiError,
    data::{ProposedDividendData, SplitData, date, decimal_text},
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
    /// Since the first transaction, dividend or interest.
    All,
    Custom {
        start: String,
        end: String,
    },
}

#[derive(Debug, Serialize)]
pub struct Overview {
    start: String,
    end: String,
    portfolio: Outcome,
    accounts: Vec<AccountResult>,
    holdings: Vec<HoldingResult>,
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
}

/// Day of the price a result uses.
#[derive(Debug, Serialize)]
struct PriceDay {
    date: String,
    /// More than a week before the end of the period.
    old: bool,
}

#[derive(Debug, Serialize)]
struct AccountResult {
    account: String,
    outcome: Outcome,
}

#[derive(Debug, Serialize)]
struct HoldingResult {
    account: String,
    asset: String,
    /// Units held at the end of the period. Known even if a price is missing.
    quantity: String,
    /// `None` without a price, or once everything is sold.
    price: Option<PriceDay>,
    outcome: Outcome,
}

/// A result, or why this one cannot be computed while others can.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Performance(PerformanceData),
    Error(ApiError),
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
    fees: String,
    /// Dividends and interest of the period, net of tax. Part of the net gain.
    income: String,
    income_tax: String,
    average_unit_cost: Option<String>,
}

impl From<Performance> for PerformanceData {
    fn from(performance: Performance) -> Self {
        Self {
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
        }
    }
}

/// The first day something happened in the portfolio.
pub fn first_day(store: &Store) -> Result<Option<Date>> {
    let transactions = store.transactions(Scope::Portfolio)?;
    let incomes = store.incomes(Scope::Portfolio)?;
    let first = [
        transactions.first().map(|transaction| transaction.date),
        incomes.first().map(|income| income.date),
    ];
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
    let outcome = |scope| outcome(&report, scope);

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
    let mut accounts = Vec::new();
    let mut holdings = Vec::new();
    for account in store.accounts()? {
        accounts.push(AccountResult {
            account: account.id.to_string(),
            outcome: outcome(Scope::Account(account.id))?,
        });
        for asset in &assets {
            let holding = (account.id, asset.id);
            if !traded.contains(&holding) && !active.contains(&holding) {
                continue;
            }
            let quantity = store.held_quantity(account.id, asset.id, period.end())?;
            if quantity.is_zero() && !active.contains(&holding) {
                continue;
            }
            let price = report.closing_price(asset.id);
            holdings.push(HoldingResult {
                account: account.id.to_string(),
                asset: asset.id.to_string(),
                quantity: decimal_text(quantity),
                price: price.filter(|_| !quantity.is_zero()).map(|price| PriceDay {
                    date: price.date.to_string(),
                    old: is_old(price.date, period),
                }),
                outcome: outcome(Scope::Holding(account.id, asset.id))?,
            });
        }
    }
    let splits = store.pending_splits()?.into_iter();
    let splits = splits.map(|pending| PendingSplitData {
        split: pending.split.into(),
        held_before: decimal_text(pending.held_before),
        held_after: decimal_text(pending.held_after),
    });
    let dividends = store.proposed_dividends()?.into_iter();
    Ok(Overview {
        start: period.start().to_string(),
        end: period.end().to_string(),
        portfolio: outcome(Scope::Portfolio)?,
        accounts,
        holdings,
        splits: splits.collect(),
        dividends: dividends.map(Into::into).collect(),
    })
}

/// Whether a price is too far from the end of the period to use it without a word.
pub fn is_old(price: Date, period: Period) -> bool {
    price < period.end().saturating_sub(1.week())
}

fn outcome(report: &Report, scope: Scope) -> Result<Outcome> {
    match report.performance(scope).map_err(ApiError::from) {
        Ok(performance) => Ok(Outcome::Performance(performance.into())),
        // These concern only this scope; anything else fails the whole overview.
        Err(error @ (ApiError::MissingData { .. } | ApiError::Overflow)) => {
            Ok(Outcome::Error(error))
        }
        Err(error) => Err(error),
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
