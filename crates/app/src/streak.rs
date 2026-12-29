//! Command of the investment streaks: months in a row with a purchase.

use portfolio_core::{
    Error, Scope, Streak,
    domain::{AccountId, Sum},
};
use serde::Serialize;
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, filled, number, parse},
    overview::{OldRateData, old_rates_data},
};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreaksData {
    current: Option<StreakData>,
    longest: Option<StreakData>,
    /// From the oldest to the current one.
    last_months: Vec<MonthData>,
    /// The error that tells which exchange rates are missing, if any is.
    failure: Option<ApiError>,
    old_rates: Vec<OldRateData>,
}

#[derive(Debug, Serialize)]
struct StreakData {
    /// First day of its first month, and of its last one.
    first: String,
    last: String,
    months: u32,
}

#[derive(Debug, Serialize)]
struct MonthData {
    /// Its first day.
    month: String,
    purchases: usize,
    /// `None` if it is not known.
    amount: Option<String>,
    counts: bool,
}

impl From<Streak> for StreakData {
    fn from(streak: Streak) -> Self {
        Self {
            first: streak.first.to_string(),
            last: streak.last.to_string(),
            months: streak.months,
        }
    }
}

/// How regularly the user buys, in the whole portfolio or in an account, up to today. `goal` is what
/// the purchases of a month must reach, in this currency. Without it, any purchase is enough.
#[command(async)]
pub fn streaks(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    goal: Option<String>,
    currency: &str,
) -> Result<StreaksData> {
    let account: Option<AccountId> = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let currency = parse_currency(currency)?;
    let goal = filled(goal).map(|goal| number(&goal, "monthly_goal", Sum::new));
    let goal = goal.transpose()?;
    let today = portfolio.today();
    let found = portfolio.with(|store| Ok(store.streaks(scope, goal, currency, today)?))?;
    let missing: Vec<_> = found.missing.into_iter().collect();
    let months = found.last_months.into_iter().map(|month| MonthData {
        month: month.month.to_string(),
        purchases: month.purchases,
        amount: month.amount.map(decimal_text),
        counts: month.counts,
    });
    Ok(StreaksData {
        current: found.current.map(Into::into),
        longest: found.longest.map(Into::into),
        last_months: months.collect(),
        failure: (!missing.is_empty()).then(|| Error::MissingData(missing).into()),
        old_rates: old_rates_data(&found.old_rates),
    })
}
