//! Series of a period against the performance of every period they stand for.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/cash.rs"]
mod entries;
#[cfg(test)]
#[path = "common/received.rs"]
mod received;

use std::{collections::BTreeMap, ops::Range};

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Error, LateHistory, Performance, Period, PriceHistory, Recorded, Scope, Series, Store, Trade,
    domain::{
        Account, AccountId, Amount, Asset, AssetId, CashEntry, CashKind, Currency, ExchangeRate,
        Income, IncomeKind, Listing, Name, Source, Transaction, TransactionKind,
    },
};
use received::{dividend, interest};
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
    /// Chooses the currencies of the transactions; without, they have the one of their asset.
    currencies: Option<Numbers>,
}

#[cfg(test)]
impl Sample {
    fn new(seed: u64, days: u64) -> Self {
        Self::with_currencies(seed, days, None)
    }

    /// The same portfolio, with prices and fees in any currency.
    fn mixed(seed: u64, days: u64) -> Self {
        Self::with_currencies(seed, days, Some(Numbers(seed + 1)))
    }

    fn with_currencies(seed: u64, days: u64, currencies: Option<Numbers>) -> Self {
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
            currencies,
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
        let mut any = |of_asset| match &mut self.currencies {
            Some(numbers) => [Currency::Eur, Currency::Usd][usize::from(numbers.one_in(2))],
            None => of_asset,
        };
        let new = Transaction {
            id: id.parse().unwrap(),
            price_currency: any(new.price_currency),
            fee_currency: any(new.fee_currency),
            fee: Amount::new(fee).unwrap(),
            ..new
        };
        match self.store.add_transaction(&new) {
            Ok(()) | Err(Error::Oversell { .. }) => {}
            Err(error) => panic!("{error}"),
        }
    }

    /// Adds dividends and interest in any currency, some of them of assets that are not held.
    fn receive(&mut self, days: u64) {
        let mut numbers = Numbers(self.numbers.0 ^ 0x5555);
        let accounts = self.store.accounts().unwrap();
        let assets = self.store.assets().unwrap();
        for number in 0..10 + numbers.below(20) {
            let account = &accounts[usize::from(numbers.one_in(3))];
            let asset = &assets[usize::try_from(numbers.below(3)).unwrap()];
            let gross = numbers.amount(1..90_000);
            let tax = match numbers.below(4) {
                0 => gross,
                1 => gross * dec("0.128"),
                _ => Decimal::ZERO,
            };
            let day = numbers.day(days).to_string();
            let (gross, tax) = (gross.to_string(), tax.to_string());
            let mut new = match numbers.below(3) {
                0 => dividend(account, asset, &day, &gross, &tax),
                _ => interest(account, &day, &gross, &tax),
            };
            if numbers.one_in(2) && new.kind.asset().is_none() {
                new.kind = IncomeKind::Interest(Some(asset.id));
            }
            new.id = format!("00000000-0000-4003-8000-{number:012}")
                .parse()
                .unwrap();
            new.currency = [Currency::Eur, Currency::Usd][usize::from(numbers.one_in(2))];
            self.store.add_income(&new).unwrap();
        }
    }

