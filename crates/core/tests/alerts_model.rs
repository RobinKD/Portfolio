//! Alerts against an independent model, which computes with fractions and keeps the whole history of
//! the checks instead of a state.
#![cfg(test)]

#[path = "common/alerts.rs"]
mod alerts;
mod common;

use std::collections::BTreeMap;

use alerts::{alert, day_rule, gain_rule, price_rule, value_rule};
use common::{account, add_holding, asset, buy, clock, price, rate, sell, split};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Reading, Store,
    domain::{Account, Alert, AlertId, AlertRule, Asset, Currency, Side},
};
use rust_decimal::Decimal;

/// A fraction in lowest terms, with a denominator above zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fraction(i128, i128);

impl Fraction {
    const ZERO: Self = Self(0, 1);

    fn new(numerator: i128, denominator: i128) -> Self {
        let (mut a, mut b) = (numerator.abs(), denominator.abs());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let sign = denominator.signum();
        Self(sign * numerator / a, sign * denominator / a)
    }

    fn of(value: Decimal) -> Self {
        Self::new(value.mantissa(), 10_i128.pow(value.scale()))
    }

    fn plus(self, other: Self) -> Self {
        Self::new(self.0 * other.1 + other.0 * self.1, self.1 * other.1)
    }

    fn times(self, other: Self) -> Self {
        let (a, b) = (Self::new(self.0, other.1), Self::new(other.0, self.1));
        Self(a.0 * b.0, a.1 * b.1)
    }

    fn over(self, other: Self) -> Self {
        self.times(Self::new(other.1, other.0))
    }

    fn at_least(self, other: Self) -> bool {
        self.0 * other.1 >= other.0 * self.1
    }

    /// The same number as a decimal with few digits, if it is one.
    fn short(self) -> Option<Decimal> {
        let scale = 1_000_000;
        let whole = self.0.checked_mul(scale)?;
        (whole % self.1 == 0).then(|| Decimal::from_i128_with_scale(whole / self.1, 6).normalize())
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % limit
    }

    fn pick<'a, T: ?Sized>(&mut self, all: &[&'a T]) -> &'a T {
        all[self.below(all.len())]
    }
}

/// `None` for a sale. The quantity is in units of its day.
struct Trade {
    account: usize,
    asset: usize,
    date: Date,
    quantity: Fraction,
    price: Option<Fraction>,
}

#[derive(Default)]
struct Log {
    /// Day of the price and whether it was reached, of each check since the rule is this one.
    checks: Vec<(Option<Date>, bool)>,
    /// Number of `checks` when it last fired, if the rule was this one.
    told_at: Option<usize>,
    /// Local day and day of the price of each time it fired, whatever its rule was.
    told: Vec<(Date, Option<Date>)>,
}

/// What the user entered.
#[derive(Default)]
struct Model {
    trades: Vec<Trade>,
    prices: [BTreeMap<Date, Fraction>; 2],
    rates: BTreeMap<Date, Fraction>,
    splits: [BTreeMap<Date, Fraction>; 2],
    logs: BTreeMap<AlertId, Log>,
}

/// What an alert looks at, and the day of its price. `None` if it cannot be checked.
type Seen = Option<(Fraction, bool, Option<Date>)>;

impl Model {
    fn splits_between(&self, asset: usize, after: Date, until: Date) -> Fraction {
        let splits = self.splits[asset].iter();
        splits
            .filter(|(day, _)| after < **day && **day <= until)
            .fold(Fraction(1, 1), |all, (_, split)| all.times(*split))
    }

    fn is_split_between(&self, asset: usize, after: Date, until: Date) -> bool {
        let mut days = self.splits[asset].keys();
        days.any(|day| after < *day && *day <= until)
    }

    fn latest(&self, asset: usize, today: Date) -> Option<(Date, Fraction)> {
        let (&day, &price) = self.prices[asset].range(..=today).next_back()?;
        let is_recent = day.saturating_add(7.days()) >= today;
        (is_recent && !self.is_split_between(asset, day, today)).then_some((day, price))
    }

