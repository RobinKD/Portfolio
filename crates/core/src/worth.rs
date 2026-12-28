//! What the portfolio or an account is worth: its holdings and everything else that has a value.
//!
//! It is separate from the [`Performance`](crate::Performance), which is about the holdings only:
//! money deposited is no gain, and what is not invested has no return.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Missing, OldRates, Result,
    cash::Ledger,
    domain::{AccountId, Currency, TransactionKind},
    held_back::HeldBack,
    manual::ValuedItem,
    math::{add, mul, sub},
    performance::Holding,
    position::{Event, Position, timeline},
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
    /// What the exchange rate changed since the short sales to the money that brokers hold back for
    /// them, in the accounts with a known balance so far. The holdings count it with the rate of each
    /// sale, but it comes into the cash with the rate of its day. Zero in one currency.
    pub short_exchange: Decimal,
    /// Holdings + cash + manual assets + debts + short exchange.
    pub total: Decimal,
    pub old_rates: OldRates,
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
    let mut sold_short = BTreeMap::new();
    let mut holdings = holdings.iter();
    let holdings = holdings.try_for_each(|holding| sums.add_holding(holding, &mut sold_short));
    let mut beyond_holdings = false;
    for (account, ledger) in ledgers {
        ledger.follow(rates, ends, |index, balances| {
            if let Some(held) = sold_short.get(&(*account, index))
                && !balances.is_empty()
                && let Some(day) = sums.days.get_mut(index)
            {
                day.short_exchange = sub(day.short_exchange, held.sold)?;
                for (&currency, &amount) in &held.back {
                    let amount = sums.convert(index, amount, currency)?;
                    if let Some(day) = sums.days.get_mut(index) {
                        day.short_exchange = add(day.short_exchange, amount)?;
                    }
                }
            }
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
            short_exchange: day.short_exchange,
            total,
            old_rates: day.old_rates.clone(),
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
    short_exchange: Decimal,
    /// Whether data was missing: a placeholder stands in for it in the sums.
    incomplete: bool,
    old_rates: OldRates,
}

impl Day {
    fn total(&self) -> Result<Decimal> {
        let [holdings, cash, assets, debts] =
            [self.holdings, self.cash, self.manual_assets, self.debts];
        let total = add(add(add(holdings, cash)?, assets)?, debts)?;
        add(total, self.short_exchange)
    }
}

/// What the units that an account owes were sold for.
#[derive(Default)]
struct Held {
    /// In the reporting currency, with the rate of each sale.
    sold: Decimal,
    /// The same, as the broker holds it back.
    back: BTreeMap<Currency, Decimal>,
}

/// What the units owed were sold for, in the reporting currency, like
/// [`Short::sold`](crate::Short::sold).
#[derive(Default)]
struct SoldShort {
    amount: Decimal,
    /// Rates it lacks.
    missing: BTreeSet<Missing>,
    old_rates: OldRates,
}

impl SoldShort {
    /// Applies the event to the position.
    fn follow(
        &mut self,
        position: &mut Position,
        event: Event<'_>,
        rates: &Rates,
        currency: Currency,
    ) -> Result<()> {
        if position.is_empty() {
            *self = Self::default();
        }
        self.amount = sub(self.amount, position.apply(event, self.amount)?)?;
        if let Event::Trade(trade) = event
            && trade.kind == TransactionKind::ShortSell
        {
            let amount = mul(trade.quantity.get(), trade.unit_price.get())?;
            let (from, date) = (trade.price_currency, trade.date);
            let old = &mut self.old_rates;
            let converted = rates.convert_noting(amount, from, currency, date, old)?;
            if converted.is_none() {
                self.missing.insert(Missing::ExchangeRate { date });
            }
            self.amount = add(self.amount, converted.unwrap_or_default())?;
        }
        Ok(())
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
    /// Also adds what its units owed at each end were sold for.
    fn add_holding(
        &mut self,
        holding: &Holding<'_>,
        sold_short: &mut BTreeMap<(AccountId, usize), Held>,
    ) -> Result<()> {
        let data = holding.data;
        let events = timeline(holding.transactions.iter().copied(), &data.splits);
        let mut events = events.into_iter().peekable();
        let mut position = Position::EMPTY;
        let mut sold = SoldShort::default();
        let mut held_back = HeldBack::default();
        for (index, &date) in self.ends.iter().enumerate() {
            while let Some(event) = events.next_if(|event| event.date() <= date) {
                sold.follow(&mut position, event, self.rates, self.currency)?;
                held_back.follow(event);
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
            let mut value = self.convert(index, value, data.asset.currency)?;
            if position.is_short() {
                self.miss(index, sold.missing.iter().copied());
                value = sub(sold.amount, value)?;
                let account = holding.transactions.first().map(|t| t.account);
                if let Some(account) = account {
                    let held = sold_short.entry((account, index)).or_default();
                    held.sold = add(held.sold, sold.amount)?;
                    for (&currency, amount) in held_back.amounts() {
                        let sum = held.back.entry(currency).or_default();
                        *sum = add(*sum, amount.ok_or(Error::Overflow)?)?;
                    }
                }
            }
            if let Some(day) = self.days.get_mut(index) {
                if position.is_short() {
                    day.old_rates.extend(&sold.old_rates);
                }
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
        if let Some(day) = self.days.get_mut(index) {
            day.old_rates.append(&mut old);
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
