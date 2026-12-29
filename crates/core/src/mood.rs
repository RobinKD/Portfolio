//! How a value of the market compares with those of the past year.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Result,
    domain::Amount,
    math::{div, mul},
};

/// The last close, and its place among the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketMood {
    pub date: Date,
    pub close: Amount,
    pub others: usize,
    /// Whole percentage of the others that are lower. It is rounded down, so that it is never said to
    /// be higher than more days than it is. `None` without others.
    pub higher_than: Option<Decimal>,
}

impl MarketMood {
    /// `None` without any close.
    pub fn new(closes: &BTreeMap<Date, Amount>) -> Result<Option<Self>> {
        let Some((&date, &close)) = closes.last_key_value() else {
            return Ok(None);
        };
        let others = closes.len() - 1;
        let lower = closes.values().filter(|&&other| other < close).count();
        let higher_than = if others == 0 {
            None
        } else {
            let part = mul(lower.into(), Decimal::ONE_HUNDRED)?;
            Some(div(part, others.into())?.floor())
        };
        Ok(Some(Self {
            date,
            close,
            others,
            higher_than,
        }))
    }
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::*;

    /// The place of the last of these closes, one a day.
    fn place(closes: &[u32]) -> Option<u32> {
        let first = Date::constant(2026, 1, 1);
        let days = (0..).map(|day: i64| first.saturating_add(day.days()));
        let closes = closes
            .iter()
            .map(|&close| Amount::new(close.into()).unwrap());
        let mood = MarketMood::new(&days.zip(closes).collect()).unwrap();
        let place = mood.unwrap().higher_than;
        place.map(|percent| percent.try_into().unwrap())
    }

    #[test]
    fn the_last_close_has_a_place_among_the_others() {
        assert_eq!(place(&[10, 12, 14, 16, 15]), Some(75));
        assert_eq!(place(&[16, 10, 14, 12, 17]), Some(100));
        assert_eq!(place(&[10, 12, 14, 9]), Some(0));
        // The same value is not lower, and 2 of 3 are not 67 %.
        assert_eq!(place(&[15, 10, 12, 15]), Some(66));
        assert_eq!(place(&[15]), None);
        assert_eq!(MarketMood::new(&BTreeMap::new()).unwrap(), None);
    }
}
