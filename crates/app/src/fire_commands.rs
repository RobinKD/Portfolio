//! Commands of the FIRE simulator.

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Course, FirePlan, Period, Scope, Simulation, WithdrawalRate, YearlyRate, domain::Sum,
    yearly_expenses,
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, filled, number},
    evolution::{OldPrice, held, is_uncertain, old_prices},
    manual_commands::{OldItem, old_items},
    overview::{OldRateData, old_rates_data},
    risk_commands::monthly_expenses,
};

type Result<T> = std::result::Result<T, ApiError>;

/// What the portfolio is worth today, and what makes it less certain.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FireStart {
    /// The net worth without the goods.
    without_goods: String,
    with_goods: String,
    goods: String,
    /// Zero or below, and counted in both.
    debts: String,
    /// Some of the cash is an estimate.
    estimated: bool,
    /// A reported split waits for the user.
    uncertain: bool,
    old: Vec<OldPrice>,
    old_rates: Vec<OldRateData>,
    old_items: Vec<OldItem>,
}

/// The wealth to start from, for the whole portfolio: goods and debts belong to no account. Data it
/// lacks is an error that names it.
#[command(async)]
pub fn fire_start(portfolio: State<'_, Portfolio>, currency: &str) -> Result<FireStart> {
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    let period = Period::new(today, today)?;
    portfolio.with(|store| {
        let worth = store.report(period, currency)?.wealth()?;
        let without_goods = worth.total.checked_sub(worth.manual_assets);
        let assets = held(store, Scope::Portfolio, today)?;
        Ok(FireStart {
            without_goods: decimal_text(without_goods.ok_or(ApiError::Overflow)?),
            with_goods: decimal_text(worth.total),
            goods: decimal_text(worth.manual_assets),
            debts: decimal_text(worth.debts),
            estimated: worth.estimated,
            uncertain: is_uncertain(store, Scope::Portfolio, period)?,
            old: old_prices(store, assets, period)?,
            old_rates: old_rates_data(&worth.old_rates),
            old_items: old_items(store, today)?,
        })
    })
}

/// What the user entered. Nothing is guessed in place of what they did not.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FireEntries {
    start: Option<String>,
    saving: Option<String>,
    expenses: Option<String>,
    /// Those of the risk analysis, as the device remembers them. Only used without the above.
    monthly_expenses: Option<String>,
    withdrawal_rate: String,
    annual_return: String,
    inflation: String,
}

/// In the money of today. Each part is `None` as long as an entry it needs is missing.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FireResult {
    /// The expenses of a year, if they come from those of a month.
    #[serde(skip_serializing_if = "Option::is_none")]
    from_monthly: Option<String>,
    /// What the wealth pays for each month.
    monthly: Option<String>,
    target: Option<String>,
    outlook: Option<Outlook>,
}

