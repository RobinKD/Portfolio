//! Cash of the accounts: what the user knows of it, and what happened since.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Missing, Result,
    domain::{AccountId, CashEntry, CashKind, Currency, Income, Transaction, TransactionKind},
    math::{add, mul, sub},
    rates::Rates,
};

/// Cash of an account in one currency, at the close of a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashBalance {
    pub account: AccountId,
    pub currency: Currency,
    /// Day of the known balance it starts from.
    pub known: Date,
    /// Not rounded, or the exchange rates it lacks.
    pub amount: std::result::Result<Decimal, Vec<Missing>>,
    /// Whether amounts in the other currency were converted since the known balance. The bank or
    /// broker used its own rate, so the balance is an estimate.
    pub estimated: bool,
}

/// How far a known balance is from the one computed without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CashGap {
    pub computed: Decimal,
    /// Known balance - computed balance.
    pub difference: Decimal,
    /// Whether the computed balance is an estimate, like a [`CashBalance`].
    pub estimated: bool,
}

/// One currency of an account while its days are gone through.
#[derive(Debug)]
pub(crate) struct Balance {
    known: Date,
    pub(crate) amount: Decimal,
    pub(crate) estimated: bool,
    /// Rates it lacks since the known balance.
    pub(crate) missing: BTreeSet<Missing>,
}

/// Currencies whose balance is known at least once so far.
pub(crate) type Balances = BTreeMap<Currency, Balance>;

#[derive(Debug, Default)]
struct Day {
    known: BTreeMap<Currency, Decimal>,
    /// What came in, and what went out below zero.
    flows: Vec<(Currency, Decimal)>,
}

/// Everything that changes the cash of one account, by day.
#[derive(Debug, Default)]
pub(crate) struct Ledger(BTreeMap<Date, Day>);

impl Ledger {
    /// The ledgers of the accounts with a known balance. The others have no cash to follow.
    pub(crate) fn of_accounts<'a>(
        entries: impl Iterator<Item = &'a CashEntry> + Clone,
        transactions: &[Transaction],
        incomes: &[Income],
    ) -> Result<BTreeMap<AccountId, Self>> {
        let known = entries.clone().filter(|entry| entry.is_balance());
        let mut ledgers: BTreeMap<_, Self> = known
            .map(|entry| (entry.account, Self::default()))
            .collect();
        for transaction in transactions {
            if let Some(ledger) = ledgers.get_mut(&transaction.account) {
                ledger.add_transaction(transaction)?;
            }
        }
        for income in incomes {
            if let Some(ledger) = ledgers.get_mut(&income.account) {
                ledger.flow(income.date, income.currency, income.payment.net()?);
            }
        }
        for entry in entries {
            if let Some(ledger) = ledgers.get_mut(&entry.account) {
                ledger.add_entry(entry);
            }
        }
        Ok(ledgers)
    }

    fn add_transaction(&mut self, transaction: &Transaction) -> Result<()> {
        let amount = mul(transaction.quantity.get(), transaction.unit_price.get())?;
        let amount = match transaction.kind {
            TransactionKind::Buy => -amount,
            TransactionKind::Sell => amount,
        };
        self.flow(transaction.date, transaction.price_currency, amount);
        let fee = -transaction.fee.get();
        self.flow(transaction.date, transaction.fee_currency, fee);
        Ok(())
    }

    fn add_entry(&mut self, entry: &CashEntry) {
        let (date, currency) = (entry.date, entry.currency);
        match entry.kind {
            CashKind::Deposit(sum) => self.flow(date, currency, sum.get()),
            CashKind::Withdrawal(sum) => self.flow(date, currency, -sum.get()),
            // Two devices can each have recorded one for the same day: the entries come in the
            // same order everywhere, and the last one counts.
            CashKind::Balance(amount) => {
                self.0
                    .entry(date)
                    .or_default()
                    .known
                    .insert(currency, amount);
            }
        }
    }

    fn flow(&mut self, date: Date, currency: Currency, amount: Decimal) {
        if !amount.is_zero() {
            let day = self.0.entry(date).or_default();
            day.flows.push((currency, amount));
        }
    }

    /// Gives the balances at the close of each of the `ends`, which are sorted, with its index.
    pub(crate) fn follow(
        &self,
        rates: &Rates,
        ends: &[Date],
        mut at_end: impl FnMut(usize, &Balances) -> Result<()>,
    ) -> Result<()> {
        let mut days = self.0.iter().peekable();
        let mut balances = Balances::new();
        for (index, &end) in ends.iter().enumerate() {
            while let Some((&date, day)) = days.next_if(|(date, _)| **date <= end) {
                run_day(&mut balances, date, day, rates)?;
            }
            at_end(index, &balances)?;
        }
        Ok(())
    }

    /// The balances at the close of one day.
    pub(crate) fn balances(
        &self,
        account: AccountId,
        day: Date,
        rates: &Rates,
    ) -> Result<Vec<CashBalance>> {
        let mut result = Vec::new();
        self.follow(rates, &[day], |_, balances| {
            let balances = balances.iter().map(|(&currency, balance)| CashBalance {
                account,
                currency,
                known: balance.known,
                amount: if balance.missing.is_empty() {
                    Ok(balance.amount)
                } else {
                    Err(balance.missing.iter().copied().collect())
                },
                estimated: balance.estimated,
            });
            result.extend(balances);
            Ok(())
        })?;
        Ok(result)
    }
}

impl CashGap {
    pub(crate) fn new(known: Decimal, computed: Decimal, estimated: bool) -> Result<Self> {
        Ok(Self {
            computed,
            difference: sub(known, computed)?,
            estimated,
        })
    }
}

/// Moves the balances from the close of the day before to the close of this one.
fn run_day(balances: &mut Balances, date: Date, day: &Day, rates: &Rates) -> Result<()> {
    for &(currency, amount) in &day.flows {
        let is_followed = |c: &Currency| balances.contains_key(c) || day.known.contains_key(c);
        let mut followed = [currency, other(currency)].into_iter().filter(is_followed);
        let Some(target) = followed.next() else {
            continue;
        };
        // A balance known on this day already counts everything of the day.
        if day.known.contains_key(&target) {
            continue;
        }
        let Some(balance) = balances.get_mut(&target) else {
            continue;
        };
        balance.estimated |= target != currency;
        match rates.convert(amount, currency, target, date)? {
            Some(amount) => balance.amount = add(balance.amount, amount)?,
            None => {
                balance.missing.insert(Missing::ExchangeRate { date });
            }
        }
    }
    for (&currency, &amount) in &day.known {
        let balance = Balance {
            known: date,
            amount,
            estimated: false,
            missing: BTreeSet::new(),
        };
        balances.insert(currency, balance);
    }
    Ok(())
}

const fn other(currency: Currency) -> Currency {
    match currency {
        Currency::Eur => Currency::Usd,
        Currency::Usd => Currency::Eur,
    }
}

/// The first of the entries, sorted by date, that needs an exchange rate for results in the
/// displayed currency. What comes before the first known balance of its account counts nowhere.
pub(crate) fn first_foreign_cash(entries: &[CashEntry], displayed: Currency) -> Option<Date> {
    let mut followed = BTreeSet::new();
    for day in entries.chunk_by(|a, b| a.date == b.date) {
        let known = day.iter().filter(|entry| entry.is_balance());
        followed.extend(known.map(|entry| entry.account));
        let foreign =
            |entry: &CashEntry| entry.currency != displayed && followed.contains(&entry.account);
        if let Some(entry) = day.iter().find(|entry| foreign(entry)) {
            return Some(entry.date);
        }
    }
    None
}