    /// The units held are counted as if every split had happened, but the price is not.
    fn is_split_to_come(&self, asset: usize, today: Date) -> bool {
        self.splits[asset].keys().any(|day| *day > today)
    }

    fn rate(&self, day: Date) -> Option<Fraction> {
        Some(*self.rates.range(..=day).next_back()?.1)
    }

    /// Units held today and what they cost, over all accounts.
    fn held(&self, asset: usize, today: Date) -> (Fraction, Fraction) {
        let mut all = (Fraction::ZERO, Fraction::ZERO);
        for account in 0..2 {
            let (mut units, mut cost) = (Fraction::ZERO, Fraction::ZERO);
            let mut trades: Vec<_> = self.trades.iter().collect();
            trades.retain(|trade| trade.account == account && trade.asset == asset);
            trades.sort_by_key(|trade| (trade.date, trade.price.is_none()));
            for trade in trades.into_iter().filter(|trade| trade.date <= today) {
                // Everything in units of today: a split changes no cost.
                let ratio = self.splits_between(asset, trade.date, today);
                let quantity = trade.quantity.times(ratio);
                if let Some(price) = trade.price {
                    cost = cost.plus(trade.quantity.times(price));
                    units = units.plus(quantity);
                } else {
                    let left = units.plus(quantity.times(Fraction(-1, 1)));
                    cost = cost.times(left.over(units));
                    units = left;
                }
            }
            all = (all.0.plus(units), all.1.plus(cost));
        }
        all
    }

    fn see(&self, rule: &AlertRule, assets: &[Asset; 2], today: Date) -> Seen {
        let index = |id| usize::from(assets[1].id == id);
        let hundred = Fraction(100, 1);
        let change = |new: Fraction, old: Fraction| {
            let ratio = new.over(old).plus(Fraction(-1, 1));
            ratio.times(hundred)
        };
        let threshold = Fraction::of(rule.threshold());
        let below_zero = threshold.times(Fraction(-1, 1));
        let signed = match rule.side() {
            Side::Above => threshold,
            Side::Below => below_zero,
        };
        let (value, limit, day) = match *rule {
            AlertRule::Price {
                asset, threshold, ..
            } => {
                let asset = index(asset);
                let (day, price) = self.latest(asset, today)?;
                let ratio = self.splits_between(asset, threshold.entered_on, today);
                let limit = Fraction::of(threshold.price.get()).over(ratio);
                (price, limit, Some(day))
            }
            AlertRule::DayChange { asset, .. } => {
                let asset = index(asset);
                let (day, price) = self.latest(asset, today)?;
                let (&before, &old) = self.prices[asset].range(..day).next_back()?;
                let is_near = before.saturating_add(7.days()) >= day;
                if !is_near || old.0 == 0 || self.is_split_between(asset, before, day) {
                    return None;
                }
                (change(price, old), signed, Some(day))
            }
            AlertRule::Gain { asset, .. } => {
                let asset = index(asset);
                let (units, cost) = self.held(asset, today);
                let (day, price) = self.latest(asset, today)?;
                if units.0 == 0 || cost.0 == 0 || self.is_split_to_come(asset, today) {
                    return None;
                }
                (change(units.times(price), cost), signed, Some(day))
            }
            AlertRule::Value { currency, .. } => {
                let (mut total, mut is_held) = (Fraction::ZERO, false);
                for (asset, data) in assets.iter().enumerate() {
                    let (units, _) = self.held(asset, today);
                    if units.0 == 0 {
                        continue;
                    }
                    is_held = true;
                    if self.is_split_to_come(asset, today) {
                        return None;
                    }
                    let (_, price) = self.latest(asset, today)?;
                    let mut value = units.times(price);
                    value = match (data.currency, currency) {
                        _ if value.0 == 0 => value,
                        (Currency::Usd, Currency::Eur) => value.over(self.rate(today)?),
                        (Currency::Eur, Currency::Usd) => value.times(self.rate(today)?),
                        _ => value,
                    };
                    total = total.plus(value);
                }
                if !is_held {
                    return None;
                }
                (total, threshold, None)
            }
        };
        let reached = match rule.side() {
            Side::Above => value.at_least(limit),
            Side::Below => limit.at_least(value),
        };
        Some((value, reached, day))
    }

