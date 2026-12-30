//! Random histories that mix units held and sold short, against a model that shares nothing with the
//! calculation: it keeps every lot in the units of today, adds up the money that moved, and goes
//! through each day.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/costs.rs"]
mod costs;
#[cfg(test)]
#[path = "common/cash.rs"]
mod entries;
#[cfg(test)]
#[path = "common/items.rs"]
mod items;
#[cfg(test)]
#[path = "common/short.rs"]
mod short;

use std::collections::{BTreeMap, BTreeSet};

use common::{account, add_holding, asset, buy, clock, dec, price, rate, sell, split};
use costs::paid;
use entries::cash;
use items::{add_item, item};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Allocation, Base, GroupKey, Grouping, Performance, Period, Report, Scope, Store,
    domain::{
        Account, AccountId, Amount, Asset, AssetId, CashKind, Currency, Income, IncomeKind,
        ItemKind, Transaction, TransactionKind,
    },
};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

const FIRST_DAY: Date = Date::constant(2023, 1, 1);
const DAYS: usize = 50;
const CURRENCIES: [Currency; 2] = [Currency::Eur, Currency::Usd];

/// Numbers that look random and are the same in every run (xorshift).
struct Numbers(u64);

#[cfg(test)]
impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap()).unwrap()
    }

    fn amount(&mut self, digits: usize) -> Decimal {
        Decimal::new((1 + self.below(digits)).try_into().unwrap(), 2)
    }
}

/// Everything the store has, by day.
struct World {
    store: Store,
    accounts: Vec<Account>,
    assets: Vec<Asset>,
    trades: Vec<Transaction>,
    costs: Vec<Income>,
    /// Dollars per euro.
    rates: Vec<Decimal>,
    /// Those of the index too.
    prices: BTreeMap<AssetId, Vec<Decimal>>,
    /// What the holdings are compared with. Nobody holds it.
    index: Asset,
    splits: Vec<(AssetId, usize, Decimal)>,
    /// Day of the known balance of the first account, whose other account has none.
    known: usize,
}

/// Some units bought or sold short together.
#[derive(Clone)]
struct Lot {
    units: Decimal,
    /// What they cost, or were sold for.
    amount: Decimal,
    /// The same, or their price when the period starts.
    capital: Decimal,
}

/// What a holding is at a moment, in the reporting currency. Lots are all held or all owed.
#[derive(Default)]
struct Side {
    lots: Vec<Lot>,
    owed: bool,
}

#[cfg(test)]
impl Side {
    fn units(&self) -> Decimal {
        self.lots.iter().map(|lot| lot.units).sum()
    }

    fn amount(&self) -> Decimal {
        self.lots.iter().map(|lot| lot.amount).sum()
    }

    fn capital(&self) -> Decimal {
        self.lots.iter().map(|lot| lot.capital).sum()
    }

    /// Each lot loses the same part.
    fn close(&mut self, units: Decimal) {
        let left = Decimal::ONE - units / self.units();
        if left.round_dp(18).is_zero() {
            self.lots.clear();
        }
        for lot in &mut self.lots {
            lot.units *= left;
            lot.amount *= left;
            lot.capital *= left;
        }
    }
}

#[cfg(test)]
fn day(index: usize) -> Date {
    FIRST_DAY + i64::try_from(index).unwrap().days()
}

#[cfg(test)]
fn index(day: Date) -> usize {
    let days = FIRST_DAY.duration_until(day).as_hours() / 24;
    days.try_into().unwrap()
}