    /// Adds known balances, deposits and withdrawals in any currency.
    fn hold_cash(&mut self, days: u64) {
        let mut numbers = Numbers(self.numbers.0 ^ 0x7777);
        let accounts = self.store.accounts().unwrap();
        for number in 0..5 + numbers.below(20) {
            let account = &accounts[usize::from(numbers.one_in(3))];
            let kind = ["balance", "deposit", "withdrawal"]
                [usize::from(numbers.one_in(2)) + usize::from(numbers.one_in(3))];
            let sign = if kind == "balance" && numbers.one_in(3) {
                "-"
            } else {
                ""
            };
            let currency = ["EUR", "USD"][usize::from(numbers.one_in(2))];
            let amount = format!("{sign}{} {currency}", numbers.amount(1..900_000));
            let mut new = cash(account, kind, &numbers.day(days).to_string(), &amount);
            new.id = format!("00000000-0000-4004-8000-{number:012}")
                .parse()
                .unwrap();
            match self.store.add_cash(&[new]) {
                Ok(()) | Err(Error::BalanceTaken(_)) => {}
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn period(&mut self, days: u64) -> Period {
        let (a, b) = (self.numbers.day(days), self.numbers.day(days));
        Period::new(a.min(b), a.max(b)).unwrap()
    }

    /// A part of the period.
    fn window(&mut self, period: Period, days: u64) -> Period {
        let mut day = || self.numbers.day(days).clamp(period.start(), period.end());
        let (a, b) = (day(), day());
        Period::new(a.min(b), a.max(b)).unwrap()
    }
}

/// The text of a performance from before units could be sold short.
#[cfg(test)]
fn without_short(result: &str) -> String {
    let none = "realised_gain: 0, costs: 0 }";
    let all = ["Some(0)", "None"].map(|quantity| {
        format!(", short: Short {{ quantity: {quantity}, average_price: None, sold: 0, buy_back_cost: 0, {none}")
    });
    all.iter()
        .fold(result.to_owned(), |text, short| text.replace(short, ""))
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
                    // Without income, the results from before it was counted.
                    let result = format!("{result:?}").replace("income: 0, income_tax: 0, ", "");
                    let result = without_short(&result);
                    for byte in result.bytes() {
                        digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
    }
    assert_eq!((computed, digest), (3618, 18_274_462_211_759_873_300));
}

/// The digits of the net worth from before old prices and rates were told apart.
#[test]
fn net_worths_keep_every_digit() {
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    let mut computed = 0;
    for seed in 300..330 {
        let mut sample = Sample::mixed(seed, 60);
        sample.receive(60);
        sample.hold_cash(60);
        let period = sample.period(60);
        for currency in [Currency::Eur, Currency::Usd] {
            for &scope in &sample.scopes[..3] {
                let input = sample.store.series_input(scope, period, period, currency);
                let Ok(series) = input.unwrap().compute_net_worth() else {
                    continue;
                };
                for (day, worth) in series.points {
                    computed += usize::from(worth.is_some());
                    let figures = worth.map(|w| (w.total, w.holdings, w.cash, w.estimated));
                    for byte in format!("{day} {figures:?}").bytes() {
                        digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
    }
    assert_eq!((computed, digest), (2288, 4_093_951_137_909_207_529));
}

/// What a holding gained in the currency of its asset, converted with the rate of the day, counted
/// transaction by transaction. `None` if nothing is held or without a rate it needs.
#[cfg(test)]
fn change_of(store: &Store, scope: Scope, day: Date, currency: Currency) -> Option<Decimal> {
    let (Scope::Holding(_, id) | Scope::Asset(id)) = scope else {
        return None;
    };
    let asset = store.asset(id).unwrap().currency;
    let rates = store.exchange_rates().unwrap();
    let splits = store.splits(id).unwrap();
    let price = store.price_on(id, day).unwrap()?.price.get();
    let mut accounts: Vec<_> = store.transactions(scope).unwrap();
    accounts.sort_by_key(|t| t.account);
    let mut change = None;
    for transactions in accounts.chunk_by(|a, b| a.account == b.account) {
        let mut transactions = transactions.to_vec();
        transactions.sort_by_key(|t| (t.date, t.kind == TransactionKind::Sell));
        // In the units of today, like the prices. `None` is a cost whose rate is missing.
        let (mut units, mut cost) = (Decimal::ZERO, Some(Decimal::ZERO));
        for t in transactions.iter().filter(|t| t.date <= day) {
            let later = splits.iter().filter(|split| split.date > t.date);
            let quantity = later.fold(t.quantity.get(), |quantity, split| {
                quantity * Decimal::from(split.numerator.get())
                    / Decimal::from(split.denominator.get())
            });
            if t.kind == TransactionKind::Buy {
                let amount = t.quantity.get() * t.unit_price.get();
                let amount = exchange(&rates, amount, t.price_currency, asset, t.date);
                (units, cost) = (units + quantity, cost.zip(amount).map(|(a, b)| a + b));
            } else {
                let left = units - quantity;
                cost = cost.map(|cost| cost * left / units);
                units = left.round_dp(12);
                if units.is_zero() {
                    cost = Some(Decimal::ZERO);
                }
            }
        }
        if !units.is_zero() {
            change = Some(change.unwrap_or_default() + units * price - cost?);
        }
    }
    exchange(&rates, change?, asset, currency, day)
}

/// Splits an unrealised gain in the two parts it has, whatever happened before.
#[test]
fn the_two_parts_of_a_gain_add_up_to_it() {
    let (mut computed, mut unknown, mut constant) = (0, 0, 0);
    for seed in 400..520 {
        let mut sample = Sample::mixed(seed, 60);
        // The rate never changes in some of them.
        let is_constant = seed % 4 == 0;
        if is_constant {
            for known in sample.store.exchange_rates().unwrap() {
                let known = rate(&known.date.to_string(), "1.173");
                sample.store.set_exchange_rate(&known).unwrap();
            }
        }
        let period = sample.period(60);
        for currency in [Currency::Eur, Currency::Usd] {
            let report = sample.store.report(period, currency).unwrap();
            for &scope in &sample.scopes {
                let Ok(result) = report.performance(scope) else {
                    continue;
                };
                let parts = report.gain_parts(scope, &result);
                let change = change_of(&sample.store, scope, period.end(), currency);
                let of_other = match scope {
                    Scope::Holding(_, id) | Scope::Asset(id) => {
                        sample.store.asset(id).unwrap().currency != currency
                    }
                    _ => false,
                };
                if !of_other {
                    assert_eq!(parts.unwrap(), None);
                    continue;
                }
                let parts = match parts {
                    Ok(parts) => parts,
                    Err(Error::MissingData(_)) => {
                        assert_eq!(change, None, "{seed} {scope:?}");
                        unknown += 1;
                        continue;
                    }
                    Err(error) => panic!("{error}"),
                };
                let Some(parts) = parts else {
                    assert_eq!(result.quantity, Some(Decimal::ZERO));
                    continue;
                };
                let gain = result.unrealised_gain;
                let sum = parts.asset + parts.exchange_rate;
                assert!((sum - gain).abs() <= dec("0.005"), "{seed} {sum} {gain}");
                assert_eq!(sum, sum.round_dp(2));
                let away = (parts.asset - change.unwrap()).abs();
                assert!(away <= dec("0.0100001"), "{seed} {scope:?} {away}");
                if is_constant {
                    assert_eq!(parts.exchange_rate, Decimal::ZERO, "{seed} {scope:?}");
                    constant += 1;
                }
                computed += 1;
            }
        }
    }
    assert!(
        computed > 300 && unknown > 20 && constant > 50,
        "{computed} {unknown} {constant}"
    );
}

/// Purchases, sales and fees added up one by one.
#[test]
fn amounts_in_any_currency_add_up() {
    let mut computed = 0;
    for seed in 0..80 {
        let mut sample = Sample::mixed(seed, 60);
        let rates = sample.store.exchange_rates().unwrap();
        let transactions = sample.store.transactions(Scope::Portfolio).unwrap();
        for currency in [Currency::Eur, Currency::Usd] {
            let period = sample.period(60);
            let result = sample.store.performance(Scope::Portfolio, period, currency);
            let Ok(result) = result else { continue };
            computed += 1;
            let (mut buys, mut sells, mut fees) = Default::default();
            for t in &transactions {
                if t.date < period.start() || t.date > period.end() {
                    continue;
                }
                let convert = |amount: Decimal, from| {
                    if from == currency {
                        return amount;
                    }
                    let rate = rates.iter().rfind(|rate| rate.date <= t.date).unwrap();
                    match currency {
                        Currency::Eur => amount / rate.usd_per_eur.get(),
                        Currency::Usd => amount * rate.usd_per_eur.get(),
                    }
                };
                let amount = t.quantity.get() * t.unit_price.get();
                *match t.kind {
                    TransactionKind::Buy | TransactionKind::BuyBack => &mut buys,
                    TransactionKind::Sell | TransactionKind::ShortSell => &mut sells,
                } += convert(amount, t.price_currency);
                fees += convert(t.fee.get(), t.fee_currency);
            }
            let expected: [Decimal; 3] = [buys, sells, fees];
            let found = [result.buys, result.sells, result.fees];
            assert_eq!(
                found.map(|a| a.round_dp(12)),
                expected.map(|a| a.round_dp(12))
            );
        }
    }
    assert!(computed > 30, "{computed}");
}

/// The net amount and the tax of the scope, added up one by one. `None` without a rate it needs.
#[cfg(test)]
fn sums_of(
    incomes: &[Income],
    rates: &[ExchangeRate],
    scope: Scope,
    period: Period,
    currency: Currency,
) -> Option<[Decimal; 2]> {
    let mut sums = [Decimal::ZERO; 2];
    for income in incomes {
        let asset = income.kind.asset();
        let counts = match scope {
            Scope::Portfolio => true,
            Scope::Account(id) => income.account == id,
            Scope::Asset(id) => asset == Some(id),
            Scope::Holding(account, id) => income.account == account && asset == Some(id),
        };
        if !counts || income.date < period.start() || income.date > period.end() {
            continue;
        }
        let (gross, tax) = (income.payment.gross().get(), income.payment.tax().get());
        let rate = rates.iter().rfind(|rate| rate.date <= income.date);
        for (sum, amount) in sums.iter_mut().zip([gross - tax, tax]) {
            *sum += match (income.currency, currency) {
                _ if amount.is_zero() => amount,
                (Currency::Usd, Currency::Eur) => amount / rate?.usd_per_eur.get(),
                (Currency::Eur, Currency::Usd) => amount * rate?.usd_per_eur.get(),
                _ => amount,
            };
        }
    }
    Some(sums)
}

/// Income adds its net amount to the gain, and changes nothing else but the return.
#[test]
fn income_only_adds_to_the_gain() {
    let (mut computed, mut missing) = (0, 0);
    for seed in 200..260 {
        let mut sample = Sample::mixed(seed, 60);
        let rates = sample.store.exchange_rates().unwrap();
        let periods = [sample.period(60), sample.period(60)];
        let cases: Vec<_> = periods
            .into_iter()
            .flat_map(|period| [Currency::Eur, Currency::Usd].map(|currency| (period, currency)))
            .flat_map(|(period, currency)| {
                sample
                    .scopes
                    .clone()
                    .into_iter()
                    .map(move |scope| (scope, period, currency))
            })
            .collect();
        let results = |store: &Store| -> Vec<Option<Performance>> {
            let results = cases.iter().map(|&(scope, period, currency)| {
                match store.performance(scope, period, currency) {
                    Ok(result) => Some(result),
                    Err(Error::MissingData(_)) => None,
                    Err(error) => panic!("{error}"),
                }
            });
            results.collect()
        };
        let before = results(&sample.store);
        sample.receive(60);
        let incomes = sample.store.incomes(Scope::Portfolio).unwrap();
        for ((case, before), after) in cases.iter().zip(before).zip(results(&sample.store)) {
            let &(scope, period, currency) = case;
            let sums = sums_of(&incomes, &rates, scope, period, currency);
            let (Some(before), Some([income, tax])) = (before, sums) else {
                assert_eq!(after, None, "{seed} {case:?}");
                missing += 1;
                continue;
            };
            let after = after.unwrap();
            let round = |amount: Decimal| amount.round_dp(12);
            assert_eq!(round(after.income), round(income), "{seed} {case:?}");
            assert_eq!(round(after.income_tax), round(tax), "{seed} {case:?}");
            assert_eq!(round(after.net_gain), round(before.net_gain + income));
            let capital = before.average_invested_capital.filter(|c| !c.is_zero());
            let percent = capital.map(|capital| after.net_gain * dec("100") / capital);
            assert_eq!(
                after.return_percent.map(|p| p.round_dp(9)),
                percent.map(|p| p.round_dp(9))
            );
            let expected = Performance {
                income: after.income,
                income_tax: after.income_tax,
                net_gain: after.net_gain,
                return_percent: after.return_percent,
                ..before
            };
            assert_eq!(after, expected, "{seed} {case:?}");
            computed += 1;
        }
    }
    assert!(computed > 1000 && missing > 500, "{computed} {missing}");
}

#[test]
fn every_point_is_the_performance_of_the_period_until_then() {
    let (mut computed, mut gaps) = (0, 0);
    // Long samples have more than one day between two points.
    for (seed, days) in (100..140)
        .map(|seed| (seed, 60))
        .chain([(1, 900), (2, 1500)])
    {
        let mut sample = if seed % 2 == 0 {
            Sample::new(seed, days)
        } else {
            Sample::mixed(seed, days)
        };
        if seed % 4 > 1 {
            sample.receive(days);
        }
        for currency in [Currency::Eur, Currency::Usd] {
            let period = sample.period(days);
            // A chart can show a part of the period: its figures still start with the period.
            let window = sample.window(period, days);
            for (scope, window) in sample
                .scopes
                .iter()
                .flat_map(|&s| [(s, period), (s, window)])
            {
                let input = sample.store.series_input(scope, period, window, currency);
                for (day, point) in input.unwrap().compute().unwrap().points {
                    assert!((window.start()..=window.end()).contains(&day));
                    let until = Period::new(period.start(), day).unwrap();
                    match sample.store.performance(scope, until, currency) {
                        Ok(expected) => assert_eq!(point, Some(expected), "{seed} {scope:?} {day}"),
                        Err(Error::MissingData(_)) => {
                            assert_eq!(point, None, "{seed} {scope:?} {day}");
                            gaps += 1;
                        }
                        Err(error) => panic!("{error}"),
                    }
                    computed += 1;
                }
            }
        }
    }
    assert!(
        gaps > 1000 && computed - gaps > 5000,
        "{gaps} of {computed}"
    );
}

/// Converts one amount. `None` without a rate it needs.
#[cfg(test)]
fn exchange(
    rates: &[ExchangeRate],
    amount: Decimal,
    from: Currency,
    to: Currency,
    day: Date,
) -> Option<Decimal> {
    if from == to || amount.is_zero() {
        return Some(amount);
    }
    let rate = rates.iter().rfind(|rate| rate.date <= day)?;
    Some(match to {
        Currency::Eur => amount / rate.usd_per_eur.get(),
        Currency::Usd => amount * rate.usd_per_eur.get(),
    })
}

/// Every amount that enters (above zero) or leaves the cash of an account.
#[cfg(test)]
fn flows_of(store: &Store, account: AccountId) -> Vec<(Date, Currency, Decimal)> {
    let scope = Scope::Account(account);
    let mut flows = Vec::new();
    for t in store.transactions(scope).unwrap() {
        let amount = t.quantity.get() * t.unit_price.get();
        let sign = match t.kind {
            TransactionKind::Buy | TransactionKind::BuyBack => Decimal::NEGATIVE_ONE,
            TransactionKind::Sell | TransactionKind::ShortSell => Decimal::ONE,
        };
        flows.push((t.date, t.price_currency, sign * amount));
        flows.push((t.date, t.fee_currency, -t.fee.get()));
    }
    for income in store.incomes(scope).unwrap() {
        let net = income.payment.gross().get() - income.payment.tax().get();
        flows.push((income.date, income.currency, net));
    }
    for entry in store.cash_entries(scope).unwrap() {
        match entry.kind {
            CashKind::Balance(_) => {}
            CashKind::Deposit(sum) => flows.push((entry.date, entry.currency, sum.get())),
            CashKind::Withdrawal(sum) => flows.push((entry.date, entry.currency, -sum.get())),
        }
    }
    flows
}

/// The balance of a day, looking at each amount alone: `None` if it is not followed, and
/// `Some(None)` without a rate it needs.
#[cfg(test)]
fn balance_of(
    known: &[CashEntry],
    flows: &[(Date, Currency, Decimal)],
    rates: &[ExchangeRate],
    currency: Currency,
    day: Date,
) -> Option<Option<Decimal>> {
    let latest = |currency, day| {
        let mut known = known.iter();
        known.rfind(|entry| entry.currency == currency && entry.date <= day)
    };
    let start = latest(currency, day)?;
    let mut balance = Some(start.kind.amount());
    for &(date, own, amount) in flows {
        let counts = own == currency || latest(own, date).is_none();
        if counts && date > start.date && date <= day {
            let amount = exchange(rates, amount, own, currency, date);
            balance = balance
                .zip(amount)
                .map(|(balance, amount)| balance + amount);
        }
    }
    Some(balance)
}

/// The value of the holdings, one by one.
#[cfg(test)]
fn holdings_of(
    store: &Store,
    rates: &[ExchangeRate],
    account: AccountId,
    currency: Currency,
    day: Date,
) -> Option<Decimal> {
    let mut sum = Decimal::ZERO;
    for asset in store.assets().unwrap() {
        let mut units = store.held_quantity(account, asset.id, day).unwrap();
        if units.is_zero() {
            continue;
        }
        for split in store.splits(asset.id).unwrap() {
            if split.date > day {
                let (after, before) = (split.numerator.get(), split.denominator.get());
                units = units * Decimal::from(after) / Decimal::from(before);
            }
        }
        let price = store.price_on(asset.id, day).unwrap()?.price.get();
        sum += exchange(rates, units * price, asset.currency, currency, day)?;
    }
    Some(sum)
}

/// Balances and net worth of each day of a series, and the results of the holdings as they were.
#[test]
fn cash_adds_up_and_changes_no_result() {
    let round = |amount: Decimal| amount.round_dp(9);
    let (mut computed, mut gaps, mut estimates) = (0, 0, 0);
    for seed in 300..316 {
        let mut sample = Sample::mixed(seed, 60);
        sample.receive(60);
        let period = sample.period(60);
        let results = |sample: &Sample| -> Vec<String> {
            let cases = sample.scopes.iter();
            let cases = cases.flat_map(|&s| [(s, Currency::Eur), (s, Currency::Usd)]);
            cases
                .map(|(scope, currency)| {
                    let series = sample.store.series(scope, period, currency).unwrap();
                    let result = sample.store.performance(scope, period, currency);
                    format!("{series:?} {result:?}")
                })
                .collect()
        };
        let before = results(&sample);
        sample.hold_cash(60);
        assert_eq!(results(&sample), before, "{seed}");

        let store = &sample.store;
        let rates = store.exchange_rates().unwrap();
        let accounts: Vec<_> = store.accounts().unwrap().iter().map(|a| a.id).collect();
        for scope in [Scope::Portfolio, sample.scopes[1]] {
            let accounts = match scope {
                Scope::Portfolio => &accounts[..],
                _ => &accounts[..1],
            };
            for currency in [Currency::Eur, Currency::Usd] {
                let input = store.series_input(scope, period, period, currency).unwrap();
                for (day, worth) in input.compute_net_worth().unwrap().points {
                    let balances = store.cash_balances(day).unwrap();
                    let (mut cash, mut holdings) = (Some(Decimal::ZERO), Some(Decimal::ZERO));
                    let mut followed = false;
                    for &account in accounts {
                        let mut known = store.cash_entries(Scope::Account(account)).unwrap();
                        known.retain(|entry| matches!(entry.kind, CashKind::Balance(_)));
                        let flows = flows_of(store, account);
                        for own in [Currency::Eur, Currency::Usd] {
                            let mut found = balances.iter();
                            let found = found.find(|b| b.account == account && b.currency == own);
                            let expected = balance_of(&known, &flows, &rates, own, day);
                            assert_eq!(
                                found.map(|b| b.amount.clone().ok().map(round)),
                                expected.map(|b| b.map(round)),
                                "{seed} {day}"
                            );
                            let Some(balance) = expected else { continue };
                            followed = true;
                            estimates += usize::from(found.unwrap().estimated);
                            let value = balance
                                .and_then(|balance| exchange(&rates, balance, own, currency, day));
                            cash = cash.zip(value).map(|(sum, value)| sum + value);
                        }
                        let value = holdings_of(store, &rates, account, currency, day);
                        holdings = holdings.zip(value).map(|(sum, value)| sum + value);
                    }
                    let expected = cash.zip(holdings).map(|(c, h)| [c, h, c + h].map(round));
                    let found = worth
                        .as_ref()
                        .map(|w| [w.cash, w.holdings, w.total].map(round));
                    assert_eq!(found, expected, "{seed} {scope:?} {day}");
                    match store.net_worth(scope, day, currency) {
                        Ok(alone) => assert_eq!(alone, worth.clone().filter(|_| followed)),
                        Err(Error::MissingData(missing)) => {
                            assert!(worth.is_none() && !missing.is_empty());
                        }
                        Err(error) => panic!("{error}"),
                    }
                    let until = Period::new(period.start(), day).unwrap();
                    if let (Some(worth), Ok(result)) =
                        (&worth, store.performance(scope, until, currency))
                    {
                        assert_eq!(worth.holdings, result.market_value);
                    }
                    computed += usize::from(worth.is_some() && followed);
                    gaps += usize::from(worth.is_none());
                }
            }
        }
    }
    assert!(
        computed > 300 && gaps > 300 && estimates > 100,
        "{computed} {gaps} {estimates}"
    );
}

#[cfg(test)]
fn period(start: &str, end: &str) -> Period {
    Period::new(date(start), date(end)).unwrap()
}

/// Market value, invested capital, net gain and return of each day.
#[cfg(test)]
fn figures(series: Series<Performance>) -> Vec<Option<[Decimal; 4]>> {
    let points = series.points.into_iter();
    let figures = points.map(|(_, point)| {
        point.map(|p| {
            let percent = p.return_percent.unwrap().round_dp(4);
            [p.market_value, p.invested_capital, p.net_gain, percent]
        })
    });
    figures.collect()
}

#[cfg(test)]
fn row(figures: [&str; 4]) -> Option<[Decimal; 4]> {
    Some(figures.map(dec))
}

#[test]
fn a_day_without_a_price_is_a_gap() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-01-02", "10", "100");
    store.add_transaction(&purchase).unwrap();
    store
        .set_price(&price(&asset, "2024-01-04", "120"))
        .unwrap();

    let period = period("2024-01-01", "2024-01-05");
    let series = store.series(Scope::Portfolio, period, Currency::Eur);
    let points = series.unwrap().points;
    // Nothing is held on the first day, so nothing is missing: its value is zero.
    let first = points[0].1.as_ref().unwrap();
    assert_eq!((first.market_value, first.return_percent), (dec("0"), None));
    assert_eq!((&points[1].1, &points[2].1), (&None, &None));
    // 10 * 120 on 1000 invested.
    for (day, point) in &points[3..] {
        let point = point.as_ref().unwrap();
        assert_eq!(
            (point.market_value, point.net_gain),
            (dec("1200"), dec("200")),
            "{day}"
        );
    }
}

#[test]
fn a_split_changes_the_units_but_not_the_value() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-01-01", "10", "100");
    store.add_transaction(&purchase).unwrap();
    store.set_split(&split(&asset, "2024-01-03", 4, 1)).unwrap();
    let purchase = buy(&account, &asset, "2024-01-03", "8", "30");
    store.add_transaction(&purchase).unwrap();
    // Prices are adjusted: 25 is 100 before the split.
    store.set_price(&price(&asset, "2024-01-01", "25")).unwrap();
    store.set_price(&price(&asset, "2024-01-03", "30")).unwrap();

    let period = period("2024-01-01", "2024-01-03");
    let series = store.series(Scope::Portfolio, period, Currency::Eur);
    // 10 * 4 * 25 twice, then 48 * 30. Capital: 1000, 1000 and 1240, on average 1080.
    let expected = [
        row(["1000", "1000", "0", "0"]),
        row(["1000", "1000", "0", "0"]),
        row(["1440", "1240", "200", "18.5185"]),
    ];
    assert_eq!(figures(series.unwrap()), expected);

    let (prices, trades) = store.price_series(asset.id, period, period).unwrap();
    let prices: Vec<_> = prices
        .points
        .iter()
        .map(|(_, p)| p.unwrap().get())
        .collect();
    assert_eq!(prices, ["25", "25", "30"].map(dec));
    let trade = |day, quantity, unit_price, adjusted| Trade {
        date: date(day),
        time: None,
        kind: TransactionKind::Buy,
        quantity: dec(quantity),
        unit_price: Some(dec(unit_price)),
        entered: None,
        adjusted,
    };
    // On the day of the split, units are the new ones already.
    let expected = [
        trade("2024-01-01", "40", "25", true),
        trade("2024-01-03", "8", "30", false),
    ];
    assert_eq!(trades, expected);
}

#[test]
fn trades_in_the_other_currency_are_converted() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Usd);
    store
        .set_exchange_rate(&rate("2024-01-02", "1.25"))
        .unwrap();
    store.set_split(&split(&asset, "2024-01-03", 4, 1)).unwrap();
    for day in ["2024-01-01", "2024-01-02"] {
        let mut purchase = buy(&account, &asset, day, "10", "100");
        purchase.price_currency = Currency::Eur;
        purchase.time = Some("15:30".parse().unwrap());
        store.add_transaction(&purchase).unwrap();
    }
    let days = period("2024-01-01", "2024-01-03");
    let trades = store.price_series(asset.id, days, days).unwrap().1;
    // The first day has no rate: the price cannot be placed among those in dollars.
    let trade = |day, unit_price: Option<&str>| Trade {
        date: date(day),
        time: Some("15:30".parse().unwrap()),
        kind: TransactionKind::Buy,
        quantity: dec("40"),
        unit_price: unit_price.map(dec),
        entered: Some((Amount::new(dec("100")).unwrap(), Currency::Eur)),
        adjusted: true,
    };
    // 100 / 4 * 1.25
    let expected = [
        trade("2024-01-01", None),
        trade("2024-01-02", Some("31.25")),
    ];
    assert_eq!(trades, expected);
}

#[test]
fn a_dollar_asset_follows_the_rate_of_each_day() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Usd);
    for (day, value) in [("2024-01-01", "1.1"), ("2024-01-02", "1.25")] {
        store.set_exchange_rate(&rate(day, value)).unwrap();
    }
    for (day, value) in [("01", "110"), ("03", "125"), ("05", "150")] {
        let point = price(&asset, &format!("2024-01-{day}"), value);
        store.set_price(&point).unwrap();
    }
    for transaction in [
        buy(&account, &asset, "2024-01-01", "10", "110"),
        buy(&account, &asset, "2024-01-04", "10", "125"),
        sell(&account, &asset, "2024-01-05", "10", "150"),
    ] {
        store.add_transaction(&transaction).unwrap();
    }
    let period = period("2024-01-01", "2024-01-05");
    let scope = Scope::Holding(account.id, asset.id);
    let series = store.series(scope, period, Currency::Eur);
    let expected = [
        // 1100 / 1.1
        row(["1000", "1000", "0", "0"]),
        // Only the rate changed: 1100 / 1.25.
        row(["880", "1000", "-120", "-12"]),
        // 1250 / 1.25
        row(["1000", "1000", "0", "0"]),
        row(["2000", "2000", "0", "0"]),
        // Sold for 1200, and 1200 left, of 2000. Capital: 3 days of 1000 and 2 of 2000.
        row(["1200", "1000", "400", "28.5714"]),
    ];
    assert_eq!(figures(series.unwrap()), expected);
}

#[test]
fn a_long_period_has_regular_steps_and_both_ends() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (_, asset) = add_holding(&mut store, Currency::Eur);
    for (start, end, step, count) in [
        ("2024-01-01", "2024-01-01", 1, 1),
        ("2024-01-01", "2025-02-03", 1, 400),
        ("2024-01-01", "2025-02-04", 2, 201),
        ("2015-01-01", "2025-01-01", 10, 367),
        ("0001-01-01", "9999-12-31", 9154, 400),
    ] {
        let whole = period(start, end);
        let (series, _) = store.price_series(asset.id, whole, whole).unwrap();
        assert_eq!((series.step, series.points.len()), (step, count), "{end}");
        let days: Vec<_> = series.points.iter().map(|(day, _)| *day).collect();
        assert_eq!((days[0], days[count - 1]), (date(start), date(end)));
        let steps = days.windows(2).map(|pair| pair[0].duration_until(pair[1]));
        let steps: Vec<_> = steps.map(|step| step.as_hours() / 24).collect();
        let (last, others) = steps.split_last().unwrap_or((&1, &[]));
        assert!(others.iter().all(|&days| days == i64::from(step)));
        assert!((1..=i64::from(step)).contains(last));
    }
}

