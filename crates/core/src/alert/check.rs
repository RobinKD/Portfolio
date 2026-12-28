//! Compares the rule of an alert with the prices.
//!
//! What is compared is multiplied on both sides rather than divided, so that a threshold is reached
//! exactly at its value. Where the figures of the portfolio are already divided, the last digits do
//! not count.

use std::collections::BTreeMap;

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use super::{Reading, Unchecked};
use crate::{
    Error, Missing, PendingSplit, Report, Result, Scope,
    domain::{AlertRule, Asset, AssetId, Currency, PricePoint, PriceThreshold, Side, Split},
    market::{ReportedSplit, is_near, is_same, pending_splits},
    math::{div, mul, rounded_price, sub},
    record::select_id,
    report::{is_old_price, latest_prices},
    store::read_dated,
};

type Checked<T> = std::result::Result<T, Stop>;

/// Why a check ends early.
enum Stop {
    /// It concerns this alert alone.
    Unchecked(Unchecked),
    Failed(Error),
}

impl From<Unchecked> for Stop {
    fn from(reason: Unchecked) -> Self {
        Self::Unchecked(reason)
    }
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        let reason = match &error {
            Error::Overflow => Unchecked::TooLarge,
            Error::Oversell { asset, .. }
            | Error::OverBuyBack { asset, .. }
            | Error::BuyWhileShort { asset, .. }
            | Error::ShortWhileHeld { asset, .. } => Unchecked::Oversold(*asset),
            Error::MissingData(missing) => {
                let price = missing.iter().find_map(|missing| match missing {
                    Missing::Price { asset, .. } => Some(*asset),
                    Missing::ExchangeRate { .. } => None,
                });
                price.map_or(Unchecked::NoRate, Unchecked::NoPrice)
            }
            _ => return Self::Failed(error),
        };
        Self::Unchecked(reason)
    }
}

/// The portfolio during one check of all alerts. `db` is in a transaction.
pub(super) struct Market<'a> {
    db: &'a Connection,
    today: Date,
    /// Read once an alert needs it, like the values.
    pending: Option<Vec<PendingSplit>>,
    values: BTreeMap<Currency, std::result::Result<Decimal, Unchecked>>,
}

impl<'a> Market<'a> {
    pub(super) const fn new(db: &'a Connection, today: Date) -> Self {
        Self {
            db,
            today,
            pending: None,
            values: BTreeMap::new(),
        }
    }

    /// Day of the latest price, unless the price is old or uncertain.
    pub(super) fn price_day(&mut self, asset: AssetId) -> Result<Option<Date>> {
        let price = separate(self.latest_price(asset))?;
        Ok(price.ok().map(|price| price.date))
    }

    /// What an alert on the change of the day looks at, without a threshold.
    pub(super) fn change_of_day(
        &mut self,
        asset: AssetId,
    ) -> Result<std::result::Result<Decimal, Unchecked>> {
        let reading = self.day_change(asset, Side::Above, Decimal::ZERO);
        separate(reading.map(|reading| reading.value))
    }

    /// What the alert looks at, or why it cannot be checked.
    pub(super) fn read(
        &mut self,
        rule: &AlertRule,
    ) -> Result<std::result::Result<Reading, Unchecked>> {
        let reading = match *rule {
            AlertRule::Price {
                asset,
                side,
                threshold,
            } => self.price(asset, side, &threshold),
            AlertRule::DayChange {
                asset,
                side,
                percent,
            } => self.day_change(asset, side, percent.get()),
            AlertRule::Gain {
                asset,
                side,
                percent,
            } => self.gain(asset, side, percent.get()),
            AlertRule::Value {
                side,
                amount,
                currency,
            } => self.value(side, amount.get(), currency),
        };
        separate(reading)
    }

    fn price(&mut self, id: AssetId, side: Side, threshold: &PriceThreshold) -> Checked<Reading> {
        let asset: Asset = select_id(self.db, &id.to_string())?;
        if asset.currency != threshold.currency {
            return Err(Unchecked::OtherCurrency.into());
        }
        let point = self.latest_price(id)?;
        let ratio = Ratio::since(self.db, id, threshold.entered_on, self.today)?;
        let price = point.price.get();
        let (left, right) = (
            mul(price, ratio.after)?,
            mul(threshold.price.get(), ratio.before)?,
        );
        Ok(Reading {
            value: price,
            reached: is_reached(side, left, right),
            price_day: Some(point.date),
        })
    }

