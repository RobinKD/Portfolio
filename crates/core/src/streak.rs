//! How regularly the user invests: months in a row with a purchase.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{ToSpan, civil::Date};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::{
    Missing, OldRates, Result, Scope, Store,
    domain::{Currency, Sum, Transaction, TransactionKind},
    math::{add, mul},
    rates::Rates,
    store::{read_transactions, require_scope},
};

/// The last months, the current one included.
const LAST_MONTHS: i32 = 12;
const CENTS: u32 = 2;

/// Calendar months in a row that count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streak {
    /// First day of its first month, and of its last one.
    pub first: Date,
    pub last: Date,
    pub months: u32,
}

/// The purchases of a calendar month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvestedMonth {
    /// Its first day.
    pub month: Date,
    pub purchases: usize,
    /// What they cost without fees, each at the exchange rate of its day. `None` if one of these rates
    /// is missing, or if it is too large.
    pub amount: Option<Decimal>,
    /// Whether the month counts. The current one can still do so later.
    pub counts: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Streaks {
    /// The one that goes on: it ends with the current month, or with the one before as long as the
    /// current one does not count.
    pub current: Option<Streak>,
    /// The latest one, if several are as long.
    pub longest: Option<Streak>,
    /// From the oldest to the current one.
    pub last_months: Vec<InvestedMonth>,
    /// Exchange rates that an amount of these months needs, or that could make another month count.
    pub missing: BTreeSet<Missing>,
    /// Old exchange rates the amounts of these months use, or what decides whether a month counts.
    pub old_rates: OldRates,
}

/// Sums over the purchases of a month.
#[derive(Default)]
struct Month {
    purchases: usize,
    /// Of those whose amount is known, or the largest one if it is too large.
    amount: Decimal,
    is_partial: bool,
    missing: BTreeSet<Missing>,
    old_rates: OldRates,
}

impl Month {
    fn add(&mut self, purchase: &Transaction, rates: &Rates, currency: Currency) {
        self.purchases += 1;
        let (quantity, price) = (purchase.quantity.get(), purchase.unit_price.get());
        let (from, date) = (purchase.price_currency, purchase.date);
        let converted = mul(quantity, price).and_then(|amount| {
            rates.convert_noting(amount, from, currency, date, &mut self.old_rates)
        });
        match converted.map(|amount| amount.map(|amount| add(self.amount, amount))) {
            Ok(Some(Ok(amount))) => self.amount = amount,
            Ok(None) => {
                self.missing.insert(Missing::ExchangeRate { date });
                self.is_partial = true;
            }
            // Too large: only this month is concerned, and it reaches any goal.
            Err(_) | Ok(Some(Err(_))) => {
                self.amount = Decimal::MAX;
                self.is_partial = true;
            }
        }
    }

    /// Compares the amount in cents, which is what the user reads. What is known can be enough.
    fn counts(&self, goal: Option<Sum>) -> bool {
        let Some(goal) = goal else {
            return self.purchases > 0;
        };
        let strategy = RoundingStrategy::MidpointAwayFromZero;
        self.amount.round_dp_with_strategy(CENTS, strategy) >= goal.get()
    }
}

impl Store {
    /// The months in which the purchases of the portfolio or of an account reach a goal, up to today.
    /// Without a goal, any purchase is enough. Neither short sales nor what buys them back count.
    pub fn streaks(
        &self,
        scope: Scope,
        goal: Option<Sum>,
        currency: Currency,
        today: Date,
    ) -> Result<Streaks> {
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, scope)?;
        let rates = Rates::read(&db)?;
        let mut months = BTreeMap::<Date, Month>::new();
        for transaction in read_transactions(&db, scope)? {
            if transaction.kind == TransactionKind::Buy && transaction.date <= today {
                let month = months.entry(transaction.date.first_of_month());
                month.or_default().add(&transaction, &rates, currency);
            }
        }
        Ok(streaks(months, goal, today.first_of_month()))
    }
}

fn streaks(mut months: BTreeMap<Date, Month>, goal: Option<Sum>, this_month: Date) -> Streaks {
    // Without a purchase, a month still has its place among the last ones.
    let last = (0..LAST_MONTHS).rev();
    let last: Vec<_> = last
        .filter_map(|ago| this_month.checked_sub(ago.months()).ok())
        .collect();
    for &month in &last {
        months.entry(month).or_default();
    }
    let mut found = Streaks {
        current: None,
        longest: None,
        last_months: Vec::new(),
        missing: BTreeSet::new(),
        old_rates: OldRates::new(),
    };
    for (first_day, mut month) in months {
        let counts = month.counts(goal);
        let before = found.current.take();
        // A month without any purchase is not in the map.
        let before = before.filter(|streak| is_next(streak.last, first_day));
        found.current = if counts {
            let (first, months) = before.map_or((first_day, 0), |s| (s.first, s.months));
            Some(Streak {
                first,
                last: first_day,
                months: months + 1,
            })
        } else {
            // The current month is not over.
            before.filter(|_| first_day == this_month)
        };
        let longest = found.longest.map_or(0, |streak| streak.months);
        if let Some(streak) = found.current.filter(|streak| streak.months >= longest) {
            found.longest = Some(streak);
        }
        let is_shown = last.contains(&first_day);
        if is_shown || (goal.is_some() && !counts) {
            found.missing.append(&mut month.missing);
        }
        if is_shown || goal.is_some() {
            found.old_rates.append(&mut month.old_rates);
        }
        if is_shown {
            found.last_months.push(InvestedMonth {
                month: first_day,
                purchases: month.purchases,
                amount: (!month.is_partial).then_some(month.amount),
                counts,
            });
        }
    }
    found
}

fn is_next(month: Date, next: Date) -> bool {
    month.checked_add(1.month()).is_ok_and(|day| day == next)
}
