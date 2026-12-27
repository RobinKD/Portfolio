//! Series of a period against the performance of every period they stand for.

#[cfg(test)]
mod common;

use std::ops::Range;

use common::{account, asset, buy, clock, price, rate, sell, split};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Error, Period, Scope, Store,
    domain::{Account, Amount, Asset, Currency, Transaction},
};
use rust_decimal::Decimal;

const FIRST_DAY: Date = Date::constant(2023, 1, 1);

/// Numbers that look random and are the same in every run (xorshift).
struct Numbers(u64);

#[cfg(test)]
impl Numbers {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.below(count) == 0
    }

    fn day(&mut self, days: u64) -> Date {
        FIRST_DAY + i64::try_from(self.below(days)).unwrap().days()
    }

    fn amount(&mut self, digits: Range<u64>) -> Decimal {
        let digits = digits.start + self.below(digits.end - digits.start);
        Decimal::new(digits.try_into().unwrap(), 3)
    }
}

/// A fictitious portfolio of two accounts and three assets over this many days. Some prices and
/// rates are missing, and rows are added in the order of their identifiers.
struct Sample {
    store: Store,
    scopes: Vec<Scope>,
    numbers: Numbers,
}

#[cfg(test)]
impl Sample {
    fn new(seed: u64, days: u64) -> Self {
        let mut numbers = Numbers((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut store = Store::open_in_memory(clock()).unwrap();
        let id = |kind: u32, number: usize| format!("00000000-0000-400{kind}-8000-{number:012}");
        let accounts: Vec<_> = (0..2)
            .map(|number| Account {
                id: id(0, number).parse().unwrap(),
                ..account("Account")
            })
            .collect();
        for account in &accounts {
            store.add_account(account).unwrap();
        }
        let assets = [Currency::Eur, Currency::Usd, Currency::Usd].into_iter();
        let assets: Vec<_> = assets
            .enumerate()
            .map(|(number, currency)| Asset {
                id: id(1, number).parse().unwrap(),
                ..asset("Asset", currency)
            })
            .collect();
        for asset in &assets {
            store.add_asset(asset).unwrap();
            for _ in 0..numbers.below(20) {
                let price_of_day = numbers.amount(1..90_000).to_string();
                let day = numbers.day(days).to_string();
                store.set_price(&price(asset, &day, &price_of_day)).unwrap();
            }
            for _ in 0..numbers.below(4) {
                let (after, before) = (1 + numbers.below(5), 1 + numbers.below(3));
                let day = numbers.day(days).to_string();
                let (after, before) = (after.try_into().unwrap(), before.try_into().unwrap());
                store.set_split(&split(asset, &day, after, before)).unwrap();
            }
        }
        for _ in 0..numbers.below(15) {
            let value = numbers.amount(900..1300).to_string();
            let day = numbers.day(days).to_string();
            store.set_exchange_rate(&rate(&day, &value)).unwrap();
        }
        let mut sample = Self {
            store,
            scopes: vec![Scope::Portfolio],
            numbers,
        };
        for number in 0..40 {
            sample.trade(&accounts, &assets, days, &id(2, number));
        }
        for account in &accounts {
            sample.scopes.push(Scope::Account(account.id));
            let holdings = assets.iter().map(|a| Scope::Holding(account.id, a.id));
            sample.scopes.extend(holdings);
        }
        sample
            .scopes
            .extend(assets.iter().map(|a| Scope::Asset(a.id)));
        sample
    }

    fn trade(&mut self, accounts: &[Account], assets: &[Asset], days: u64, id: &str) {
        let numbers = &mut self.numbers;
        let account = &accounts[usize::from(numbers.one_in(3))];
        let asset = &assets[usize::try_from(numbers.below(3)).unwrap()];
        let day = numbers.day(days);
        let quantity = numbers.amount(1..40_000).to_string();
        let unit_price = numbers.amount(1..90_000).to_string();
        let fee = numbers.amount(0..5_000);
        let new = match numbers.below(5) {
            0..3 => buy(account, asset, &day.to_string(), &quantity, &unit_price),
            kind => {
                let held = self.store.held_quantity(account.id, asset.id, day);
                let held = held.unwrap().normalize();
                let sold = if kind == 3 && !held.is_zero() {
                    held.to_string()
                } else {
                    quantity
                };
                sell(account, asset, &day.to_string(), &sold, &unit_price)
            }
        };
        let new = Transaction {
            id: id.parse().unwrap(),
            fee: Amount::new(fee).unwrap(),
            ..new
        };
        match self.store.add_transaction(&new) {
            Ok(()) | Err(Error::Oversell { .. }) => {}
            Err(error) => panic!("{error}"),
        }
    }

    fn period(&mut self, days: u64) -> Period {
        let (a, b) = (self.numbers.day(days), self.numbers.day(days));
        Period::new(a.min(b), a.max(b)).unwrap()
    }
}

/// The digits of the results from before the calculation was shared with the series.
#[test]
fn results_keep_every_digit() {
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    let mut computed = 0;
    for seed in 0..60 {
        let mut sample = Sample::new(seed, 60);
        for _ in 0..4 {
            let period = sample.period(60);
            for currency in [Currency::Eur, Currency::Usd] {
                for &scope in &sample.scopes {
                    let result = sample.store.performance(scope, period, currency);
                    computed += usize::from(result.is_ok());
                    for byte in format!("{result:?}").bytes() {
                        digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
    }
    assert_eq!((computed, digest), (3618, 18_274_462_211_759_873_300));
}