    fn day_change(&mut self, asset: AssetId, side: Side, percent: Decimal) -> Checked<Reading> {
        let latest = self.latest_price(asset)?;
        let before = latest.date.saturating_sub(1.day());
        let earlier = latest_prices(self.db, asset, &[before])?.pop().flatten();
        // Compared with a price of long ago, it would not be the change of a day.
        let earlier = earlier.filter(|earlier| {
            !is_old_price(earlier.date, latest.date) && !earlier.price.get().is_zero()
        });
        let earlier = earlier.ok_or(Unchecked::NoEarlierPrice)?;
        let splits = splits_of(self.db, asset)?;
        let between = |split: &&Split| earlier.date < split.date && split.date <= latest.date;
        if let Some(split) = splits.iter().find(between) {
            return Err(Unchecked::Split(asset, split.date).into());
        }
        let (value, reached) = change(latest.price.get(), earlier.price.get(), side, percent)?;
        Ok(Reading {
            value,
            reached,
            price_day: Some(latest.date),
        })
    }

    fn gain(&mut self, id: AssetId, side: Side, percent: Decimal) -> Checked<Reading> {
        let asset: Asset = select_id(self.db, &id.to_string())?;
        self.require_no_pending(id)?;
        // At the close of today, everything that happened is before the period: only the units
        // still held need the exchange rates of their purchases, and no older price.
        let tomorrow = self.today.tomorrow().map_err(|_| Error::Overflow)?;
        let scope = Scope::Asset(id);
        let ends = vec![self.today];
        let report = Report::read(self.db, scope, tomorrow, ends, asset.currency)?;
        if report.held_assets()?.is_empty() {
            return Err(Unchecked::NothingHeld.into());
        }
        let point = self.price_of_units(id)?;
        let held = report.performance(scope)?;
        // A short sale gains when the price falls: the gain is compared, not the value.
        let capital = held.committed_capital().ok_or(Error::Overflow)?;
        if capital.is_zero() {
            return Err(Unchecked::NoCost.into());
        }
        let (value, reached) = ratio(held.unrealised_gain, capital, side, percent)?;
        let limit = signed(side, percent);
        let is_there = is_same_but_rounded(value, limit, Decimal::ONE)?;
        let (value, reached) = if is_there {
            (limit, true)
        } else {
            (value, reached)
        };
        Ok(Reading {
            value,
            reached,
            price_day: Some(point.date),
        })
    }

    fn value(&mut self, side: Side, amount: Decimal, currency: Currency) -> Checked<Reading> {
        let known = if let Some(value) = self.values.get(&currency) {
            *value
        } else {
            let value = separate(self.market_value(currency))?;
            self.values.insert(currency, value);
            value
        };
        let value = known?;
        let is_there = is_same_but_rounded(value, amount, amount)?;
        let value = if is_there { amount } else { value };
        Ok(Reading {
            value,
            reached: is_reached(side, value, amount),
            price_day: None,
        })
    }

    /// Market value of all holdings, if each of them has a price that means something.
    fn market_value(&mut self, currency: Currency) -> Checked<Decimal> {
        if let Some(pending) = self.pending()?.first() {
            return Err(Unchecked::PendingSplit(pending.split.asset).into());
        }
        let (db, today) = (self.db, self.today);
        let report = Report::read(db, Scope::Portfolio, today, vec![today], currency)?;
        let held = report.held_assets()?;
        if held.is_empty() {
            return Err(Unchecked::NothingHeld.into());
        }
        for asset in held {
            self.price_of_units(asset)?;
        }
        Ok(report.market_value()?)
    }

    /// The price to use today, unless it is old or uncertain.
    fn latest_price(&mut self, asset: AssetId) -> Checked<PricePoint> {
        self.require_no_pending(asset)?;
        let latest = latest_prices(self.db, asset, &[self.today])?;
        let latest = latest.into_iter().next().flatten();
        let latest = latest.ok_or(Unchecked::NoPrice(asset))?;
        if is_old_price(latest.date, self.today) {
            return Err(Unchecked::OldPrice(asset, latest.date).into());
        }
        // Once a split is recorded, the prices before it are only adjusted by the next update.
        let splits = splits_of(self.db, asset)?;
        let after = |split: &&Split| latest.date < split.date && split.date <= self.today;
        match splits.iter().find(after) {
            Some(split) => Err(Unchecked::Split(asset, split.date).into()),
            None => Ok(latest),
        }
    }

    /// The latest price, if it is one of the units a report counts: it applies a recorded split that
    /// is still to come, but no price does.
    fn price_of_units(&mut self, asset: AssetId) -> Checked<PricePoint> {
        let price = self.latest_price(asset)?;
        let splits: Vec<Split> = read_dated(self.db, asset)?;
        match splits.iter().find(|split| split.date > self.today) {
            Some(split) => Err(Unchecked::Split(asset, split.date).into()),
            None => Ok(price),
        }
    }

