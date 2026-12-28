//! Cash of the accounts: what the user knows of it, and what happened since.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Missing, Result,
    domain::{
        AccountId, AssetId, CashEntry, CashKind, Currency, Income, Split, Transaction,
        TransactionKind,
    },
    held_back::HeldBack,
    math::{add, mul, sub},
    position::timeline,
    rates::Rates,
};

/// Cash of an account in one currency, at the close of a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashBalance {
    pub account: AccountId,
    pub currency: Currency,
    /// Day of the known balance it starts from.
    pub known: Date,
    /// Not rounded.
    pub amount: std::result::Result<Decimal, NoBalance>,
    /// Whether amounts in the other currency were converted since the known balance. The bank or
    /// broker used its own rate, so the balance is an estimate.
    pub estimated: bool,
}

/// Why a balance cannot be computed. It concerns this balance alone, and a new known one ends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoBalance {
    /// Exchange rates it lacks.
    Missing(Vec<Missing>),
    /// An amount is too large.
    Overflow,
    /// Two different balances are known for this day, one from each side of a
    /// [merge](crate::Store::merge).
    Two(Date),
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
    /// `None` if it is too large.
    amount: Option<Decimal>,
    /// Whether another balance is known for the same day.
    disputed: bool,
    pub(crate) estimated: bool,
    /// Rates it lacks since the known balance.
    pub(crate) missing: BTreeSet<Missing>,
}

impl Balance {
    /// Without what the rates it lacks would change.
    pub(crate) fn amount(&self) -> Result<Decimal> {
        if self.disputed {
            return Err(Error::TwoBalances(self.known));
        }
        self.amount.ok_or(Error::Overflow)
    }
}

/// Currencies whose balance is known at least once so far.
pub(crate) type Balances = BTreeMap<Currency, Balance>;

#[derive(Debug, Default)]
struct Day {
    known: BTreeMap<Currency, Decimal>,
    disputed: BTreeSet<Currency>,
    /// What came in, and what went out below zero. `None` if it is too large.
    flows: Vec<(Currency, Option<Decimal>)>,
}

/// Everything that changes the cash of one account, by day.
#[derive(Debug, Default)]
pub(crate) struct Ledger(BTreeMap<Date, Day>);

impl Ledger {
    /// The ledgers of the accounts with a known balance. The others have no cash to follow.
    /// `splits_of` gives the splits of an asset sold short.
    pub(crate) fn of_accounts<'a>(
        entries: impl Iterator<Item = &'a CashEntry> + Clone,
        transactions: &[Transaction],
        incomes: &[Income],
        mut splits_of: impl FnMut(AssetId) -> Result<Vec<Split>>,
    ) -> Result<BTreeMap<AccountId, Self>> {
        let known = entries.clone().filter(|entry| entry.is_balance());
        let mut ledgers: BTreeMap<_, Self> = known
            .map(|entry| (entry.account, Self::default()))
            .collect();
        for transaction in transactions {
            if let Some(ledger) = ledgers.get_mut(&transaction.account) {
                ledger.add_transaction(transaction);
            }
        }
        let short = transactions
            .iter()
            .filter(|trade| trade.kind == TransactionKind::ShortSell);
        let short: BTreeSet<_> = short.map(|trade| (trade.account, trade.asset)).collect();
        for holding in short {
            let Some(ledger) = ledgers.get_mut(&holding.0) else {
                continue;
            };
            let splits = splits_of(holding.1)?;
            let trades = transactions.iter();
            let trades = trades.filter(|trade| (trade.account, trade.asset) == holding);
            let mut held_back = HeldBack::default();
            for event in timeline(trades, &splits) {
                for (currency, released) in held_back.follow(event) {
                    ledger.flow(event.date(), currency, released);
                }
            }
        }
        for income in incomes {
            if let Some(ledger) = ledgers.get_mut(&income.account) {
                let net = income.payment.net()?;
                let net = if income.kind.is_cost() { -net } else { net };
                ledger.flow(income.date, income.currency, Some(net));
            }
        }
        for entry in entries {
            if let Some(ledger) = ledgers.get_mut(&entry.account) {
                ledger.add_entry(entry);
            }
        }
        Ok(ledgers)
    }

    fn add_transaction(&mut self, transaction: &Transaction) {
        let amount = mul(transaction.quantity.get(), transaction.unit_price.get()).ok();
        let amount = match transaction.kind {
            TransactionKind::Sell => amount,
            // Held back until the units are bought back.
            TransactionKind::ShortSell => Some(Decimal::ZERO),
            TransactionKind::Buy | TransactionKind::BuyBack => amount.map(|amount| -amount),
        };
        self.flow(transaction.date, transaction.price_currency, amount);
        let fee = -transaction.fee.get();
        self.flow(transaction.date, transaction.fee_currency, Some(fee));
    }

    fn add_entry(&mut self, entry: &CashEntry) {
        let (date, currency) = (entry.date, entry.currency);
        match entry.kind {
            CashKind::Deposit(sum) => self.flow(date, currency, Some(sum.get())),
            CashKind::Withdrawal(sum) => self.flow(date, currency, Some(-sum.get())),
            CashKind::Balance(amount) => {
                let day = self.0.entry(date).or_default();
                if day
                    .known
                    .insert(currency, amount)
                    .is_some_and(|other| other != amount)
                {
                    day.disputed.insert(currency);
                }
            }
        }
    }

    fn flow(&mut self, date: Date, currency: Currency, amount: Option<Decimal>) {
        if amount != Some(Decimal::ZERO) {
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
                run_day(&mut balances, date, day, rates);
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
                amount: match balance.amount {
                    _ if balance.disputed => Err(NoBalance::Two(balance.known)),
                    None => Err(NoBalance::Overflow),
                    Some(amount) if balance.missing.is_empty() => Ok(amount),
                    Some(_) => Err(NoBalance::Missing(
                        balance.missing.iter().copied().collect(),
                    )),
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
fn run_day(balances: &mut Balances, date: Date, day: &Day, rates: &Rates) {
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
        let converted = amount.map(|amount| rates.convert(amount, currency, target, date));
        match converted {
            Some(Ok(None)) => {
                balance.missing.insert(Missing::ExchangeRate { date });
            }
            Some(Ok(Some(amount))) => {
                balance.amount = balance.amount.and_then(|sum| add(sum, amount).ok());
            }
            // The only error of a conversion is an amount that is too large.
            Some(Err(_)) | None => balance.amount = None,
        }
    }
    for (&currency, &amount) in &day.known {
        let balance = Balance {
            known: date,
            amount: Some(amount),
            disputed: day.disputed.contains(&currency),
            estimated: false,
            missing: BTreeSet::new(),
        };
        balances.insert(currency, balance);
    }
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
