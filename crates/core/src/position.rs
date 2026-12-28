//! Number of units held or owed in one account over time.

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Result,
    domain::{Amount, Quantity, Split, Transaction, TransactionKind},
    math::{add, div, mul, sub},
};

/// Something that changes the number of units held or owed.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Event<'a> {
    Split(&'a Split),
    Trade(&'a Transaction),
}

/// Orders of the transactions of a day. The first is the usual one, and the only one without units
/// sold short. The others are for a day that goes from owed units to held ones, or back.
const ORDERS: [[TransactionKind; 4]; 4] = {
    use TransactionKind::{Buy, BuyBack, Sell, ShortSell};
    [
        [Buy, Sell, ShortSell, BuyBack],
        [ShortSell, BuyBack, Buy, Sell],
        [Sell, ShortSell, BuyBack, Buy],
        [BuyBack, Buy, Sell, ShortSell],
    ]
};

impl Event<'_> {
    pub(crate) fn date(&self) -> Date {
        match self {
            Self::Split(split) => split.date,
            Self::Trade(transaction) => transaction.date,
        }
    }

    /// Place within a day: splits, then the transactions in this order.
    fn rank(&self, order: &[TransactionKind; 4]) -> Option<usize> {
        match self {
            Self::Split(_) => None,
            Self::Trade(trade) => order.iter().position(|kind| *kind == trade.kind),
        }
    }
}

/// Transactions of one holding and splits of its asset, in the order they apply.
///
/// Within a day, purchases come before sales. With units sold short, a day has the first of the
/// [`ORDERS`] that can have happened.
pub(crate) fn timeline<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
    splits: &'a [Split],
) -> Vec<Event<'a>> {
    let [usual, short_first, ..] = &ORDERS;
    let transactions = transactions.into_iter().map(Event::Trade);
    let mut events: Vec<_> = splits
        .iter()
        .map(Event::Split)
        .chain(transactions)
        .collect();
    events.sort_by_key(|event| (event.date(), event.rank(usual)));
    let is_short = |event: &Event<'_>| match event {
        Event::Split(_) => false,
        Event::Trade(trade) => trade.kind == TransactionKind::ShortSell,
    };
    let Some(first) = events.iter().position(is_short) else {
        return events;
    };
    let first = events.get(first).map(Event::date);
    let mut position = Position::EMPTY;
    for day in events.chunk_by_mut(|a, b| a.date() == b.date()) {
        if day.first().map(Event::date) >= first {
            let possible = ORDERS.iter().find(|order| {
                day.sort_by_key(|event| event.rank(order));
                let mut position = position;
                let mut events = day.iter();
                events.all(|event| position.apply(*event, Decimal::ZERO).is_ok())
            });
            if possible.is_none() {
                let order = if position.is_short() {
                    short_first
                } else {
                    usual
                };
                day.sort_by_key(|event| event.rank(order));
            }
        }
        for event in day {
            // The calculation itself tells about numbers that are too large.
            position = position.after(*event).unwrap_or(position);
        }
    }
    events
}

