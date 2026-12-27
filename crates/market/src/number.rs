//! Exact decimals from the binary numbers in an answer.

use std::num::NonZeroU32;

use portfolio_core::domain::Amount;
use rust_decimal::Decimal;

use crate::{Error, Result};

/// Digits kept of a number that a source calculated. No price means more.
const SIGNIFICANT: u32 = 10;

/// Yahoo keeps prices as 32-bit numbers and writes them with the digits of a 64-bit one: 717.21
/// arrives as 717.2100219726562. The shortest text of the same 32-bit number is the price again.
/// Any other number is rounded to 10 significant digits.
pub(crate) fn decimal(value: f64) -> Result<Decimal> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the comparison finds out whether anything was lost"
    )]
    let single = value as f32;
    // The last digits of the text do not always give exactly the 64-bit number it came from.
    let is_single = (f64::from(single) - value).abs() <= value.abs() * 1e-14;
    let text = if is_single {
        single.to_string()
    } else {
        value.to_string()
    };
    // A number out of range is refused; digits too small to matter are rounded away.
    let exact: Decimal = text.parse().map_err(|_| Error::Unexpected)?;
    let rounded = if is_single {
        Some(exact)
    } else {
        exact.round_sf(SIGNIFICANT)
    };
    Ok(rounded.ok_or(Error::Unexpected)?.normalize())
}

/// A price, or `None` for zero, which stands for a day without one. A negative price is an error.
pub(crate) fn price(value: f64) -> Result<Option<Amount>> {
    let price = Amount::new(decimal(value)?).map_err(|_| Error::Unexpected)?;
    Ok((!price.get().is_zero()).then_some(price))
}

/// The parts of a split as whole numbers: 1.5 for 1 is 3 for 2.
pub(crate) fn ratio(numerator: f64, denominator: f64) -> Result<(NonZeroU32, NonZeroU32)> {
    let (mut after, mut before) = (decimal(numerator)?, decimal(denominator)?);
    while !(after.is_integer() && before.is_integer()) {
        after = after.checked_mul(Decimal::TEN).ok_or(Error::Unexpected)?;
        before = before.checked_mul(Decimal::TEN).ok_or(Error::Unexpected)?;
    }
    let (mut a, mut b) = (after, before);
    while !b.is_zero() {
        (a, b) = (b, a.checked_rem(b).ok_or(Error::Unexpected)?);
    }
    let part = |part: Decimal| {
        let part = u32::try_from(part.checked_div(a)?).ok()?;
        NonZeroU32::new(part)
    };
    part(after).zip(part(before)).ok_or(Error::Unexpected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_become_the_decimals_they_stand_for() {
        for (value, expected) in [
            (717.210_021_972_656_2, "717.21"),
            (44_034.902_343_75, "44034.902"),
            (122.440_002_441_406_24, "122.44"),
            (1.076_194_524_765_014_6, "1.0761945"),
            (1_444.768_599_376_271_6, "1444.768599"),
            (46_683.15, "46683.15"),
            (1e-12, "0.000000000001"),
            (0.0, "0"),
        ] {
            assert_eq!(decimal(value).unwrap().to_string(), expected);
        }
        for value in [f64::NAN, f64::INFINITY, 1e30, -1e30] {
            assert_eq!(decimal(value), Err(Error::Unexpected));
        }
    }

    #[test]
    fn splits_become_whole_numbers() {
        let ratio = |a, b| ratio(a, b).map(|(a, b)| (a.get(), b.get()));
        assert_eq!(ratio(10.0, 1.0), Ok((10, 1)));
        assert_eq!(ratio(1.5, 1.0), Ok((3, 2)));
        assert_eq!(ratio(1281.0, 1000.0), Ok((1281, 1000)));
        assert_eq!(ratio(2.0, 20.0), Ok((1, 10)));
        for (a, b) in [(0.0, 1.0), (1.0, 0.0), (0.0, 0.0), (-2.0, 1.0), (1e12, 1.0)] {
            assert_eq!(ratio(a, b), Err(Error::Unexpected));
        }
    }
}