#[test]
fn a_window_shows_more_days_of_its_part_of_the_period() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2016-05-04", "1", "10");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&asset, "2020-03-01", "7")).unwrap();
    let whole = period("2015-01-01", "2025-01-01");
    for (start, end, step, first, last, count) in [
        (
            "2015-01-01",
            "2025-01-01",
            10,
            "2015-01-01",
            "2025-01-01",
            367,
        ),
        ("2020-02-29", "2020-03-07", 1, "2020-02-29", "2020-03-07", 8),
        (
            "2020-01-01",
            "2022-01-01",
            2,
            "2020-01-01",
            "2022-01-01",
            367,
        ),
        ("2020-01-01", "2020-01-01", 1, "2020-01-01", "2020-01-01", 1),
        // Out of a period that changed since.
        ("2014-01-01", "2015-01-03", 1, "2015-01-01", "2015-01-03", 3),
        ("2025-02-01", "2025-03-01", 1, "2025-01-01", "2025-01-01", 1),
    ] {
        let window = period(start, end);
        let (series, trades) = store.price_series(asset.id, whole, window).unwrap();
        assert_eq!((series.step, series.points.len()), (step, count), "{start}");
        assert_eq!(series.points[0].0, date(first));
        assert_eq!(series.points[count - 1].0, date(last));
        assert_eq!(trades.len(), 1);
        for (day, value) in series.points {
            let expected = (day >= date("2020-03-01")).then(|| dec("7"));
            assert_eq!(value.map(Amount::get), expected, "{day}");
        }
    }
}

