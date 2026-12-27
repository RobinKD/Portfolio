//! Performance of everything held, for one period and currency.

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};
use portfolio_core::{Performance, Period, Scope, Store, domain::Currency};
use serde::{Deserialize, Serialize};

use crate::{
    ApiError,
    data::{date, decimal_text},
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
    /// Since the first transaction.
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
            average_unit_cost: performance.average_unit_cost.map(decimal_text),
        }
    }
}

/// Holdings closed before the period, or opened after it, are left out.
pub fn overview_of(
    store: &Store,
    choice: &PeriodChoice,
    currency: Currency,
    today: Date,
) -> Result<Overview> {
    let transactions = store.transactions(Scope::Portfolio)?;
    let period = period(choice, today, transactions.first().map(|t| t.date))?;
    let outcome = |scope| outcome(store, scope, period, currency);

    let mut traded = BTreeSet::new();
    let mut traded_in_period = BTreeSet::new();
    for transaction in transactions.iter().filter(|t| t.date <= period.end()) {
        let holding = (transaction.account, transaction.asset);
        traded.insert(holding);
        if transaction.date >= period.start() {
            traded_in_period.insert(holding);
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
            if !traded.contains(&holding) {
                continue;
            }
            let quantity = store.held_quantity(account.id, asset.id, period.end())?;
            if quantity.is_zero() && !traded_in_period.contains(&holding) {
                continue;
            }
            holdings.push(HoldingResult {
                account: account.id.to_string(),
                asset: asset.id.to_string(),
                quantity: decimal_text(quantity),
                outcome: outcome(Scope::Holding(account.id, asset.id))?,
            });
        }
    }
    Ok(Overview {
        start: period.start().to_string(),
        end: period.end().to_string(),
        portfolio: outcome(Scope::Portfolio)?,
        accounts,
        holdings,
    })
}

fn outcome(store: &Store, scope: Scope, period: Period, currency: Currency) -> Result<Outcome> {
    match store
        .performance(scope, period, currency)
        .map_err(ApiError::from)
    {
        Ok(performance) => Ok(Outcome::Performance(performance.into())),
        // These concern only this scope; anything else fails the whole overview.
        Err(error @ (ApiError::MissingData { .. } | ApiError::Overflow)) => {
            Ok(Outcome::Error(error))
        }
        Err(error) => Err(error),
    }
}

fn period(choice: &PeriodChoice, today: Date, first_transaction: Option<Date>) -> Result<Period> {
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
        // A first transaction in the future leaves a period of today, without any holding.
        PeriodChoice::All => (first_transaction.unwrap_or(today).min(today), today),
        PeriodChoice::Custom { start, end } => (date(start)?, date(end)?),
    };
    Ok(Period::new(start, end)?)
}
