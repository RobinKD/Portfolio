//! Exchange rates by day.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    Result,
    domain::{Currency, Rate},
    store::read_rates,
};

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
        if from == to || amount.is_zero() {
            return Ok(Some(amount));
        }
        let rate = self.0.range(..=date).next_back();
        rate.map(|(_, rate)| rate.exchange(amount, from))
            .transpose()
    }
}