    /// Whether the alert fires in a check.
    fn check(&mut self, alert: &Alert, assets: &[Asset; 2], today: Date) -> bool {
        let seen = self.see(&alert.rule, assets, today);
        let log = self.logs.entry(alert.id).or_default();
        if alert.paused {
            log.checks.clear();
            log.told_at = None;
            return false;
        }
        let Some((_, reached, day)) = seen else {
            return false;
        };
        let is_of_day = matches!(alert.rule, AlertRule::DayChange { .. });
        // Each later check is news if it was false in between, or is about a newer day.
        let known = &log.checks[log.told_at.unwrap_or(0)..];
        let newest = log.checks.iter().map(|check| check.0).max();
        let was_false = known.iter().any(|check| !check.1);
        let came_a_day = is_of_day && {
            let start = log.told_at.unwrap_or(0).max(1);
            let later = log.checks.iter().map(|check| check.0).chain([day]);
            let first = log.checks[..start.min(log.checks.len())].iter();
            let first = first.map(|check| check.0).max();
            first.is_some_and(|first| later.skip(start).any(|day| day > first))
        };
        debug_assert!(newest >= known.iter().map(|check| check.0).max());
        log.checks.push((day, reached));
        let told_today = log.told.last().is_some_and(|told| told.0 == today);
        let told_day = is_of_day && log.told.last().is_some_and(|told| day <= told.1);
        let fires = reached && (was_false || came_a_day) && !told_today && !told_day;
        if fires {
            log.told.push((today, day));
            log.told_at = Some(log.checks.len());
        }
        fires
    }

    fn restart(&mut self, alert: AlertId) {
        let log = self.logs.entry(alert).or_default();
        log.checks.clear();
        log.told_at = None;
    }
}

struct World {
    store: Store,
    accounts: [Account; 2],
    assets: [Asset; 2],
    model: Model,
    random: Random,
    today: Date,
}

impl World {
    fn new(seed: u64) -> Self {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (first, euros) = add_holding(&mut store, Currency::Eur);
        let accounts = [first, account("Second")];
        let assets = [euros, asset("Dollars", Currency::Usd)];
        store.add_account(&accounts[1]).unwrap();
        store.add_asset(&assets[1]).unwrap();
        Self {
            store,
            accounts,
            assets,
            model: Model::default(),
            random: Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            today: "2024-06-07".parse().unwrap(),
        }
    }

    fn enter(&mut self) {
        let (index, day) = (self.random.below(2), self.random.below(10));
        let recent = self
            .today
            .saturating_sub(i32::try_from(day / 3).unwrap().days());
        let text = recent.to_string();
        let asset = self.assets[index].clone();
        match self.random.below(12) {
            0..=5 => {
                let value = self.random.pick(&[
                    "1", "1.5", "2", "2.4", "3", "3.6", "0.9", "1.1", "6", "2.2", "0",
                ]);
                self.store.set_price(&price(&asset, &text, value)).unwrap();
                self.model.prices[index].insert(recent, Fraction::of(value.parse().unwrap()));
            }
            6 => {
                if self.store.delete_price(asset.id, recent).is_ok() {
                    self.model.prices[index].remove(&recent);
                }
            }
            7 => {
                let value = self.random.pick(&["1.2", "1.25", "1.1", "0.9"]);
                self.store.set_exchange_rate(&rate(&text, value)).unwrap();
                let value = Fraction::of(value.parse().unwrap());
                self.model.rates.insert(recent, value);
            }
            8 if day == 0 => {
                let (after, before) = [(2, 1), (1, 3), (3, 2)][self.random.below(3)];
                let entered = split(&asset, &text, after, before);
                if self.store.set_split(&entered).is_ok() {
                    let ratio = Fraction::new(after.into(), before.into());
                    self.model.splits[index].insert(recent, ratio);
                }
            }
            8 => {
                if self.store.delete_split(asset.id, recent).is_ok() {
                    self.model.splits[index].remove(&recent);
                }
            }
            _ if self.model.trades.len() < 9 => self.trade(index, recent),
            _ => {}
        }
    }

