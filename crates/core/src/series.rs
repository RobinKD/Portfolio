//! How a performance or a price evolves over a period, on a limited number of days.

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    Performance, Period, Result, Scope,
    domain::{Amount, AssetId, Currency, Split, Transaction, TransactionKind},
    math::{div, mul},
    position::Position,
    report::{Report, latest_prices},
    store::{read_dated, read_transactions},
};

/// More points than a chart can show side by side only take time.
const MAX_POINTS: i32 = 400;

/// The first day of a period, then one every `step` days, and the last day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series<T> {
    /// Days between two points. The last two can be closer.
    pub step: i32,
    /// `None` if a price or an exchange rate the day needs is missing.
    pub points: Vec<(Date, Option<T>)>,
}

/// A purchase or sale, counted in the units of today: adjusted for every later split, like prices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    pub date: Date,
    pub kind: TransactionKind,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    /// Whether a later split changed the quantity and the price.
    pub adjusted: bool,
}

impl<T> Series<T> {
    fn new(step: i32, days: Vec<Date>, values: Vec<Option<T>>) -> Self {
        let points = days.into_iter().zip(values).collect();
        Self { step, points }
    }
}

/// Everything a series of performances needs. Reading it is quick, and computing the series, which
/// takes longer with thousands of transactions, no longer needs the [`Store`](crate::Store).
#[derive(Debug)]
pub struct SeriesInput {
    report: Report,
    scope: Scope,
    step: i32,
    days: Vec<Date>,
}

impl SeriesInput {
    pub(crate) fn read(
        db: &Connection,
        scope: Scope,
        period: Period,
        currency: Currency,
    ) -> Result<Self> {
        let (step, days) = sample(period);
        Ok(Self {
            report: Report::read(db, scope, period.start(), days.clone(), currency)?,
            scope,
            step,
            days,
        })
    }

    /// The performance from the start of the period to each day of the series.
    pub fn compute(self) -> Result<Series<Performance>> {
        let values = self.report.compute(self.scope)?.performances;
        Ok(Series::new(self.step, self.days, values))
    }
}

/// The latest price on or before each day.
pub(crate) fn prices(db: &Connection, asset: AssetId, period: Period) -> Result<Series<Amount>> {
    let (step, days) = sample(period);
    let prices = latest_prices(db, asset, &days)?.into_iter();
    let prices = prices.map(|price| price.map(|point| point.price)).collect();
    Ok(Series::new(step, days, prices))
}

/// The purchases and sales of the period in all accounts, by date.
pub(crate) fn trades(db: &Connection, asset: AssetId, period: Period) -> Result<Vec<Trade>> {
    let splits: Vec<Split> = read_dated(db, asset)?;
    let transactions = read_transactions(db, Scope::Asset(asset))?;
    let of_period = transactions
        .iter()
        .filter(|t| t.date >= period.start() && t.date <= period.end());
    of_period.map(|t| adjust(t, &splits)).collect()
}

fn adjust(transaction: &Transaction, splits: &[Split]) -> Result<Trade> {
    let (bought, price) = (transaction.quantity, transaction.unit_price.get());
    let mut position = Position::holding(bought);
    let mut adjusted = false;
    // A split applies before the transactions of its day.
    for split in splits.iter().filter(|split| split.date > transaction.date) {
        position.split(split)?;
        adjusted = true;
    }
    let quantity = position.quantity()?;
    Ok(Trade {
        date: transaction.date,
        kind: transaction.kind,
        quantity,
        unit_price: if adjusted && !quantity.is_zero() {
            div(mul(price, bought.get())?, quantity)?
        } else {
            price
        },
        adjusted,
    })
}

fn sample(period: Period) -> (i32, Vec<Date>) {
    let (start, end) = (period.start(), period.end());
    // The whole calendar has fewer days than an `i32` can count.
    let length = i32::try_from(start.duration_until(end).as_hours() / 24).unwrap_or(i32::MAX);
    let intervals = MAX_POINTS - 1;
    let step = (length / intervals + i32::from(length % intervals > 0)).max(1);
    let days = start.series(step.days()).take_while(|day| *day < end);
    (step, days.chain([end]).collect())
}