/// Units held, or owed once sold short, as the fraction `scaled / divisor`. An account never has
/// both of one asset.
///
/// The fraction keeps splits exact: after a 1:3 split, 10 units are 10/3 units. Rounding them to
/// 3.333... would wrongly refuse the sale of 10 units after a later 3:1 split.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Position {
    scaled: Decimal,
    divisor: u64,
    /// Whether the units are owed. Only means something if there are any.
    short: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Position {
    pub(crate) const EMPTY: Self = Self {
        scaled: Decimal::ZERO,
        divisor: 1,
        short: false,
    };

    /// The units of a transaction, whichever it is.
    pub(crate) fn of(quantity: Quantity) -> Self {
        Self {
            scaled: quantity.get(),
            ..Self::EMPTY
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.scaled.is_zero()
    }

    /// Whether units are owed.
    pub(crate) fn is_short(&self) -> bool {
        self.short && !self.is_empty()
    }

    /// Units held or owed, never below zero.
    pub(crate) fn quantity(&self) -> Result<Decimal> {
        div(self.scaled, self.divisor.into())
    }

    /// Units times price, dividing last to stay exact as long as possible. What it costs to buy them
    /// back, if they are owed.
    pub(crate) fn value(&self, price: Amount) -> Result<Decimal> {
        div(mul(self.scaled, price.get())?, self.divisor.into())
    }

    /// Applies an event. For a sale of units held or a purchase of units owed, returns the part of
    /// `cost` that belongs to these units; for anything else, zero.
    pub(crate) fn apply(&mut self, event: Event<'_>, cost: Decimal) -> Result<Decimal> {
        match event {
            Event::Split(split) => self.split(split)?,
            Event::Trade(trade) if trade.kind.opens() => self.open(trade)?,
            Event::Trade(trade) => return self.close(trade, cost),
        }
        Ok(Decimal::ZERO)
    }

    /// Like [`apply`](Self::apply) for a history that a merge made impossible: a sale of more than
    /// what is held leaves nothing, and what is impossible for another reason changes nothing.
    pub(crate) fn after(self, event: Event<'_>) -> Result<Self> {
        let mut after = self;
        match (after.apply(event, Decimal::ZERO), event) {
            (Ok(_), _) => Ok(after),
            (Err(error), Event::Trade(trade)) if error.is_impossible_holding() => {
                let is_sold_out = error.exceeds_units() && self.can_close(trade);
                Ok(if is_sold_out { Self::EMPTY } else { self })
            }
            (Err(error), _) => Err(error),
        }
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

    /// The most a sale can sell of what is held, or a purchase buy back of what is owed.
    pub(crate) fn closable(&self, trade: &Transaction) -> Result<Decimal> {
        if self.can_close(trade) {
            self.quantity()
        } else {
            Ok(Decimal::ZERO)
        }
    }

    /// Whether there are units, on the side this transaction takes them away from.
    fn can_close(&self, trade: &Transaction) -> bool {
        !self.is_empty() && self.short == (trade.kind == TransactionKind::BuyBack)
    }

    fn open(&mut self, trade: &Transaction) -> Result<()> {
        let short = trade.kind == TransactionKind::ShortSell;
        let (account, asset, date) = (trade.account, trade.asset, trade.date);
        match (self.is_empty(), self.short, short) {
            (false, true, false) => Err(Error::BuyWhileShort {
                account,
                asset,
                date,
            }),
            (false, false, true) => Err(Error::ShortWhileHeld {
                account,
                asset,
                date,
            }),
            _ => {
                self.scaled = add(self.scaled, self.scale(trade.quantity)?)?;
                self.short = short;
                Ok(())
            }
        }
    }

    fn close(&mut self, trade: &Transaction, cost: Decimal) -> Result<Decimal> {
        let closed = self.scale(trade.quantity)?;
        if self.can_close(trade) {
            // `quantity` rounds what a split made endless, such as 2/3. Selling the number it
            // reports sells everything, instead of being refused or leaving a unit in the last
            // decimal.
            if closed == self.scaled || trade.quantity.get() == self.quantity()? {
                *self = Self::EMPTY;
                return Ok(cost);
            }
            if closed < self.scaled {
                let cost_closed = div(mul(cost, closed)?, self.scaled)?;
                self.scaled = sub(self.scaled, closed)?;
                return Ok(cost_closed);
            }
        }
        let (account, asset, date) = (trade.account, trade.asset, trade.date);
        Err(if trade.kind == TransactionKind::BuyBack {
            Error::OverBuyBack {
                account,
                asset,
                date,
            }
        } else {
            Error::Oversell {
                account,
                asset,
                date,
            }
        })
    }

    fn scale(&self, quantity: Quantity) -> Result<Decimal> {
        mul(quantity.get(), self.divisor.into())
    }
}

/// Checks that every transaction of the timeline is possible at its moment.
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