    fn trade(&mut self, index: usize, date: Date) {
        let account = self.random.below(2);
        let quantity = self.random.pick(&["1", "2", "3", "0.5", "7"]);
        let value = self.random.pick(&["1", "2", "2.5", "3", "0"]);
        let is_buy = self.random.below(3) > 0;
        let make = if is_buy { buy } else { sell };
        let (from, asset) = (&self.accounts[account], &self.assets[index]);
        let entered = make(from, asset, &date.to_string(), quantity, value);
        if self.store.add_transaction(&entered).is_ok() {
            self.model.trades.push(Trade {
                account,
                asset: index,
                date,
                quantity: Fraction::of(quantity.parse().unwrap()),
                price: is_buy.then(|| Fraction::of(value.parse().unwrap())),
            });
        }
    }

    /// Often one whose threshold is exactly what it looks at now.
    fn rule(&mut self) -> AlertRule {
        let asset = self.assets[self.random.below(2)].clone();
        let side = [Side::Above, Side::Below][self.random.below(2)];
        let today = self.today.to_string();
        let currency = [Currency::Eur, Currency::Usd][self.random.below(2)];
        let kind = self.random.below(4);
        let with = |threshold: &str| match kind {
            0 => price_rule(&asset, side, threshold, &today),
            1 => day_rule(&asset, side, threshold),
            2 => gain_rule(&asset, side, threshold),
            _ => value_rule(side, threshold, currency),
        };
        let other = self.random.pick(&["1", "2", "5", "10", "20", "50"]);
        let seen = self.model.see(&with(other), &self.assets, self.today);
        let exact = seen
            .and_then(|(value, ..)| value.short())
            .map(|value| value.abs())
            .filter(|value| !value.is_zero() && self.random.below(3) > 0);
        with(&exact.map_or(other.to_owned(), |value| value.to_string()))
    }

    fn change_alerts(&mut self) {
        let known = self.store.alerts().unwrap();
        if known.len() < 5 {
            let new = alert(self.rule());
            self.store.add_alert(&new).unwrap();
            return;
        }
        let mut changed = known[self.random.below(known.len())].clone();
        let old = changed.rule;
        match self.random.below(4) {
            0 => changed.rule = self.rule(),
            1 | 2 => changed.paused = !changed.paused,
            _ => {
                self.store.delete_alert(changed.id).unwrap();
                return;
            }
        }
        self.store.update_alert(&changed).unwrap();
        // The same price entered another day can be the same rule: a test of its own says when.
        let recorded = self.store.alert(changed.id).unwrap();
        if recorded.paused || recorded.rule != old {
            self.model.restart(changed.id);
        }
    }

    fn compare(&mut self, context: &str) {
        let statuses = self.store.alert_statuses(self.today).unwrap();
        for status in &statuses {
            let seen = self.model.see(&status.alert.rule, &self.assets, self.today);
            let context = format!("{context} {:?} {seen:?}", status.alert.rule);
            match (&status.reading, seen) {
                (Ok(Reading { value, reached, .. }), Some((expected, is_reached, day))) => {
                    assert_eq!(*reached, is_reached, "{context} {value}");
                    assert_eq!(status.reading.unwrap().price_day, day, "{context}");
                    if let Some(expected) = expected.short() {
                        assert_eq!(value.round_dp(12), expected, "{context}");
                        // What is shown is on the same side as the state.
                        if expected.abs() == status.alert.rule.threshold() && *reached {
                            assert_eq!(*value, expected, "{context}");
                        }
                    }
                }
                (Err(_), None) => {}
                (reading, _) => panic!("{context} {reading:?}"),
            }
        }
        let fired = self.store.check_alerts(self.today).unwrap();
        let fired: Vec<_> = fired.into_iter().map(|fired| fired.alert.id).collect();
        let mut expected = Vec::new();
        for alert in self.store.alerts().unwrap() {
            if self.model.check(&alert, &self.assets, self.today) {
                expected.push(alert.id);
            }
        }
        assert_eq!(fired, expected, "{context}");
    }
}

