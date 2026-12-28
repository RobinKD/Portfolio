//! How a performance or a price evolves over a period, on a limited number of days.

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    OldRates, Performance, Period, Result, Scope,
    domain::{
        Amount, Asset, AssetId, Currency, ManualValue, Minute, Split, Transaction, TransactionKind,
    },
    manual::value_on,
    math::{div, mul},
    position::Position,
    rates::Rates,
    record::select_id,
    report::{OldPrices, Report, is_old_price, latest_prices},
    store::{read_dated, read_transactions},
    worth::NetWorth,
};

/// More points than a chart can show side by side only take time.
const MAX_POINTS: i32 = 400;

/// The first day of a window of a period, then one every `step` days, and the last day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series<T> {
    /// Days between two points. The last two can be closer.
    pub step: i32,
    /// `None` if a price or an exchange rate the day needs is missing.
    pub points: Vec<(Date, Option<T>)>,
    /// Old exchange rates used for the last point.
    pub old_rates: OldRates,
    /// Old prices that the value of each point uses, in the same order.
    pub old_prices: Vec<OldPrices>,
    /// Those that the value at the start of the period uses, for a performance.
    pub old_opening: OldPrices,
}

/// A purchase or sale, counted in the units of today: adjusted for every later split, like prices.
/// Its price is in the currency of the asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    pub date: Date,
    pub time: Option<Minute>,
    pub kind: TransactionKind,
    pub quantity: Decimal,
    /// `None` if it was entered in the other currency and the day has no exchange rate.
    pub unit_price: Option<Decimal>,
    /// What the user entered, if it was in the other currency: neither converted nor adjusted.
    pub entered: Option<(Amount, Currency)>,
    /// Whether a later split changed the quantity and the price.
    pub adjusted: bool,
}

impl<T> Series<T> {
    fn new(step: i32, days: Vec<Date>, values: Vec<Option<T>>) -> Self {
        let points = days.into_iter().zip(values).collect();
        Self {
            step,
            points,
            old_rates: OldRates::new(),
            old_prices: Vec::new(),
            old_opening: OldPrices::new(),
        }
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
        window: Period,
        currency: Currency,
    ) -> Result<Self> {
        let (step, days) = sample(period, window);
        Ok(Self {
            report: Report::read(db, scope, period.start(), days.clone(), currency)?,
            scope,
            step,
            days,
        })
    }

    /// The performance from the start of the period to each day of the series.
    pub fn compute(self) -> Result<Series<Performance>> {
        let computed = self.report.compute(self.scope)?;
        Ok(Series {
            old_rates: computed.old_rates,
            old_prices: self.report.old_closing_prices(self.scope)?,
            old_opening: self.report.old_opening_prices(self.scope)?,
            ..Series::new(self.step, self.days, computed.performances)
        })
    }

    /// What the portfolio or an account is worth on each day of the series. Until the first known
    /// balance of an account, only its holdings count, and a manual item counts from its first value.
    pub fn compute_net_worth(self) -> Result<Series<NetWorth>> {
        let values = self.report.net_worths(self.scope)?.days?;
        let last = values.last().and_then(Option::as_ref);
        let old_rate = last.and_then(|worth| worth.old_rate);
        let old_rates = self.days.last().copied().zip(old_rate);
        Ok(Series {
            old_rates: old_rates.into_iter().collect(),
            old_prices: self.report.old_closing_prices(self.scope)?,
            ..Series::new(self.step, self.days, values)
        })
    }
}

/// The latest price on or before each day.
pub(crate) fn prices(
    db: &Connection,
    asset: AssetId,
    period: Period,
    window: Period,
) -> Result<Series<Amount>> {
    let (step, days) = sample(period, window);
    let prices = latest_prices(db, asset, &days)?;
    let old = prices.iter().zip(&days).map(|(price, &day)| {
        let old = price.filter(|price| is_old_price(price.date, day));
        old.map(|price| (asset, price.date)).into_iter().collect()
    });
    let old_prices = old.collect();
    let prices = prices.into_iter().map(|price| Some(price?.price)).collect();
    Ok(Series {
        old_prices,
        ..Series::new(step, days, prices)
    })
}

/// The value known on each day of a sorted list of values: the latest one on or before it.
pub(crate) fn manual_values(
    values: &[ManualValue],
    period: Period,
    window: Period,
) -> Series<Amount> {
    let (step, days) = sample(period, window);
    let known = days.iter().map(|&day| value_on(values, day));
    let known = known.map(|value| value.map(|value| value.amount)).collect();
    Series::new(step, days, known)
}

/// The purchases and sales of the period in all accounts, by date.
pub(crate) fn trades(db: &Connection, asset: AssetId, period: Period) -> Result<Vec<Trade>> {
    let currency = select_id::<Asset>(db, &asset.to_string())?.currency;
    let rates = Rates::read(db)?;
    let splits: Vec<Split> = read_dated(db, asset)?;
    let transactions = read_transactions(db, Scope::Asset(asset))?;
    let of_period = transactions
        .iter()
        .filter(|t| t.date >= period.start() && t.date <= period.end());
    let trades = of_period.map(|t| {
        let mut trade = adjust(t, &splits)?;
        if t.price_currency != currency
            && let Some(price) = trade.unit_price
        {
            trade.unit_price = rates.convert(price, t.price_currency, currency, t.date)?;
            trade.entered = Some((t.unit_price, t.price_currency));
        }
        Ok(trade)
    });
    trades.collect()
}

/// The price stays in the currency of the transaction.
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
        time: transaction.time,
        kind: transaction.kind,
        quantity,
        unit_price: Some(if adjusted && !quantity.is_zero() {
            div(mul(price, bought.get())?, quantity)?
        } else {
            price
        }),
        entered: None,
        adjusted,
    })
}

/// The days of the part of the window that is in the period. The period can have changed since the
/// window was chosen, so one outside becomes its closest day.
fn sample(period: Period, window: Period) -> (i32, Vec<Date>) {
    let within = |day: Date| day.clamp(period.start(), period.end());
    let (start, end) = (within(window.start()), within(window.end()));
    // The whole calendar has fewer days than an `i32` can count.
    let length = i32::try_from(start.duration_until(end).as_hours() / 24).unwrap_or(i32::MAX);
    let intervals = MAX_POINTS - 1;
    let step = (length / intervals + i32::from(length % intervals > 0)).max(1);
    let days = start.series(step.days()).take_while(|day| *day < end);
    (step, days.chain([end]).collect())
}
