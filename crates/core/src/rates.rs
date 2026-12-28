//! Exchange rates by day.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    Result,
    domain::{Currency, Rate},
    report::is_old_price,
    store::read_rates,
};

/// Exchange rates that a result uses although they are too old to do so without a word, like an
/// [old price](is_old_price): day of each such rate, by the day it converts on.
pub type OldRates = BTreeMap<Date, Date>;

#[derive(Debug, Default)]
pub(crate) struct Rates(BTreeMap<Date, Rate>);

impl Rates {
    pub(crate) fn read(db: &Connection) -> Result<Self> {
        let rates = read_rates(db)?.into_iter();
        Ok(Self(
            rates.map(|rate| (rate.date, rate.usd_per_eur)).collect(),
        ))
    }

    /// Converts with the latest rate on or before the date; `None` without one.
    pub(crate) fn convert(
        &self,
        amount: Decimal,
        from: Currency,
        to: Currency,
        date: Date,
    ) -> Result<Option<Decimal>> {
        self.convert_noting(amount, from, to, date, &mut OldRates::new())
    }

    /// Like [`convert`](Self::convert). Notes the rate if it is old.
    pub(crate) fn convert_noting(
        &self,
        amount: Decimal,
        from: Currency,
        to: Currency,
        date: Date,
        old: &mut OldRates,
    ) -> Result<Option<Decimal>> {
        if from == to || amount.is_zero() {
            return Ok(Some(amount));
        }
        let Some((&day, rate)) = self.0.range(..=date).next_back() else {
            return Ok(None);
        };
        if is_old_price(day, date) {
            old.insert(date, day);
        }
        rate.exchange(amount, from).map(Some)
    }
}