/// The old prices of each day, against the prices and the units held read one by one.
#[test]
fn old_prices_are_those_of_what_is_held_that_day() {
    let mut found = 0;
    for seed in 600..640 {
        let mut sample = Sample::mixed(seed, 60);
        let period = sample.period(60);
        let store = &sample.store;
        let is_held = |scope: Scope, asset: AssetId, day: Date| {
            let transactions = store.transactions(scope).unwrap().into_iter();
            let mut accounts: Vec<_> = transactions
                .filter(|t| t.asset == asset)
                .map(|t| t.account)
                .collect();
            accounts.dedup();
            accounts.iter().any(|&account| {
                let quantity = store.held_quantity(account, asset, day);
                quantity.is_ok_and(|quantity| !quantity.is_zero())
            })
        };
        for &scope in &sample.scopes {
            let input = store.series_input(scope, period, period, Currency::Eur);
            let Ok(series) = input.unwrap().compute() else {
                continue;
            };
            let old_on = |day: Date| {
                let old = store.assets().unwrap().into_iter().filter_map(|asset| {
                    let price = store.price_on(asset.id, day).unwrap()?.date;
                    let days = price.duration_until(day).as_hours() / 24;
                    (days > 7 && is_held(scope, asset.id, day)).then_some((asset.id, price))
                });
                old.collect::<BTreeMap<_, _>>()
            };
            assert_eq!(series.old_prices.len(), series.points.len());
            for ((day, _), old) in series.points.iter().zip(&series.old_prices) {
                assert_eq!(*old, old_on(*day), "{seed} {scope:?} {day}");
                found += old.len();
            }
            let before = period.start().yesterday().unwrap();
            assert_eq!(series.old_opening, old_on(before), "{seed} {scope:?}");
        }
    }
    assert!(found > 500, "{found}");
}