    fn require_no_pending(&mut self, asset: AssetId) -> Checked<()> {
        let mut pending = self.pending()?.iter();
        if pending.any(|pending| pending.split.asset == asset) {
            return Err(Unchecked::PendingSplit(asset).into());
        }
        Ok(())
    }

    fn pending(&mut self) -> Result<&[PendingSplit]> {
        let pending = match self.pending.take() {
            Some(pending) => pending,
            None => pending_splits(self.db)?,
        };
        Ok(self.pending.insert(pending))
    }
}

fn separate<T>(checked: Checked<T>) -> Result<std::result::Result<T, Unchecked>> {
    match checked {
        Ok(value) => Ok(Ok(value)),
        Err(Stop::Unchecked(reason)) => Ok(Err(reason)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

fn is_reached(side: Side, value: Decimal, threshold: Decimal) -> bool {
    match side {
        Side::Above => value >= threshold,
        Side::Below => value <= threshold,
    }
}

/// How far a value is from another one above zero, in percent, and whether it is as far as asked.
fn change(value: Decimal, from: Decimal, side: Side, percent: Decimal) -> Result<(Decimal, bool)> {
    ratio(sub(value, from)?, from, side, percent)
}

/// What a difference is of an amount above zero, in percent, and whether it is as much as asked.
fn ratio(
    difference: Decimal,
    from: Decimal,
    side: Side,
    percent: Decimal,
) -> Result<(Decimal, bool)> {
    let difference = mul(difference, Decimal::ONE_HUNDRED)?;
    let reached = is_reached(side, difference, mul(from, signed(side, percent))?);
    Ok((div(difference, from)?, reached))
}

fn signed(side: Side, percent: Decimal) -> Decimal {
    match side {
        Side::Above => percent,
        Side::Below => -percent,
    }
}

/// Whether only rounding can keep a value from a threshold. The cost of what is left after a sale
/// and a converted value are divided, which leaves 28 digits: far more than anyone enters.
fn is_same_but_rounded(value: Decimal, threshold: Decimal, scale: Decimal) -> Result<bool> {
    let margin = mul(scale, Decimal::new(1, 20))?;
    Ok(sub(value, threshold)?.abs() <= margin)
}

/// What splits made of the units: `before` of them are now `after`.
struct Ratio {
    before: Decimal,
    after: Decimal,
}

impl Ratio {
    /// Of the splits after a day. One to come changes no price yet.
    fn since(db: &Connection, asset: AssetId, day: Date, today: Date) -> Result<Self> {
        let mut ratio = Self {
            before: Decimal::ONE,
            after: Decimal::ONE,
        };
        for split in splits_of(db, asset)? {
            if day < split.date && split.date <= today {
                ratio.before = mul(ratio.before, split.denominator.get().into())?;
                ratio.after = mul(ratio.after, split.numerator.get().into())?;
            }
        }
        Ok(ratio)
    }
}

/// The threshold of a price in the units of today, or `None` if it is as it was entered.
pub(super) fn adjusted_threshold(
    db: &Connection,
    rule: &AlertRule,
    today: Date,
) -> Result<Option<Decimal>> {
    let AlertRule::Price {
        asset, threshold, ..
    } = rule
    else {
        return Ok(None);
    };
    let adjusted = || {
        let Ratio { before, after } = Ratio::since(db, *asset, threshold.entered_on, today)?;
        if before == after {
            return Ok(None);
        }
        let exact = div(mul(threshold.price.get(), before)?, after)?;
        Ok(Some(rounded_price(exact)))
    };
    match adjusted() {
        // Its check says so.
        Err(Error::Overflow) => Ok(None),
        adjusted => adjusted,
    }
}

/// Splits that the prices of an asset are adjusted for: those of the portfolio, and those its source
/// reports. The user may have ignored one, because their quantities already count it, or was never
/// asked, because nothing was held then: the prices changed all the same. If the user recorded another
/// ratio for the same event, the prices still follow the reported one.
fn splits_of(db: &Connection, asset: AssetId) -> Result<Vec<Split>> {
    let mut recorded: Vec<Split> = read_dated(db, asset)?;
    let reported: Vec<ReportedSplit> = read_dated(db, asset)?;
    let mut others: Vec<Split> = Vec::new();
    for &ReportedSplit { split, .. } in &reported {
        let mut known = recorded.iter().chain(&others);
        if !known.any(|known| is_same(known, &split)) {
            let is_reported = |known: &Split| reported.iter().any(|r| is_same(known, &r.split));
            recorded.retain(|known| !is_near(known, &split) || is_reported(known));
            others.push(split);
        }
    }
    recorded.append(&mut others);
    Ok(recorded)
}