#[derive(Debug, Serialize)]
struct Outlook {
    lower: Reached,
    entered: Reached,
    higher: Reached,
    /// Nothing if the target is reached already.
    points: Vec<FirePoint>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Reached {
    annual_return: String,
    /// `None` if it is not within a hundred years.
    months: Option<u32>,
    date: Option<String>,
}

/// The wealth on a day with each return, in whole units: more digits would say too much. `None` once
/// the target is reached, or nothing is left.
#[derive(Debug, Serialize)]
struct FirePoint {
    date: String,
    lower: Option<String>,
    entered: Option<String>,
    higher: Option<String>,
}

/// Reads nothing of the portfolio: it only computes with the entries.
#[command(async)]
pub fn simulate_fire(portfolio: State<'_, Portfolio>, entries: FireEntries) -> Result<FireResult> {
    let entered = |text, field| {
        let text: Option<String> = filled(text);
        text.map(|text| number(&text, field, Ok)).transpose()
    };
    let start = entered(entries.start, "start")?;
    let saving = entered(entries.saving, "saving")?;
    let expenses = filled(entries.expenses);
    let expenses = expenses.map(|text| number(&text, "expenses", Sum::new));
    let rate = number(
        &entries.withdrawal_rate,
        "withdrawal_rate",
        WithdrawalRate::new,
    )?;
    let annual_return = number(&entries.annual_return, "annual_return", YearlyRate::new)?;
    let inflation = number(&entries.inflation, "inflation", YearlyRate::new)?;

    let expenses = expenses.transpose()?;
    let from_monthly = if expenses.is_none() {
        // This page cannot correct what is wrong with them, so they never fail it.
        let monthly = monthly_expenses(entries.monthly_expenses).ok().flatten();
        let yearly = monthly.and_then(|monthly| yearly_expenses(monthly).ok());
        yearly.filter(|expenses| rate.target(*expenses).is_ok())
    } else {
        None
    };
    let expenses = expenses.or(from_monthly);
    let target = expenses.map(|expenses| rate.target(expenses));
    let target = target.transpose()?;
    let outlook = if let (Some(start), Some(saving), Some(target)) = (start, saving, target) {
        let plan = FirePlan {
            start,
            saving,
            target,
            annual_return,
            inflation,
        };
        Some(Outlook::new(&plan.simulate()?, portfolio.today())?)
    } else {
        None
    };
    let monthly = start.map(|start| rate.monthly(start)).transpose()?;
    Ok(FireResult {
        from_monthly: from_monthly.map(|expenses| decimal_text(expenses.get())),
        monthly: monthly.map(decimal_text),
        target: target.map(decimal_text),
        outlook,
    })
}

impl Outlook {
    fn new(simulation: &Simulation, today: Date) -> Result<Self> {
        let Simulation {
            lower,
            entered,
            higher,
        } = simulation;
        let months = shown_months([lower, entered, higher]).into_iter();
        let points = months.map(|month| {
            let wealth = |course: &Course| {
                let index = usize::try_from(month).ok()?;
                let wealth = course.wealth.get(index)?;
                Some(decimal_text(wealth.round_dp(0)))
            };
            Ok(FirePoint {
                date: after(today, month)?,
                lower: wealth(lower),
                entered: wealth(entered),
                higher: wealth(higher),
            })
        });
        Ok(Self {
            lower: Reached::new(lower, today)?,
            entered: Reached::new(entered, today)?,
            higher: Reached::new(higher, today)?,
            points: points.collect::<Result<_>>()?,
        })
    }
}

impl Reached {
    fn new(course: &Course, today: Date) -> Result<Self> {
        let date = course.months.map(|months| after(today, months));
        Ok(Self {
            annual_return: decimal_text(course.annual_return.get()),
            months: course.months,
            date: date.transpose()?,
        })
    }
}

fn after(today: Date, months: u32) -> Result<String> {
    let date = today.checked_add(i64::from(months).months());
    Ok(date.map_err(|_| ApiError::InvalidPeriod)?.to_string())
}

/// Months of the chart: each one of a short plan, or one a year, and the last ones of each course.
///
/// A course that takes much longer than the one entered would leave no room for it, so it is cut at
/// twice its time.
fn shown_months(courses: [&Course; 3]) -> BTreeSet<u32> {
    const LONG: u32 = 36;
    let [_, entered, _] = courses;
    let ends = courses.map(|course| {
        let months = course.wealth.len().saturating_sub(1);
        u32::try_from(months).unwrap_or(FirePlan::MAX_MONTHS)
    });
    let longest = ends.into_iter().max().unwrap_or_default();
    let end = entered
        .months
        .map_or(longest, |months| longest.min(2 * months));
    if end == 0 {
        return BTreeSet::new();
    }
    let step = if end > LONG { 12 } else { 1 };
    let regular = (0..=end).filter(|month| month % step == 0);
    let ends = ends.into_iter().chain([end]).filter(|&month| month <= end);
    regular.chain(ends).collect()
}
