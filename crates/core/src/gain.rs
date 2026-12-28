//! What part of an unrealised gain comes from the exchange rate.

use std::collections::BTreeSet;

use jiff::civil::Date;
use rust_decimal::{Decimal, RoundingStrategy};

use crate::{
    Error, Missing, Performance, Result,
    domain::Currency,
    math::{add, mul, sub},
    performance::{Holding, held_at_cost},
    position::timeline,
    rates::{OldRates, Rates},
};

const CENTS: u32 = 2;

/// The unrealised gain of an asset in another currency than its own, in two parts. They are in whole
/// cents, so that what the user reads adds up to the unrealised gain in cents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GainParts {
    /// What the asset gained in its own currency, converted with the rate of the valuation day.
    pub asset: Decimal,
    /// The rest: what the change of the exchange rate since the purchases, or the short sales, did to
    /// their amounts.
    pub exchange_rate: Decimal,
    /// Those that this needs, even if the gain itself does not.
    pub old_rates: OldRates,
}

/// Splits the unrealised gain of `performance`, which is about these holdings of one asset, in its
/// currency, on the day `end`. `None` if nothing is held then, or without another currency.
pub(crate) fn gain_parts(
    holdings: &[Holding<'_>],
    rates: &Rates,
    end: Date,
    performance: &Performance,
) -> Result<Option<GainParts>> {
    let mut old_rates = OldRates::new();
    let mut missing = BTreeSet::new();
    let mut convert = |amount: Decimal, from: Currency, to: Currency, date: Date| {
        let converted = rates.convert_noting(amount, from, to, date, &mut old_rates)?;
        if converted.is_none() {
            missing.insert(Missing::ExchangeRate { date });
        }
        Ok::<_, Error>(converted.unwrap_or_default())
    };
    let mut change = None;
    for holding in holdings {
        let data = holding.data;
        let currency = data.asset.currency;
        if currency == performance.currency {
            return Ok(None);
        }
        let mut events = timeline(holding.transactions.iter().copied(), &data.splits);
        events.retain(|event| event.date() <= end);
        let (position, cost) = held_at_cost(&events, |trade| {
            let amount = mul(trade.quantity.get(), trade.unit_price.get())?;
            convert(amount, trade.price_currency, currency, trade.date)
        })?;
        if position.is_empty() {
            continue;
        }
        let price = data.closing_prices.last().copied().flatten();
        let asset = data.asset.id;
        let price =
            price.ok_or_else(|| Error::MissingData(vec![Missing::Price { asset, date: end }]))?;
        let value = data.value(position, price, end)?;
        let gain = if position.is_short() {
            sub(cost, value)?
        } else {
            sub(value, cost)?
        };
        let gain = convert(gain, currency, performance.currency, end)?;
        change = Some(add(change.unwrap_or_default(), gain)?);
    }
    if !missing.is_empty() {
        return Err(Error::MissingData(missing.into_iter().collect()));
    }
    let Some(change) = change else {
        return Ok(None);
    };
    // The effect is rounded, not the change: it is then exactly zero with a constant rate.
    let cents = |amount: Decimal| {
        amount.round_dp_with_strategy(CENTS, RoundingStrategy::MidpointAwayFromZero)
    };
    let exchange_rate = cents(sub(performance.unrealised_gain, change)?);
    Ok(Some(GainParts {
        asset: sub(cents(performance.unrealised_gain), exchange_rate)?,
        exchange_rate,
        old_rates,
    }))
}