#[test]
fn a_history_that_starts_after_the_first_purchase_is_told() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2026-03-02", "1", "10");
    store.add_transaction(&purchase).unwrap();
    let listing = Listing {
        source: Source::Yahoo,
        symbol: Name::new("LATE").unwrap(),
    };
    store.link_asset(asset.id, &listing).unwrap();
    // Nothing was fetched yet.
    assert_eq!(store.late_history(asset.id).unwrap(), None);
    let today = date("2026-12-28");
    let mut fetch = |first: &str, late: bool| {
        let request = store.price_request(asset.id, today).unwrap().unwrap();
        let price = Amount::new(dec("5")).unwrap();
        let history = PriceHistory {
            closes: [(date(first), price), (today, price)].into(),
            ..PriceHistory::default()
        };
        let recorded = store.record_prices(&request.whole(), &history).unwrap();
        assert_eq!(recorded, Recorded::Saved);
        let expected = late.then(|| LateHistory {
            needed: date("2026-03-02"),
            first: date(first),
        });
        assert_eq!(store.late_history(asset.id).unwrap(), expected);
    };
    fetch("2026-12-02", true);
    fetch("2026-03-10", true);
    // A holiday is not late.
    fetch("2026-03-09", false);
}

#[test]
fn a_series_already_read_is_computed_while_the_store_changes() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-01-01", "10", "100");
    store.add_transaction(&purchase).unwrap();
    store
        .set_price(&price(&asset, "2024-01-01", "110"))
        .unwrap();
    let period = period("2024-01-01", "2024-01-02");
    let before = store.series(Scope::Portfolio, period, Currency::Eur);
    let input = store.series_input(Scope::Portfolio, period, period, Currency::Eur);
    store.set_price(&price(&asset, "2024-01-01", "90")).unwrap();
    assert_eq!(input.unwrap().compute().unwrap(), before.unwrap());
}