#[test]
fn alerts_fire_like_the_model_over_random_changes() {
    // More take minutes: worth it in release mode after a change of the rules.
    const SEEDS: u64 = 40;
    let mut fired = 0;
    for seed in 1..=SEEDS {
        let mut world = World::new(seed);
        for step in 0..60 {
            for _ in 0..world.random.below(3) {
                world.enter();
            }
            if world.random.below(4) == 0 {
                world.change_alerts();
            }
            world.compare(&format!("seed {seed}, step {step}:"));
            // Now and then the clock goes back a day.
            world.today = match world.random.below(12) {
                0..=4 => world.today.tomorrow().unwrap(),
                5 => world.today.saturating_add(4.days()),
                6 if step % 7 == 0 => world.today.yesterday().unwrap(),
                _ => world.today,
            };
        }
        fired += world
            .model
            .logs
            .values()
            .map(|log| log.told.len())
            .sum::<usize>();
    }
    assert!(fired > 80, "{fired}");
}

/// `cargo test --release -p portfolio-core --test alerts_model -- --ignored --nocapture`
#[test]
#[ignore = "measures the time"]
#[expect(clippy::print_stdout, reason = "the time is the result")]
fn time_of_a_large_portfolio() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let account = account("Broker");
    store.add_account(&account).unwrap();
    let first: Date = "2014-01-01".parse().unwrap();
    let days = (0..3650).map(|day| first.saturating_add(day.days()).to_string());
    let days: Vec<_> = days.collect();
    let assets: Vec<_> = (0..20)
        .map(|number| asset("Share", [Currency::Eur, Currency::Usd][number % 2]))
        .collect();
    let mut random = Random(7);
    for asset in &assets {
        store.add_asset(asset).unwrap();
        for day in &days {
            let value = (9_000 + random.below(9_000)).to_string();
            store.set_price(&price(asset, day, &value)).unwrap();
        }
    }
    for day in &days {
        let value = format!("1.{}", 1 + random.below(30));
        store.set_exchange_rate(&rate(day, &value)).unwrap();
    }
    for number in 0..10_000 {
        let (asset, day) = (&assets[number % 20], &days[random.below(3000)]);
        let purchase = buy(&account, asset, day, "3", "9000");
        store.add_transaction(&purchase).unwrap();
    }
    let today = days.last().unwrap().parse().unwrap();
    let make: [fn(&Asset) -> AlertRule; 4] = [
        |asset| price_rule(asset, Side::Above, "20000", "2014-01-01"),
        |asset| day_rule(asset, Side::Above, "900"),
        |asset| gain_rule(asset, Side::Above, "900"),
        |_| value_rule(Side::Above, "1", Currency::Eur),
    ];
    for (name, make) in ["price", "day change", "gain", "value"].iter().zip(make) {
        for alert in store.alerts().unwrap() {
            store.delete_alert(alert.id).unwrap();
        }
        for asset in &assets {
            store.add_alert(&alert(make(asset))).unwrap();
        }
        let start = std::time::Instant::now();
        store.check_alerts(today).unwrap();
        let checked = start.elapsed();
        store.alert_statuses(today).unwrap();
        println!(
            "20 on {name}: check {checked:?}, with statuses {:?}",
            start.elapsed()
        );
    }
}
