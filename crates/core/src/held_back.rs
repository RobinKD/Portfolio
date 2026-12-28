//! Money received for units sold short, which the broker keeps until they are bought back.

use std::collections::BTreeMap;

use rust_decimal::Decimal;

use crate::{
    Result,
    domain::{Currency, TransactionKind},
    math::{add, mul, sub},
    position::{Event, Position},
};

/// What one account got for the units of an asset that it still owes, in the currency of each sale.
/// It is not in the cash. Buying units back releases their share of each amount.
#[derive(Debug, Default)]
pub(crate) struct HeldBack {
    position: Position,
    /// `None` if it is too large.
    amounts: BTreeMap<Currency, Option<Decimal>>,
}

impl HeldBack {
    /// In each currency, `None` if it is too large.
    pub(crate) const fn amounts(&self) -> &BTreeMap<Currency, Option<Decimal>> {
        &self.amounts
    }

    /// Follows an event of the [`timeline`](crate::position::timeline) and returns what it releases.
    ///
    /// It never fails, as the cash of the whole account depends on it. In a history that a merge made
    /// impossible, buying back more than what is owed releases all that remains, and a short sale of
    /// an asset that is held keeps nothing back, so nothing is released for it later.
    pub(crate) fn follow(&mut self, event: Event<'_>) -> Vec<(Currency, Option<Decimal>)> {
        let before = self.position;
        // Another part of the calculation tells about units that are too many.
        self.position = before.after(event).unwrap_or(before);
        let Event::Trade(trade) = event else {
            return Vec::new();
        };
        let is_possible = before.is_empty() || before.is_short();
        match trade.kind {
            TransactionKind::ShortSell if is_possible => {
                let amount = mul(trade.quantity.get(), trade.unit_price.get()).ok();
                let sum = self.amounts.entry(trade.price_currency);
                let sum = sum.or_insert(Some(Decimal::ZERO));
                *sum = sum.zip(amount).and_then(|(a, b)| add(a, b).ok());
            }
            TransactionKind::BuyBack if self.position.is_empty() => {
                return std::mem::take(&mut self.amounts).into_iter().collect();
            }
            TransactionKind::BuyBack => {
                let share = |amount: Decimal| -> Result<_> {
                    let released = { before }.apply(event, amount)?;
                    Ok((released, sub(amount, released)?))
                };
                let released = self.amounts.iter_mut().map(|(&currency, amount)| {
                    let shares = amount.and_then(|amount| share(amount).ok());
                    *amount = shares.map(|(_, left)| left);
                    (currency, shares.map(|(released, _)| released))
                });
                return released.collect();
            }
            _ => {}
        }
        Vec::new()
    }
}
