//! What the portfolio or an account is worth: its holdings and everything else that has a value.
//!
//! It is separate from the [`Performance`](crate::Performance), which is about the holdings only:
//! money deposited is no gain, and what is not invested has no return.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Missing, OldRates, Result,
    cash::Ledger,
    domain::{AccountId, Currency},
    manual::ValuedItem,
    math::{add, sub},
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
    /// What the user owns without a market price, by its last known values.
    pub manual_assets: Decimal,
    /// What the user owes, by its last known values. Zero or below, so that the parts add up.
    pub debts: Decimal,
    /// Holdings + cash + manual assets + debts.
    pub total: Decimal,
    /// Day of the exchange rate that converts some of it, if it is [old](OldRates).
    pub old_rate: Option<Date>,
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

/// Adds up the holdings, the cash and the manual items at each of the `ends`, which are sorted.
pub(crate) fn net_worths(
    holdings: &[Holding<'_>],
    ledgers: &BTreeMap<AccountId, Ledger>,
    items: &[ValuedItem],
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
    let mut holdings = holdings.iter();
    let holdings = holdings.try_for_each(|holding| sums.add_holding(holding));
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
    for item in items {
        beyond_holdings |= ends.last().is_some_and(|&end| item.value_on(end).is_some());
        sums.add_item(item)?;
    }
    let days = sums.days.into_iter().map(|day| {
        let worth = |total| NetWorth {
            currency,
            holdings: day.holdings,
            cash: day.cash,
            estimated: day.estimated,
            manual_assets: day.manual_assets,
            debts: day.debts,
            total,
            old_rate: day.old_rate,
        };
        let complete = (!day.incomplete).then(|| day.total().map(worth));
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
    manual_assets: Decimal,
    debts: Decimal,
    /// Whether data was missing: a placeholder stands in for it in the sums.
    incomplete: bool,
    old_rate: Option<Date>,
}

impl Day {
    fn total(&self) -> Result<Decimal> {
        let [holdings, cash, assets, debts] =
            [self.holdings, self.cash, self.manual_assets, self.debts];
        add(add(add(holdings, cash)?, assets)?, debts)
    }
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

    fn add_item(&mut self, ValuedItem { item, values }: &ValuedItem) -> Result<()> {
        let mut values = values.iter().peekable();
        let mut amount = Decimal::ZERO;
        for (index, &end) in self.ends.iter().enumerate() {
            while let Some(value) = values.next_if(|value| value.date <= end) {
                amount = value.amount.get();
            }
            let amount = self.convert(index, amount, item.currency)?;
            let Some(day) = self.days.get_mut(index) else {
                continue;
            };
            if item.kind.is_debt() {
                day.debts = sub(day.debts, amount)?;
            } else {
                day.manual_assets = add(day.manual_assets, amount)?;
            }
        }
        Ok(())
    }

    /// Converts with the latest rate on or before the end.
    fn convert(&mut self, index: usize, amount: Decimal, from: Currency) -> Result<Decimal> {
        let Some(&date) = self.ends.get(index) else {
            return Ok(Decimal::ZERO);
        };
        let mut old = OldRates::new();
        let (rates, currency) = (self.rates, self.currency);
        let converted = rates.convert_noting(amount, from, currency, date, &mut old)?;
        if let (Some(rate), Some(day)) = (old.remove(&date), self.days.get_mut(index)) {
            day.old_rate = Some(rate);
        }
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
