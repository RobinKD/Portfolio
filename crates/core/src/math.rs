//! Checked decimal arithmetic: overflow is an error, never a panic.

use rust_decimal::Decimal;

use crate::{Error, Result};

pub(crate) fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_add(b).ok_or(Error::Overflow)
}

pub(crate) fn sub(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_sub(b).ok_or(Error::Overflow)
}

pub(crate) fn mul(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_mul(b).ok_or(Error::Overflow)
}

/// Divides by a divisor the caller knows is not zero.
pub(crate) fn div(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_div(b).ok_or(Error::Overflow)
}

/// A converted price, which is only as exact as its exchange rate, or one that a split made endless:
/// 6 significant digits, and never less than cents.
#[must_use]
pub fn rounded_price(price: Decimal) -> Decimal {
    const CENTS: u32 = 2;
    let short = price.round_sf(6).unwrap_or(price);
    if short.scale() < CENTS {
        price.round_dp(CENTS)
    } else {
        short
    }
}