#[cfg(test)]
impl World {
    fn new(seed: u64) -> Self {
        let mut numbers = Numbers((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (first, euros) = add_holding(&mut store, Currency::Eur);
        let (accounts, dollars) = (
            vec![first, account("Second")],
            asset("Dollars", Currency::Usd),
        );
        store.add_account(&accounts[1]).unwrap();
        store.add_asset(&dollars).unwrap();
        let assets = vec![euros, dollars];
        let mut world = Self {
            rates: Vec::new(),
            prices: BTreeMap::new(),
            splits: Vec::new(),
            trades: Vec::new(),
            costs: Vec::new(),
            known: numbers.below(DAYS),
            accounts,
            assets: assets.clone(),
            index: asset("Index", CURRENCIES[usize::from(seed % 3 == 0)]),
            store,
        };
        for index in 0..DAYS {
            if index == 0 || numbers.below(3) == 0 {
                let usd_per_eur = dec("0.9") + numbers.amount(40);
                let known = rate(&day(index).to_string(), &usd_per_eur.to_string());
                world.store.set_exchange_rate(&known).unwrap();
                world.rates.push(usd_per_eur);
            } else {
                world.rates.push(world.rates[index - 1]);
            }
        }
        for asset in &assets {
            let mut closes: Vec<Decimal> = Vec::new();
            for index in 0..DAYS {
                if index == 0 || numbers.below(2) == 0 {
                    let close = numbers.amount(9_000);
                    let known = price(asset, &day(index).to_string(), &close.to_string());
                    world.store.set_price(&known).unwrap();
                    closes.push(close);
                } else {
                    closes.push(closes[index - 1]);
                }
            }
            world.prices.insert(asset.id, closes);
            if numbers.below(2) == 0 {
                let (on, factor) = (1 + numbers.below(DAYS - 1), 2 + numbers.below(2));
                let units = u32::try_from(factor).unwrap();
                let known = split(asset, &day(on).to_string(), units, 1);
                world.store.set_split(&known).unwrap();
                world.splits.push((asset.id, on, Decimal::from(units)));
            }
        }
        world.trade(&mut numbers);
        for currency in ["EUR", "USD"] {
            let known = numbers.amount(900_000).to_string();
            let known = format!("{known} {currency}");
            let on = day(world.known).to_string();
            let known = cash(&world.accounts[0], "balance", &on, &known);
            world.store.add_cash(&[known]).unwrap();
        }
        world.add_index(&mut numbers);
        world
    }

    /// Its split changes nothing: the prices are adjusted for it.
    fn add_index(&mut self, numbers: &mut Numbers) {
        let index = self.index.clone();
        self.store.add_asset(&index).unwrap();
        self.store
            .set_split(&split(&index, &day(20).to_string(), 3, 1))
            .unwrap();
        let closes: Vec<_> = (0..DAYS)
            .map(|_| Decimal::TEN + numbers.amount(9_000))
            .collect();
        for (on, close) in closes.iter().enumerate() {
            let known = price(&index, &day(on).to_string(), &close.to_string());
            self.store.set_price(&known).unwrap();
        }
        self.prices.insert(index.id, closes);
    }

    /// Adds transactions that can happen, and costs of units sold short. A day can close everything
    /// and open the other side.
    fn trade(&mut self, numbers: &mut Numbers) {
        for account in self.accounts.clone() {
            for asset in self.assets.clone() {
                // Units of the day, below zero if they are owed.
                let mut units = Decimal::ZERO;
                let mut on = numbers.below(10);
                while on < DAYS {
                    let factor = self.factor(asset.id, |split| split == on);
                    units *= factor;
                    let mut todo = Vec::new();
                    if units.is_zero() || numbers.below(3) == 0 {
                        let more = numbers.amount(5_000);
                        let owed = if units.is_zero() {
                            numbers.below(2) == 0
                        } else {
                            units < Decimal::ZERO
                        };
                        todo.push(if owed { -more } else { more });
                    }
                    if numbers.below(3) == 0 {
                        // A part of what is there, or all of it and the other side.
                        let there: Decimal = units + todo.iter().sum::<Decimal>();
                        if numbers.below(2) == 0 {
                            todo.push(-(there * dec("0.4")).round_dp(3));
                        } else {
                            todo.push(-there);
                            if numbers.below(2) == 0 {
                                let more = numbers.amount(5_000);
                                let was_held = there > Decimal::ZERO;
                                todo.push(if was_held { -more } else { more });
                            }
                        }
                    }
                    for change in todo.into_iter().filter(|change| !change.is_zero()) {
                        self.add(numbers, (&account, &asset), on, units, change);
                        units += change;
                    }
                    if numbers.below(4) == 0 {
                        self.cost(numbers, &account, &asset, on);
                    }
                    let next = on + 1 + numbers.below(12);
                    for later in on + 1..next {
                        units *= self.factor(asset.id, |split| split == later);
                    }
                    on = next;
                }
            }
        }
    }

    fn add(
        &mut self,
        numbers: &mut Numbers,
        (account, asset): (&Account, &Asset),
        on: usize,
        units: Decimal,
        change: Decimal,
    ) {
        let make = match (units < Decimal::ZERO, change < Decimal::ZERO) {
            (true, false) => buy_back,
            (false, false) => buy,
            (_, true) if units > Decimal::ZERO => sell,
            _ => short_sell,
        };
        let quantity = change.abs().to_string();
        let price = numbers.amount(9_000).to_string();
        let mut trade = make(account, asset, &day(on).to_string(), &quantity, &price);
        trade.price_currency = CURRENCIES[numbers.below(2)];
        trade.fee_currency = CURRENCIES[numbers.below(2)];
        trade.fee = Amount::new(numbers.amount(500)).unwrap();
        self.store.add_transaction(&trade).unwrap();
        self.trades.push(trade);
    }

    fn cost(&mut self, numbers: &mut Numbers, account: &Account, asset: &Asset, on: usize) {
        let kind = match numbers.below(3) {
            0 => IncomeKind::Dividend(asset.id),
            1 => IncomeKind::OwedDividend(asset.id),
            _ => IncomeKind::BorrowFee(asset.id),
        };
        let amount = numbers.amount(2_000).to_string();
        let mut cost = paid(account, kind, &day(on).to_string(), &amount);
        cost.currency = CURRENCIES[numbers.below(2)];
        self.store.add_income(&cost).unwrap();
        self.costs.push(cost);
    }

    /// What the splits of the chosen days multiply the units with.
    fn factor(&self, asset: AssetId, chosen: impl Fn(usize) -> bool) -> Decimal {
        let splits = self.splits.iter();
        let splits = splits.filter(|(of, on, _)| *of == asset && chosen(*on));
        splits.map(|(_, _, factor)| factor).product()
    }

    fn convert(&self, amount: Decimal, from: Currency, to: Currency, on: usize) -> Decimal {
        match (from, to) {
            (Currency::Eur, Currency::Usd) => amount * self.rates[on],
            (Currency::Usd, Currency::Eur) => amount / self.rates[on],
            _ => amount,
        }
    }

    /// Price of a unit of today at a close.
    fn close(&self, asset: &Asset, currency: Currency, on: usize) -> Decimal {
        self.convert(self.prices[&asset.id][on], asset.currency, currency, on)
    }

    /// Goes through the days of one holding, up to and with the last one.
    fn follow(
        &self,
        (account, asset): (AccountId, &Asset),
        (start, end): (usize, usize),
        currency: Currency,
        figures: &mut Figures,
    ) {
        let mut side = Side::default();
        for on in 0..=end {
            if on == start && start > 0 {
                let close = self.close(asset, currency, start - 1);
                for lot in &mut side.lots {
                    lot.capital = lot.units * close;
                }
                figures.net -= Self::signed(&side, close);
            }
            let mut capital = side.capital();
            let mut open = !side.lots.is_empty();
            for trade in &self.trades {
                if (trade.account, trade.asset, index(trade.date)) != (account, asset.id, on) {
                    continue;
                }
                let later = self.factor(asset.id, |split| split > on);
                let units = trade.quantity.get() * later;
                let amount = trade.quantity.get() * trade.unit_price.get();
                let amount = self.convert(amount, trade.price_currency, currency, on);
                let is_owed = matches!(
                    trade.kind,
                    TransactionKind::ShortSell | TransactionKind::BuyBack
                );
                let before = side.amount();
                if matches!(
                    trade.kind,
                    TransactionKind::Buy | TransactionKind::ShortSell
                ) {
                    side.owed = is_owed;
                    side.lots.push(Lot {
                        units,
                        amount,
                        capital: amount,
                    });
                    capital += amount;
                    open = true;
                } else {
                    side.close(units);
                    if on >= start {
                        let part = before - side.amount();
                        let gain = if is_owed {
                            part - amount
                        } else {
                            amount - part
                        };
                        figures.realised += gain;
                    }
                }
                if on >= start {
                    let comes_in = matches!(
                        trade.kind,
                        TransactionKind::Sell | TransactionKind::ShortSell
                    );
                    figures.net += if comes_in { amount } else { -amount };
                    figures.net -= self.convert(trade.fee.get(), trade.fee_currency, currency, on);
                }
            }
            if on >= start && open {
                figures.capital_days += capital;
                figures.open_days.insert(on);
            }
        }
        let close = self.close(asset, currency, end);
        let signed = Self::signed(&side, close);
        figures.net += signed;
        if side.owed {
            figures.sold += side.amount();
            figures.value += side.amount() + signed;
        } else {
            figures.invested += side.amount();
            figures.value += signed;
        }
    }

    /// What closing everything would bring, below zero for what it would cost.
    fn signed(side: &Side, close: Decimal) -> Decimal {
        let value = side.units() * close;
        if side.owed { -value } else { value }
    }

    /// Follows the units held of an asset next to those of the index, day by day, and adds up the
    /// money that goes into both and comes out.
    fn follow_twin(
        &self,
        (account, asset): (AccountId, &Asset),
        (start, end): (usize, usize),
        currency: Currency,
        [own, twin]: &mut [Figures; 2],
    ) {
        // In units of the last day.
        let (mut held, mut copied, mut capital) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
        let index_close = |on: usize| self.close(&self.index, currency, on);
        for on in 0..=end {
            if on == start && start > 0 {
                capital = held * self.close(asset, currency, on - 1);
                copied = capital / index_close(on - 1);
                own.net -= capital;
                twin.net -= capital;
            }
            let mut of_day = capital;
            for trade in &self.trades {
                if (trade.account, trade.asset, index(trade.date)) != (account, asset.id, on) {
                    continue;
                }
                let units = trade.quantity.get() * self.factor(asset.id, |split| split > on);
                let amount = trade.quantity.get() * trade.unit_price.get();
                let amount = self.convert(amount, trade.price_currency, currency, on);
                let fee = self.convert(trade.fee.get(), trade.fee_currency, currency, on);
                let counts = if on >= start {
                    Decimal::ONE
                } else {
                    Decimal::ZERO
                };
                match trade.kind {
                    TransactionKind::Buy => {
                        held += units;
                        copied += amount / index_close(on);
                        capital += amount;
                        of_day += amount;
                        own.net -= (amount + fee) * counts;
                        twin.net -= amount * counts;
                    }
                    TransactionKind::Sell => {
                        let part = units / held;
                        own.net += (amount - fee) * counts;
                        twin.net += copied * part * index_close(on) * counts;
                        for left in [&mut held, &mut copied, &mut capital] {
                            *left = (*left * (Decimal::ONE - part)).round_dp(20);
                        }
                    }
                    TransactionKind::ShortSell | TransactionKind::BuyBack => {}
                }
            }
            if on >= start && !of_day.is_zero() {
                for side in [&mut *own, &mut *twin] {
                    side.capital_days += of_day;
                    side.open_days.insert(on);
                }
            }
        }
        for (side, value) in [
            (own, held * self.close(asset, currency, end)),
            (twin, copied * index_close(end)),
        ] {
            side.value += value;
            side.net += value;
        }
    }

    /// The units held, without those sold short, and the same money in the index.
    fn compared(
        &self,
        accounts: &[Account],
        days: (usize, usize),
        currency: Currency,
    ) -> [Figures; 2] {
        let mut both = <[Figures; 2]>::default();
        for account in accounts {
            for asset in &self.assets {
                self.follow_twin((account.id, asset), days, currency, &mut both);
            }
        }
        for paid in &self.costs {
            let on = index(paid.date);
            let is_counted = matches!(paid.kind, IncomeKind::Dividend(_))
                && accounts.iter().any(|account| account.id == paid.account);
            if is_counted && (days.0..=days.1).contains(&on) {
                let amount = paid.payment.gross().get();
                both[0].net += self.convert(amount, paid.currency, currency, on);
            }
        }
        both
    }

    fn figures(&self, scope: Scope, days: (usize, usize), currency: Currency) -> Figures {
        let mut figures = Figures::default();
        let (of_account, of_asset) = match scope {
            Scope::Portfolio => (None, None),
            Scope::Account(account) => (Some(account), None),
            Scope::Asset(asset) => (None, Some(asset)),
            Scope::Holding(account, asset) => (Some(account), Some(asset)),
        };
        let is_in = |account: AccountId, asset: AssetId| {
            of_account.is_none_or(|of| of == account) && of_asset.is_none_or(|of| of == asset)
        };
        for account in &self.accounts {
            for asset in &self.assets {
                if is_in(account.id, asset.id) {
                    self.follow((account.id, asset), days, currency, &mut figures);
                }
            }
        }
        for cost in &self.costs {
            let on = index(cost.date);
            if is_in(cost.account, cost.kind.asset().unwrap()) && (days.0..=days.1).contains(&on) {
                let amount = cost.payment.gross().get();
                let amount = self.convert(amount, cost.currency, currency, on);
                figures.net += match cost.kind {
                    IncomeKind::Dividend(_) => amount,
                    _ => -amount,
                };
            }
        }
        figures
    }

    /// What the first account got in this currency for units it owes: on each day, what buying back
    /// released, and at the end what is still held back.
    fn held_back(&self, currency: Currency, end: usize) -> (Vec<Decimal>, Decimal) {
        let mut released = vec![Decimal::ZERO; DAYS];
        let mut left = Decimal::ZERO;
        for asset in &self.assets {
            let mut side = Side::default();
            let is_in = |trade: &&Transaction| {
                (trade.account, trade.asset) == (self.accounts[0].id, asset.id)
                    && index(trade.date) <= end
            };
            for trade in self.trades.iter().filter(is_in) {
                let on = index(trade.date);
                let units = trade.quantity.get() * self.factor(asset.id, |split| split > on);
                match trade.kind {
                    TransactionKind::ShortSell => {
                        let paid = trade.quantity.get() * trade.unit_price.get();
                        let is_same = trade.price_currency == currency;
                        side.lots.push(Lot {
                            units,
                            amount: if is_same { paid } else { Decimal::ZERO },
                            capital: Decimal::ZERO,
                        });
                    }
                    TransactionKind::BuyBack => {
                        let before = side.amount();
                        side.close(units);
                        released[on] += before - side.amount();
                    }
                    TransactionKind::Buy | TransactionKind::Sell => {}
                }
            }
            left += side.amount();
        }
        (released, left)
    }

    /// What the first account has at the end of a day, from its known balances on, and what is held
    /// back from it.
    fn cash(&self, currency: Currency, end: usize) -> (Decimal, Decimal) {
        let account = &self.accounts[0];
        let (mut total, mut held) = (Decimal::ZERO, Decimal::ZERO);
        for entry in self.store.cash_entries(Scope::Portfolio).unwrap() {
            let CashKind::Balance(balance) = entry.kind else {
                panic!("only balances");
            };
            let (released, left) = self.held_back(entry.currency, end);
            held += self.convert(left, entry.currency, currency, end);
            let mut amount = balance + released[self.known + 1..].iter().sum::<Decimal>();
            for trade in self
                .trades
                .iter()
                .filter(|trade| trade.account == account.id)
            {
                if !(self.known + 1..=end).contains(&index(trade.date)) {
                    continue;
                }
                let paid = trade.quantity.get() * trade.unit_price.get();
                if trade.price_currency == entry.currency {
                    amount += match trade.kind {
                        TransactionKind::Sell => paid,
                        TransactionKind::ShortSell => Decimal::ZERO,
                        TransactionKind::Buy | TransactionKind::BuyBack => -paid,
                    };
                }
                if trade.fee_currency == entry.currency {
                    amount -= trade.fee.get();
                }
            }
            for cost in self.costs.iter().filter(|cost| cost.account == account.id) {
                let is_counted = (self.known + 1..=end).contains(&index(cost.date));
                if is_counted && cost.currency == entry.currency {
                    let gross = cost.payment.gross().get();
                    let is_received = matches!(cost.kind, IncomeKind::Dividend(_));
                    amount += if is_received { gross } else { -gross };
                }
            }
            total += self.convert(amount, entry.currency, currency, end);
        }
        (total, held)
    }
}

#[derive(Default)]
struct Figures {
    net: Decimal,
    realised: Decimal,
    value: Decimal,
    invested: Decimal,
    sold: Decimal,
    capital_days: Decimal,
    open_days: BTreeSet<usize>,
}

#[cfg(test)]
fn is_close(found: Decimal, expected: Decimal, what: &str) {
    let margin = dec("0.000000001") * (Decimal::ONE + expected.abs());
    assert!(
        (found - expected).abs() < margin,
        "{what}: {found}, not {expected}"
    );
}

#[cfg(test)]
fn compare(found: &Performance, expected: &Figures, what: &str) {
    is_close(found.net_gain, expected.net, &format!("{what} net"));
    is_close(
        found.realised_gain,
        expected.realised,
        &format!("{what} realised"),
    );
    is_close(found.market_value, expected.value, &format!("{what} value"));
    is_close(
        found.invested_capital,
        expected.invested,
        &format!("{what} invested"),
    );
    is_close(
        found.short.sold,
        expected.sold,
        &format!("{what} sold short"),
    );
    let unrealised = expected.value - expected.invested;
    is_close(
        found.unrealised_gain,
        unrealised,
        &format!("{what} unrealised"),
    );
    let days = Decimal::from(expected.open_days.len());
    let capital = expected.capital_days.checked_div(days);
    assert_eq!(found.return_percent.is_some(), capital.is_some(), "{what}");
    if let (Some(found), Some(capital)) = (found.return_percent, capital) {
        let percent = expected.net * Decimal::ONE_HUNDRED / capital;
        is_close(found, percent, &format!("{what} return"));
    }
    let committed = expected.invested + expected.sold;
    if committed > dec("0.000001") {
        let percent = unrealised * Decimal::ONE_HUNDRED / committed;
        is_close(
            found.unrealised_percent().unwrap(),
            percent,
            &format!("{what} since opening"),
        );
    }
}

#[test]
fn random_histories_match_an_independent_model() {
    let (mut short, mut turned) = (0, 0);
    for seed in 0..60 {
        let world = World::new(seed);
        let mut numbers = Numbers(seed + 77);
        let kinds: BTreeSet<_> = world.trades.iter().map(|t| t.kind.code()).collect();
        turned += usize::from(kinds.len() == 4);
        let mut scopes = vec![Scope::Portfolio];
        scopes.extend(
            world
                .accounts
                .iter()
                .map(|account| Scope::Account(account.id)),
        );
        scopes.extend(world.assets.iter().map(|asset| Scope::Asset(asset.id)));
        scopes.push(Scope::Holding(world.accounts[0].id, world.assets[1].id));
        for _ in 0..4 {
            let (a, b) = (numbers.below(DAYS), numbers.below(DAYS));
            let (start, end) = (a.min(b), a.max(b));
            let period = Period::new(day(start), day(end)).unwrap();
            for currency in CURRENCIES {
                for &scope in &scopes {
                    let what = format!("seed {seed}, {start}..{end}, {currency:?}, {scope:?}");
                    let found = world.store.performance(scope, period, currency).unwrap();
                    let expected = world.figures(scope, (start, end), currency);
                    short += usize::from(!expected.sold.is_zero());
                    compare(&found, &expected, &what);
                }
                // The first account counts what closing everything would leave in cash.
                let worth = world.store.net_worth(Scope::Portfolio, day(end), currency);
                let Some(worth) = worth.unwrap() else {
                    assert!(end < world.known);
                    continue;
                };
                assert!(end >= world.known);
                let [first, second] = [0, 1].map(|number| {
                    let scope = Scope::Account(world.accounts[number].id);
                    world.figures(scope, (end, end), currency)
                });
                let (cash, held) = world.cash(currency, end);
                is_close(worth.cash, cash, "cash");
                // In the other account, only the gain counts.
                let total = cash + held + first.value - first.sold + second.value;
                is_close(
                    worth.total,
                    total,
                    &format!("seed {seed}, day {end}, net worth"),
                );
            }
        }
    }
    assert!(short > 500 && turned > 30, "{short} {turned}");
}

/// The parts of what an allocation counts, by a key, and the gains of what is sold short, against the
/// model.
#[cfg(test)]
fn compare_allocation(world: &World, scope: Scope, end: usize, currency: Currency, what: &str) {
    let period = Period::new(FIRST_DAY, day(end)).unwrap();
    let report = world.store.report(period, currency).unwrap();
    let performance = report.performance(scope).unwrap();
    let found = report.allocation(scope, Base::Holdings).unwrap();
    assert!(found.left_out.is_empty(), "{what}");
    is_close(found.overall, performance.market_value, what);
    let mut expected: [BTreeMap<GroupKey, (Decimal, Decimal)>; 3] = Default::default();
    let mut owed = Decimal::ZERO;
    for account in &world.accounts {
        if scope != Scope::Portfolio && scope != Scope::Account(account.id) {
            continue;
        }
        for asset in &world.assets {
            let holding = Scope::Holding(account.id, asset.id);
            let figures = world.figures(holding, (end, end), currency);
            if figures.sold > Decimal::ZERO {
                owed += figures.value;
            } else if figures.value > Decimal::ZERO {
                let keys = [
                    GroupKey::Asset(asset.id),
                    GroupKey::Account(account.id),
                    GroupKey::Currency(asset.currency),
                ];
                for (groups, key) in expected.iter_mut().zip(keys) {
                    let (value, cost) = groups.entry(key).or_default();
                    *value += figures.value;
                    *cost += figures.invested;
                }
            }
        }
    }
    let gains = found.apart.shorts.iter().map(|short| short.gain);
    is_close(gains.sum(), owed, what);
    let groupings = [Grouping::Asset, Grouping::Account, Grouping::Currency];
    for (by, mut expected) in groupings.into_iter().zip(expected) {
        let groups = found.groups(by).unwrap();
        let mut shares = Decimal::ZERO;
        for group in &groups {
            let (value, cost) = expected.remove(&group.key).unwrap();
            is_close(group.value, value, what);
            let percent = (value - cost) * Decimal::ONE_HUNDRED / cost;
            is_close(group.unrealised_percent().unwrap(), percent, what);
            let share = group.share.unwrap();
            assert!(share >= Decimal::ZERO && share.round_dp(20) <= Decimal::ONE_HUNDRED);
            shares += share;
        }
        assert!(expected.is_empty(), "{what}: {expected:?}");
        assert!(groups.is_empty() || shares.round_dp(20) == Decimal::ONE_HUNDRED);
    }

    let worth = report.net_worth(scope).unwrap();
    let found = report.allocation(scope, Base::NetWorth).unwrap();
    let total = worth.map_or(performance.market_value, |worth| worth.total);
    is_close(found.overall, total, &format!("{what} net worth"));
    compare_narrower_bases(&report, scope, &found, what);
}

/// Without the items, or without the units too, each account has the same parts as in the net worth.
#[cfg(test)]
fn compare_narrower_bases(report: &Report, scope: Scope, worth: &Allocation, what: &str) {
    let of = |found: &Allocation, by| -> BTreeMap<GroupKey, Decimal> {
        let groups = found.groups(by).unwrap().into_iter();
        groups.map(|group| (group.key, group.value)).collect()
    };
    let known = report.allocation(scope, Base::HoldingsAndCash).unwrap();
    let mut accounts = of(worth, Grouping::Account);
    let items = accounts.remove(&GroupKey::Items).unwrap_or_default();
    assert_eq!(of(&known, Grouping::Account), accounts, "{what}");
    is_close(known.total + items, worth.total, what);
    let without_items = worth.overall - items - worth.apart.debts;
    is_close(known.overall, without_items, what);

    let cash = report.allocation(scope, Base::Cash).unwrap();
    let mut kinds = of(worth, Grouping::Kind);
    kinds.retain(|key, _| *key == GroupKey::Cash);
    assert_eq!(of(&cash, Grouping::Kind), kinds, "{what}");
    assert_eq!(cash.apart.negative_cash, worth.apart.negative_cash);
    assert_eq!(cash.balances, worth.balances, "{what}");
    assert!(cash.apart.shorts.is_empty() && cash.left_out.is_empty());
}

#[test]
fn an_allocation_adds_up_to_the_overview_and_matches_the_model() {
    for seed in 0..60 {
        let mut world = World::new(200 + seed);
        let mut numbers = Numbers(seed + 7);
        let home = item("Home", ItemKind::RealEstate, Currency::Usd);
        let loan = item("Loan", ItemKind::Mortgage, Currency::Eur);
        for item in [&home, &loan] {
            let on = day(numbers.below(DAYS)).to_string();
            let amount = numbers.amount(900_000).to_string();
            add_item(&mut world.store, item, &[(&on, &amount)]);
        }
        let accounts = world.accounts.iter();
        let mut scopes: Vec<_> = accounts.map(|account| Scope::Account(account.id)).collect();
        scopes.push(Scope::Portfolio);
        for _ in 0..3 {
            let end = numbers.below(DAYS);
            for currency in CURRENCIES {
                for &scope in &scopes {
                    let what = format!("seed {seed}, day {end}, {currency:?}, {scope:?}");
                    compare_allocation(&world, scope, end, currency, &what);
                }
            }
        }
    }
}

#[test]
fn random_comparisons_with_an_index_match_the_model() {
    let mut returns = 0;
    for seed in 0..400 {
        let world = World::new(1_000 + seed);
        let mut numbers = Numbers(seed + 77);
        let (a, b) = (numbers.below(DAYS), numbers.below(DAYS));
        let (start, end) = (a.min(b), a.max(b));
        let period = Period::new(day(start), day(end)).unwrap();
        let currency = CURRENCIES[numbers.below(2)];
        let one = Scope::Account(world.accounts[0].id);
        for (scope, accounts) in [(Scope::Portfolio, 2), (one, 1)] {
            let index = world.index.id;
            let input = world
                .store
                .comparison_input(scope, index, period, period, currency);
            let found = input.unwrap().compute().unwrap();
            for on in [start + numbers.below(end - start + 1), end] {
                let expected = world.compared(&world.accounts[..accounts], (start, on), currency);
                let compared = found.series.points[on - start].1.as_ref().unwrap();
                for (found, expected) in [&compared.portfolio, &compared.twin].iter().zip(&expected)
                {
                    let what = format!("seed {seed}, {start}..{on}, {currency:?}, {scope:?}");
                    is_close(found.net_gain, expected.net, &what);
                    is_close(found.market_value, expected.value, &what);
                    let days = Decimal::from(expected.open_days.len());
                    let capital = expected.capital_days.checked_div(days);
                    assert_eq!(found.return_percent.is_some(), capital.is_some(), "{what}");
                    if let (Some(found), Some(capital)) = (found.return_percent, capital) {
                        is_close(found, expected.net * Decimal::ONE_HUNDRED / capital, &what);
                        returns += 1;
                    }
                }
            }
        }
    }
    assert!(returns > 2_000, "{returns}");
}

#[test]
fn every_day_of_an_evolution_is_the_figure_of_its_period() {
    for seed in 0..15 {
        let world = World::new(100 + u64::try_from(seed).unwrap());
        let period = Period::new(day(seed), day(DAYS - 1)).unwrap();
        for scope in [Scope::Portfolio, Scope::Account(world.accounts[0].id)] {
            let input = world
                .store
                .series_input(scope, period, period, Currency::Eur);
            for (end, found) in input.unwrap().compute().unwrap().points {
                let until = Period::new(period.start(), end).unwrap();
                let expected = world.store.performance(scope, until, Currency::Eur);
                assert_eq!(found.unwrap(), expected.unwrap());
            }
            let input = world
                .store
                .series_input(scope, period, period, Currency::Eur);
            for (end, found) in input.unwrap().compute_net_worth().unwrap().points {
                if let Some(expected) = world.store.net_worth(scope, end, Currency::Eur).unwrap() {
                    assert_eq!(found.unwrap(), expected);
                }
            }
        }
    }
}

#[test]
fn a_ranking_has_the_figures_of_the_model_and_adds_up() {
    let mut short = 0;
    for seed in 0..150 {
        let world = World::new(3_000 + seed);
        let mut numbers = Numbers(seed + 77);
        let (a, b) = (numbers.below(DAYS), numbers.below(DAYS));
        let days = (a.min(b), a.max(b));
        let period = Period::new(day(days.0), day(days.1)).unwrap();
        for currency in CURRENCIES {
            let report = world.store.report(period, currency).unwrap();
            let account = world.accounts[1].id;
            for scope in [Scope::Portfolio, Scope::Account(account)] {
                let found = report.ranking(scope).unwrap();
                assert!(found.left_out.is_empty());
                let mut total = Decimal::ZERO;
                for asset in &world.assets {
                    let own = match scope {
                        Scope::Portfolio => Scope::Asset(asset.id),
                        _ => Scope::Holding(account, asset.id),
                    };
                    let figures = world.figures(own, days, currency);
                    total += figures.net;
                    let mut ranked = found.assets.iter();
                    if let Some(ranked) = ranked.find(|ranked| ranked.asset == asset.id) {
                        compare(&ranked.performance, &figures, &format!("{seed} {own:?}"));
                        short += usize::from(ranked.short);
                    } else {
                        assert!(figures.open_days.is_empty() && figures.net.is_zero());
                    }
                }
                is_close(found.net_gain.unwrap(), total, "total");
                is_close(found.assets_gain.unwrap(), total, "sum");
                let overview = report.performance(scope).unwrap();
                assert_eq!(found.net_gain, Some(overview.net_gain));
            }
        }
    }
    assert!(short > 100, "{short}");
}

/// The row of an asset held in several accounts.
#[test]
fn the_total_of_an_asset_agrees_with_its_holdings() {
    let (mut single, mut both_ways) = (0, 0);
    for seed in 0..80 {
        let world = World::new(9_000 + seed);
        let mut numbers = Numbers(seed + 77);
        let (a, b) = (numbers.below(DAYS), numbers.below(DAYS));
        let days = (a.min(b), a.max(b));
        let period = Period::new(day(days.0), day(days.1)).unwrap();
        for currency in CURRENCIES {
            let report = world.store.report(period, currency).unwrap();
            for asset in &world.assets {
                let what = format!("{seed} {days:?} {currency:?}");
                let total = report.performance(Scope::Asset(asset.id)).unwrap();
                for account in &world.accounts {
                    let units = world.store.units(account.id, asset.id, period.end());
                    let found = report.units(account.id, asset.id).unwrap();
                    assert_eq!(found, units.unwrap(), "{what}");
                }
                let figures = world.figures(Scope::Asset(asset.id), days, currency);
                compare(&total, &figures, &what);
                let holdings = world.accounts.iter().map(|account| {
                    let scope = Scope::Holding(account.id, asset.id);
                    report.performance(scope).unwrap()
                });
                let holdings: Vec<_> = holdings.collect();
                let amounts: [fn(&Performance) -> Decimal; 9] = [
                    |own| own.market_value,
                    |own| own.invested_capital,
                    |own| own.unrealised_gain,
                    |own| own.net_gain,
                    |own| own.income,
                    |own| own.fees,
                    |own| own.short.sold,
                    |own| own.quantity.unwrap(),
                    |own| own.short.quantity.unwrap(),
                ];
                for amount in amounts {
                    let sum = holdings.iter().map(amount).sum();
                    is_close(amount(&total), sum, &what);
                }
                both_ways += usize::from(
                    total.quantity > Some(Decimal::ZERO)
                        && total.short.quantity > Some(Decimal::ZERO),
                );
                // Nothing in the other account by then: this one has it all.
                let traded = |account: &Account| {
                    let is_own = |of: AccountId, on: Date| of == account.id && index(on) <= days.1;
                    let mut trades = world.trades.iter().filter(|t| t.asset == asset.id);
                    let costs = world.costs.iter();
                    let mut costs = costs.filter(|cost| cost.kind.asset() == Some(asset.id));
                    trades.any(|t| is_own(t.account, t.date))
                        || costs.any(|cost| is_own(cost.account, cost.date))
                };
                let there: Vec<_> = world.accounts.iter().map(traded).collect();
                if let [true, false] | [false, true] = there[..] {
                    assert_eq!(total, holdings[usize::from(there[1])], "{what}");
                    single += 1;
                }
            }
        }
    }
    assert!(single > 0 && both_ways > 20, "{single} {both_ways}");
}
