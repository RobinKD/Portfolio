//! Number of units held in one account over time.

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Result,
    domain::{Amount, Quantity, Split, Transaction, TransactionKind},
    math::{add, div, mul, sub},
};

/// Something that changes the number of units held.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Event<'a> {
    Split(&'a Split),
    Buy(&'a Transaction),
    Sell(&'a Transaction),
}

impl Event<'_> {
    pub(crate) fn date(&self) -> Date {
        match self {
            Self::Split(split) => split.date,
            Self::Buy(transaction) | Self::Sell(transaction) => transaction.date,
        }
    }

    /// Order within a day: splits, then buys, then sells.
    fn rank(&self) -> u8 {
        match self {
            Self::Split(_) => 0,
            Self::Buy(_) => 1,
            Self::Sell(_) => 2,
        }
    }
}

/// Transactions of one holding and splits of its asset, in the order they apply.
pub(crate) fn timeline<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
    splits: &'a [Split],
) -> Vec<Event<'a>> {
    let transactions = transactions
        .into_iter()
        .map(|transaction| match transaction.kind {
            TransactionKind::Buy => Event::Buy(transaction),
            TransactionKind::Sell => Event::Sell(transaction),
        });
    let mut events: Vec<_> = splits
        .iter()
        .map(Event::Split)
        .chain(transactions)
        .collect();
    events.sort_by_key(|event| (event.date(), event.rank()));
    events
}

/// Units held, as the fraction `scaled / divisor`.
///
/// The fraction keeps splits exact: after a 1:3 split, 10 units are 10/3 units. Rounding them to
/// 3.333... would wrongly refuse the sale of 10 units after a later 3:1 split.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Position {
    scaled: Decimal,
    divisor: u64,
}

impl Position {
    pub(crate) const EMPTY: Self = Self {
        scaled: Decimal::ZERO,
        divisor: 1,
    };

    pub(crate) fn holding(quantity: Quantity) -> Self {
        Self {
            scaled: quantity.get(),
            divisor: 1,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.scaled.is_zero()
    }

    pub(crate) fn quantity(&self) -> Result<Decimal> {
        div(self.scaled, self.divisor.into())
    }

    /// Units times price, dividing last to stay exact as long as possible.
    pub(crate) fn value(&self, price: Amount) -> Result<Decimal> {
        div(mul(self.scaled, price.get())?, self.divisor.into())
    }

    /// Applies an event. For a sale, returns the part of `cost` that belongs to the units sold;
    /// for anything else, zero.
    pub(crate) fn apply(&mut self, event: Event<'_>, cost: Decimal) -> Result<Decimal> {
        match event {
            Event::Split(split) => self.split(split)?,
            Event::Buy(transaction) => {
                self.scaled = add(self.scaled, self.scale(transaction.quantity)?)?;
            }
            Event::Sell(transaction) => return self.sell(transaction, cost),
        }
        Ok(Decimal::ZERO)
    }

    pub(crate) fn split(&mut self, split: &Split) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        let numerator = u64::from(split.numerator.get());
        let common = gcd(numerator, self.divisor);
        self.scaled = mul(self.scaled, (numerator / common).into())?;
        self.divisor = (self.divisor / common)
            .checked_mul(split.denominator.get().into())
            .ok_or(Error::Overflow)?;
        Ok(())
    }

    fn sell(&mut self, sale: &Transaction, cost: Decimal) -> Result<Decimal> {
        let sold = self.scale(sale.quantity)?;
        // `quantity` rounds what a split made endless, such as 2/3. Selling the number it reports
        // sells everything, instead of being refused or leaving a unit in the last decimal.
        if sold == self.scaled || sale.quantity.get() == self.quantity()? {
            *self = Self::EMPTY;
            return Ok(cost);
        }
        if sold > self.scaled {
            return Err(Error::Oversell {
                account: sale.account,
                asset: sale.asset,
                date: sale.date,
            });
        }
        let cost_sold = div(mul(cost, sold)?, self.scaled)?;
        self.scaled = sub(self.scaled, sold)?;
        Ok(cost_sold)
    }

    fn scale(&self, quantity: Quantity) -> Result<Decimal> {
        mul(quantity.get(), self.divisor.into())
    }
}

/// Checks that no sale of the timeline exceeds the units held at that moment.
pub(crate) fn check(events: &[Event<'_>]) -> Result<()> {
    let mut position = Position::EMPTY;
    for event in events {
        position.apply(*event, Decimal::ZERO)?;
    }
    Ok(())
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