#[test]
fn an_overflow_concerns_only_its_series() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, huge) = add_holding(&mut store, Currency::Eur);
    let normal = asset("Other", Currency::Eur);
    store.add_asset(&normal).unwrap();
    let largest = Decimal::MAX.to_string();
    store
        .set_price(&price(&huge, "2024-01-02", &largest))
        .unwrap();
    store.set_price(&price(&normal, "2024-01-01", "1")).unwrap();
    for asset in [&huge, &normal] {
        let purchase = buy(&account, asset, "2024-01-02", "2", "1");
        store.add_transaction(&purchase).unwrap();
    }
    let period = period("2024-01-01", "2024-01-02");
    let series = |scope| store.series(scope, period, Currency::Eur);
    assert!(matches!(series(Scope::Portfolio), Err(Error::Overflow)));
    assert!(series(Scope::Asset(normal.id)).is_ok());
}

/// `cargo test --release -p portfolio-core --test series -- --ignored --nocapture`
#[test]
#[ignore = "measures the time"]
#[expect(clippy::print_stdout, reason = "the time is the result")]
fn time_of_a_large_portfolio() {
    const DAYS: i32 = 3650;
    for transactions in [600, 10_000] {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let accounts = ["A", "B", "C"].map(account);
        for account in &accounts {
            store.add_account(account).unwrap();
        }
        let days: Vec<_> = (0..DAYS)
            .map(|day| (FIRST_DAY + day.days()).to_string())
            .collect();
        let mut numbers = Numbers(7);
        let assets: Vec<_> = (0..20)
            .map(|number| {
                let currency = [Currency::Eur, Currency::Usd][number % 2];
                asset(&format!("Asset {number}"), currency)
            })
            .collect();
        for asset in &assets {
            store.add_asset(asset).unwrap();
            for day in &days {
                let value = numbers.amount(9_000..90_000).to_string();
                store.set_price(&price(asset, day, &value)).unwrap();
            }
        }
        for day in &days {
            let value = numbers.amount(900..1300).to_string();
            store.set_exchange_rate(&rate(day, &value)).unwrap();
        }
        for number in 0..transactions {
            let day = &numbers.day(3000).to_string();
            let (quantity, value) = (numbers.amount(1..9000), numbers.amount(9_000..90_000));
            let (quantity, value) = (quantity.to_string(), value.to_string());
            let (account, asset) = (&accounts[number % 3], &assets[number % 20]);
            let purchase = buy(account, asset, day, &quantity, &value);
            store.add_transaction(&purchase).unwrap();
        }
        for account in &accounts {
            let balance = cash(account, "balance", &days[1], "1000 EUR");
            store.add_cash(&[balance]).unwrap();
        }
        let period = period(&days[0], &days[days.len() - 1]);
        let start = std::time::Instant::now();
        let series = store
            .series(Scope::Portfolio, period, Currency::Eur)
            .unwrap();
        let elapsed = start.elapsed();
        assert!(series.points.iter().all(|(_, point)| point.is_some()));
        println!(
            "{transactions} transactions, {} points: {elapsed:?}",
            series.points.len()
        );
        let start = std::time::Instant::now();
        let input = store.series_input(Scope::Portfolio, period, period, Currency::Eur);
        let worths = input.unwrap().compute_net_worth().unwrap();
        println!("net worth: {:?}", start.elapsed());
        assert!(worths.points.iter().all(|(_, point)| point.is_some()));
    }
}
