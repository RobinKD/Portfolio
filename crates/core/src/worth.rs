//! What the portfolio or an account is worth: its holdings and everything else that has a value.
//!
//! It is separate from the [`Performance`](crate::Performance), which is about the holdings only:
//! money deposited is no gain, and what is not invested has no return.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Missing, Result,
    cash::Ledger,
    domain::{AccountId, Currency},
    math::add,
    performance::Holding,
    position::{Position, timeline},
    rates::Rates,
};

/// Value at the close of a day, converted with the rate of this day. Not rounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetWorth {
    pub currency: Currency,
    /// Market value of the holdings, exactly like in the performance.
    pub holdings: Decimal,
    /// Cash of the accounts with a known balance so far.
    pub cash: Decimal,
    /// Whether some of the cash is an [estimate](crate::CashBalance::estimated).
    pub estimated: bool,
    /// Holdings + cash.
    pub total: Decimal,
}

/// The net worth on several days.
#[derive(Debug)]
pub(crate) struct NetWorths {
    /// `None` if data the day needs is missing. An error only matters to who needs a net worth.
    pub(crate) days: Result<Vec<Option<NetWorth>>>,
    /// Data missing for the last day.
    pub(crate) missing: BTreeSet<Missing>,
    /// Whether there is something else than holdings on the last day.
    pub(crate) beyond_holdings: bool,
}

/// Adds up the holdings and the cash at each of the `ends`, which are sorted.
pub(crate) fn net_worths(
    holdings: &[Holding<'_>],
    ledgers: &BTreeMap<AccountId, Ledger>,
    rates: &Rates,
    ends: &[Date],
    currency: Currency,
) -> Result<NetWorths> {
    let mut sums = Sums {
        ends,
        currency,
        rates,
        days: vec![Day::default(); ends.len()],
        missing: BTreeSet::new(),
    };
    let holdings = holdings.iter();
    let holdings = holdings
        .map(|holding| sums.add_holding(holding))
        .collect::<Result<()>>();
    let mut beyond_holdings = false;
    for ledger in ledgers.values() {
        ledger.follow(rates, ends, |index, balances| {
            beyond_holdings |= index + 1 == ends.len() && !balances.is_empty();
            for (&currency, balance) in balances {
                sums.miss(index, balance.missing.iter().copied());
                let amount = sums.convert(index, balance.amount()?, currency)?;
                if let Some(day) = sums.days.get_mut(index) {
                    day.cash = add(day.cash, amount)?;
                    day.estimated |= balance.estimated;
                }
            }
            Ok(())
        })?;
    }
    let days = sums.days.into_iter().map(|day| {
        let worth = |total| NetWorth {
            currency,
            holdings: day.holdings,
            cash: day.cash,
            estimated: day.estimated,
            total,
        };
        let complete = (!day.incomplete).then(|| add(day.holdings, day.cash).map(worth));
        complete.transpose()
    });
    Ok(NetWorths {
        days: holdings.and_then(|()| days.collect()),
        missing: sums.missing,
        beyond_holdings,
    })
}

#[derive(Debug, Clone, Default)]
struct Day {
    holdings: Decimal,
    cash: Decimal,
    estimated: bool,
    /// Whether data was missing: a placeholder stands in for it in the sums.
    incomplete: bool,
}

struct Sums<'a> {
    ends: &'a [Date],
    currency: Currency,
    rates: &'a Rates,
    days: Vec<Day>,
    /// For the last end.
    missing: BTreeSet<Missing>,
}

impl Sums<'_> {
    fn add_holding(&mut self, holding: &Holding<'_>) -> Result<()> {
        let data = holding.data;
        let events = timeline(holding.transactions.iter().copied(), &data.splits);
        let mut events = events.into_iter().peekable();
        let mut position = Position::EMPTY;
        for (index, &date) in self.ends.iter().enumerate() {
            while let Some(event) = events.next_if(|event| event.date() <= date) {
                position.apply(event, Decimal::ZERO)?;
            }
            if position.is_empty() {
                continue;
            }
            let price = data.closing_prices.get(index).copied().flatten();
            let value = if let Some(point) = price {
                data.value(position, point, date)?
            } else {
                let asset = data.asset.id;
                self.miss(index, [Missing::Price { asset, date }]);
                // Report a missing rate of the same day in the same go.
                Decimal::ONE
            };
            let value = self.convert(index, value, data.asset.currency)?;
            if let Some(day) = self.days.get_mut(index) {
                day.holdings = add(day.holdings, value)?;
            }
        }
        Ok(())
    }

    /// Converts with the latest rate on or before the end.
    fn convert(&mut self, index: usize, amount: Decimal, from: Currency) -> Result<Decimal> {
        let Some(&date) = self.ends.get(index) else {
            return Ok(Decimal::ZERO);
        };
        let converted = self.rates.convert(amount, from, self.currency, date)?;
        if converted.is_none() {
            self.miss(index, [Missing::ExchangeRate { date }]);
        }
        Ok(converted.unwrap_or_default())
    }

    fn miss(&mut self, index: usize, missing: impl IntoIterator<Item = Missing>) {
        let mut missing = missing.into_iter().peekable();
        if let Some(day) = self.days.get_mut(index) {
            day.incomplete |= missing.peek().is_some();
        }
        if index + 1 == self.ends.len() {
            self.missing.extend(missing);
        }
    }
}
