//! The checks of the risks, computed by hand and against an independent calculation.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "risk/model.rs"]
mod model;
#[path = "common/short.rs"]
mod short;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item};
use portfolio_core::{
    Error, RiskCheck, RiskFinding, RiskGap, RiskReport, RiskSettings, Scope, Store, Unvalued,
    domain::{Account, Amount, Asset, AssetKind, Currency, ItemKind, Sum, Transaction},
    risk_period, yearly_expenses,
};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use short::{buy_back, short_sell};

const DAY: &str = "2024-06-30";

struct World {
    store: Store,
    broker: Account,
    settings: RiskSettings,
}

impl World {
    fn new() -> Self {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let broker = account("Broker");
        store.add_account(&broker).unwrap();
        Self {
            store,
            broker,
            settings: RiskSettings::default(),
        }
    }

    fn asset(&mut self, name: &str, kind: AssetKind, currency: Currency) -> Asset {
        let asset = Asset {
            kind,
            ..asset(name, currency)
        };
        self.store.add_asset(&asset).unwrap();
        asset
    }

    /// One unit of a new asset in euros, bought at its price of today.
    fn hold(&mut self, name: &str, value: &str) -> Asset {
        let asset = self.asset(name, AssetKind::Etf, Currency::Eur);
        self.trade(&buy(&self.broker, &asset, "2024-01-02", "1", value));
        self.store.set_price(&price(&asset, DAY, value)).unwrap();
        asset
    }

    /// The same, sold short.
    fn owe(&mut self, name: &str, cost: &str) -> Asset {
        let asset = self.asset(name, AssetKind::Stock, Currency::Eur);
        self.trade(&short_sell(&self.broker, &asset, "2024-01-02", "1", "50"));
        self.store.set_price(&price(&asset, DAY, cost)).unwrap();
        asset
    }

    fn trade(&mut self, trade: &Transaction) {
        self.store.add_transaction(trade).unwrap();
    }

    fn balance(&mut self, account: &Account, amount: &str) {
        let known = cash(account, "balance", DAY, amount);
        self.store.add_cash(&[known]).unwrap();
    }

    fn limit(&mut self, check: RiskCheck, limit: &str) {
        self.settings.set_limit(check, dec(limit)).unwrap();
    }

    fn expenses(&mut self, monthly: &str) {
        self.settings.monthly_expenses = Some(Sum::new(dec(monthly)).unwrap());
    }

    fn risks(&self, scope: Scope) -> RiskReport {
        let period = risk_period(date(DAY)).unwrap();
        let report = self.store.report(period, Currency::Eur).unwrap();
        report.risks(scope, &self.settings)
    }

    fn finding(&self, check: RiskCheck) -> RiskFinding {
        let findings = self.risks(Scope::Portfolio).findings;
        let checks: Vec<_> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(checks, RiskCheck::ALL);
        let mut findings = findings.into_iter();
        findings.find(|finding| finding.check == check).unwrap()
    }

    /// The measure, where it is and whether the limit is respected, or why there is none.
    fn told(&self, check: RiskCheck) -> String {
        tell(&self.finding(check))
    }
}

fn tell(finding: &RiskFinding) -> String {
    match &finding.outcome {
        None => "off".to_owned(),
        Some(Ok(measure)) => {
            let respected = if measure.is_respected { "yes" } else { "no" };
            format!(
                "{} {:?} {respected}",
                measure.value.normalize(),
                measure.side
            )
        }
        Some(Err(gap)) => format!("{gap:?}"),
    }
}

#[test]
fn the_largest_asset_of_three_is_half() {
    let mut world = World::new();
    world.hold("A", "3000");
    let largest = world.hold("B", "5000");
    let small = world.hold("C", "2000");
    let check = RiskCheck::LargestAsset;
    let found = world.finding(check);
    assert_eq!(tell(&found), "50 Greater no");
    // The one of 30 % is above the limit too, the one of 20 % is not.
    assert_eq!((found.assets[0], found.assets.len()), (largest.id, 2));

    for (limit, expected) in [
        ("50", "50 Equal yes"),
        ("50.00000001", "50 Less yes"),
        ("49.99999999", "50 Greater no"),
    ] {
        world.limit(check, limit);
        assert_eq!(world.told(check), expected, "{limit}");
        assert_eq!(world.finding(check).assets, [largest.id]);
    }

    // Left out of this check, it still is part of the holdings.
    world.settings.excluded.insert(largest.id);
    assert_eq!(world.told(check), "30 Less yes");
    let others = world.risks(Scope::Portfolio).findings;
    let others = others.iter().flat_map(|finding| &finding.assets);
    assert!(!others.copied().any(|asset| asset == small.id));
    for asset in world.store.assets().unwrap() {
        world.settings.excluded.insert(asset.id);
    }
    assert_eq!(world.told(check), "AllExcluded");
}

#[test]
fn rounding_never_moves_a_measure_to_the_other_side() {
    let mut world = World::new();
    world.hold("A", "250.004");
    world.hold("B", "249.996");
    for name in ["C", "D"] {
        world.hold(name, "250");
    }
    // 25.0004 %, which two digits would show as the limit.
    assert_eq!(world.told(RiskCheck::LargestAsset), "25.0004 Greater no");
    world.limit(RiskCheck::LargestAsset, "25.0004");
    assert_eq!(world.told(RiskCheck::LargestAsset), "25.0004 Equal yes");

    // At 3 dollars for a euro, no value is exact, but each of these is a quarter.
    let mut world = World::new();
    world.store.set_exchange_rate(&rate(DAY, "3")).unwrap();
    for name in ["A", "B", "C", "D"] {
        let asset = world.asset(name, AssetKind::Crypto, Currency::Usd);
        let mut purchase = buy(&world.broker, &asset, "2024-01-02", "1", "70");
        purchase.price_currency = Currency::Eur;
        world.trade(&purchase);
        world.store.set_price(&price(&asset, DAY, "100")).unwrap();
    }
    assert_eq!(world.told(RiskCheck::LargestAsset), "25 Equal yes");
    assert_eq!(world.finding(RiskCheck::LargestAsset).assets.len(), 4);
    world.limit(RiskCheck::Crypto, "100");
    assert_eq!(world.told(RiskCheck::Crypto), "100 Equal yes");
}

#[test]
fn counts_the_currencies_and_the_cryptocurrencies() {
    let mut world = World::new();
    world.store.set_exchange_rate(&rate(DAY, "1.25")).unwrap();
    world.hold("Fund", "880");
    let coin = world.asset("Coin", AssetKind::Crypto, Currency::Usd);
    let mut purchase = buy(&world.broker, &coin, "2024-01-02", "1", "70");
    purchase.price_currency = Currency::Eur;
    world.trade(&purchase);
    // 120 euros of 1,000.
    world.store.set_price(&price(&coin, DAY, "150")).unwrap();
    for (check, expected) in [
        (RiskCheck::Crypto, "12 Greater no"),
        (RiskCheck::OtherCurrency, "12 Less yes"),
    ] {
        assert_eq!(world.told(check), expected);
        assert_eq!(world.finding(check).assets, [coin.id]);
    }
    let gone = sell(&world.broker, &coin, "2024-02-02", "1", "80");
    world.trade(&gone);
    assert_eq!(world.told(RiskCheck::Crypto), "0 Less yes");
    assert_eq!(world.told(RiskCheck::OtherCurrency), "0 Less yes");
}

#[test]
fn the_largest_account_never_follows_the_scope() {
    let mut world = World::new();
    world.hold("A", "500");
    let second = account("Second");
    world.store.add_account(&second).unwrap();
    world.balance(&second, "400 EUR");
    let first = world.broker.clone();
    world.balance(&first, "100 EUR");
    // Neither goods nor debts are in an account.
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    add_item(&mut world.store, &home, &[("2024-01-01", "9000")]);
    let check = RiskCheck::LargestAccount;
    for scope in [Scope::Portfolio, Scope::Account(second.id)] {
        let findings = world.risks(scope).findings;
        assert_eq!(tell(&findings[1]), "60 Equal yes");
        assert_eq!(findings[1].accounts, [first.id]);
    }
    world.limit(check, "59.99");
    assert_eq!(world.told(check), "60 Greater no");

    // The others do follow it.
    world.expenses("100");
    let findings = world.risks(Scope::Account(second.id)).findings;
    let told: Vec<_> = findings.iter().map(tell).collect();
    let nothing = "NothingHeld".to_owned();
    assert_eq!([&told[0], &told[2], &told[3], &told[6]], [&nothing; 4]);
    assert_eq!([&told[4], &told[5]], ["NothingInvested", "4 Greater yes"]);
}

#[test]
fn the_reserve_is_a_minimum() {
    let mut world = World::new();
    let check = RiskCheck::Reserve;
    assert_eq!(world.told(check), "NoBalance");
    let broker = world.broker.clone();
    world.balance(&broker, "4500 EUR");
    assert_eq!(world.told(check), "NoExpenses");
    for (expenses, expected) in [
        ("1500", "3 Equal yes"),
        ("1500.01", "2.99998 Less no"),
        ("1499.99", "3.00002 Greater yes"),
        ("4500", "1 Less no"),
    ] {
        world.expenses(expenses);
        assert_eq!(world.told(check), expected, "{expenses}");
    }
    assert_eq!(world.finding(check).accounts, [broker.id]);

    // What is overdrawn elsewhere is taken off, and nothing is left below zero.
    let second = account("Second");
    world.store.add_account(&second).unwrap();
    world.balance(&second, "-1500 EUR");
    world.expenses("1000");
    assert_eq!(world.told(check), "3 Equal yes");
    let third = account("Third");
    world.store.add_account(&third).unwrap();
    world.balance(&third, "-5000 EUR");
    assert_eq!(world.told(check), "0 Less no");
    // Only the cash above zero has a share.
    assert_eq!(world.told(RiskCheck::LargestAccount), "100 Greater no");

    // Known to be empty is something else than not known.
    let mut world = World::new();
    world.balance(&broker_of(&world), "0 EUR");
    world.expenses("1000");
    assert_eq!(world.told(check), "0 Less no");
    assert_eq!(world.told(RiskCheck::LargestAccount), "NothingOwned");
}

fn broker_of(world: &World) -> Account {
    world.broker.clone()
}

#[test]
fn compares_the_fees_with_the_average_capital_of_twelve_months() {
    let mut world = World::new();
    let check = RiskCheck::Fees;
    assert_eq!(world.told(check), "NothingInvested");
    let period = risk_period(date(DAY)).unwrap();
    assert_eq!(period.start(), date("2023-07-01"));

    let asset = world.asset("Fund", AssetKind::Etf, Currency::Eur);
    let fee = |day, amount| Transaction {
        fee: Amount::new(dec(amount)).unwrap(),
        ..buy(&world.broker, &asset, day, "1", "1000")
    };
    // The first fee is one day too old, but its unit is worth 1,000 when the months start.
    let trades = [fee("2023-06-30", "500"), fee("2023-07-01", "20")];
    for trade in &trades {
        world.store.add_transaction(trade).unwrap();
    }
    for day in ["2023-06-30", DAY] {
        world.store.set_price(&price(&asset, day, "1000")).unwrap();
    }
    // 2,000 each day.
    assert_eq!(world.told(check), "1 Equal yes");
    assert_eq!(world.finding(check).assets, [asset.id]);
    world.limit(check, "0.99");
    assert_eq!(world.told(check), "1 Greater no");
    world.limit(check, "1.01");
    assert_eq!(world.told(check), "1 Less yes");
}

#[test]
fn compares_what_is_owed_with_what_is_held() {
    let mut world = World::new();
    let check = RiskCheck::ShortSales;
    assert_eq!(world.told(check), "NothingHeld");
    // 2 units sold and one bought back: each one is 2 today, at 100 euros.
    let (broker, owed) = add_holding(&mut world.store, Currency::Eur);
    for trade in [
        short_sell(&broker, &owed, "2024-01-02", "2", "50"),
        buy_back(&broker, &owed, "2024-01-03", "1", "50"),
    ] {
        world.trade(&trade);
    }
    world
        .store
        .set_split(&split(&owed, "2024-03-01", 2, 1))
        .unwrap();
    world.store.set_price(&price(&owed, DAY, "100")).unwrap();
    let found = world.finding(check);
    assert_eq!(
        (tell(&found), &found.assets),
        ("OnlyShorts".into(), &vec![owed.id])
    );
    assert_eq!(world.told(RiskCheck::LargestAsset), "NothingHeld");
    world.hold("Held", "1000");
    assert_eq!(world.told(check), "20 Equal yes");
    for (limit, expected) in [("19.99", "20 Greater no"), ("20.01", "20 Less yes")] {
        world.limit(check, limit);
        assert_eq!(world.told(check), expected);
    }
    // It can cost more than everything held.
    world.owe("Other", "2300");
    assert_eq!(world.told(check), "250 Greater no");
}

#[test]
fn what_has_no_value_is_named_and_never_fine() {
    let mut world = World::new();
    world.hold("Known", "1000");
    let broker = world.broker.clone();
    world.balance(&broker, "3000 EUR");
    world.expenses("1000");
    // Units owed without a price only hide what is about them, and the fees.
    let owed = world.asset("Owed", AssetKind::Stock, Currency::Eur);
    world.trade(&short_sell(&broker, &owed, "2024-01-02", "1", "50"));
    let short = world.finding(RiskCheck::ShortSales);
    assert_eq!(
        (tell(&short), short.assets),
        ("Incomplete".into(), vec![owed.id])
    );
    let fees = world.finding(RiskCheck::Fees).outcome;
    let Some(Err(RiskGap::Failed(Error::MissingData(missing)))) = fees else {
        panic!("a missing price");
    };
    assert_eq!(missing.len(), 1);
    assert_eq!(world.told(RiskCheck::LargestAsset), "100 Greater no");
    assert_eq!(world.told(RiskCheck::Reserve), "3 Equal yes");

    // Without the value of units held, no share is known.
    let unknown = world.asset("Unknown", AssetKind::Etf, Currency::Eur);
    world.trade(&buy(&broker, &unknown, "2024-01-02", "1", "5"));
    let report = world.risks(Scope::Portfolio);
    let told: Vec<_> = report.findings.iter().map(tell).collect();
    for index in [0, 1, 2, 3, 6] {
        assert_eq!(told[index], "Incomplete");
        assert!(report.findings[index].assets.contains(&unknown.id));
    }
    assert_eq!(told[5], "3 Equal yes");
    let out = Unvalued::Holding(broker.id, unknown.id);
    assert!(report.left_out.iter().any(|left_out| left_out.what == out));

    // Turned off, they ask for nothing.
    for check in RiskCheck::ALL {
        if check != RiskCheck::Reserve {
            world.settings.off.insert(check);
        }
    }
    let report = world.risks(Scope::Portfolio);
    assert!(report.left_out.is_empty() && report.old_prices.is_empty());
    assert_eq!(world.told(RiskCheck::Fees), "off");

    // A price that is too large with the others hides the shares, not the reserve.
    world.settings.off.clear();
    let huge = "79000000000000000000000000000";
    world.store.set_price(&price(&unknown, DAY, huge)).unwrap();
    let second = world.asset("Second", AssetKind::Etf, Currency::Eur);
    world.trade(&buy(&broker, &second, "2024-01-02", "1", "5"));
    world.store.set_price(&price(&second, DAY, huge)).unwrap();
    assert_eq!(world.told(RiskCheck::Crypto), "Failed(Overflow)");
    assert_eq!(world.told(RiskCheck::Reserve), "3 Equal yes");
}

#[test]
fn tells_the_old_prices_it_uses() {
    let mut world = World::new();
    let asset = world.asset("Fund", AssetKind::Etf, Currency::Eur);
    world.trade(&buy(&world.broker, &asset, "2023-01-02", "1", "5"));
    for day in ["2023-01-02", "2024-06-01"] {
        world.store.set_price(&price(&asset, day, "10")).unwrap();
    }
    let report = world.risks(Scope::Portfolio);
    let old = |day| [(asset.id, date(day))].into();
    assert_eq!(report.old_prices, old("2024-06-01"));
    assert_eq!(report.old_opening_prices, old("2023-01-02"));
}

#[test]
fn limits_have_a_range() {
    let mut settings = RiskSettings::default();
    for (check, most) in [
        (RiskCheck::LargestAsset, "100"),
        (RiskCheck::Reserve, "120"),
        (RiskCheck::ShortSales, "1000"),
    ] {
        for limit in ["0", most] {
            settings.set_limit(check, dec(limit)).unwrap();
        }
        let above = dec(most) + dec("0.01");
        for limit in [dec("-0.01"), above] {
            let refused = settings.set_limit(check, limit);
            assert!(matches!(refused, Err(Error::OutOfRange(_))));
        }
        assert_eq!(settings.limit(check), dec(most));
    }
    let limits = RiskCheck::ALL.map(|check| RiskSettings::default().limit(check));
    assert_eq!(
        limits.map(|limit| limit.to_u32().unwrap()),
        [25, 60, 60, 10, 1, 3, 20]
    );
}

#[test]
fn a_year_has_twelve_months_of_expenses() {
    let yearly = |text| yearly_expenses(Sum::new(dec(text)).unwrap());
    assert_eq!(yearly("1500.55").unwrap().get(), dec("18006.6"));
    let huge = "79228162514264337593543950335";
    assert!(matches!(yearly(huge), Err(Error::Overflow)));
}

/// A generator that always gives the same numbers.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % end
    }
}

/// Whole cents in euros: the shares are compared with fractions of integers, without any division.
#[test]
fn random_portfolios_agree_with_fractions() {
    let mut numbers = Numbers(7);
    for round in 0..150 {
        let mut world = World::new();
        let second = account("Second");
        world.store.add_account(&second).unwrap();
        let accounts = [world.broker.clone(), second];
        let mut held = Vec::new();
        let (mut owed, mut cash) = (0, [0_i128; 2]);
        for number in 0..=numbers.below(5) {
            let (place, value) = (numbers.below(2) as usize, numbers.below(9000) + 1);
            let kind = [AssetKind::Crypto, AssetKind::Stock][numbers.below(2) as usize];
            let asset = world.asset(&format!("Asset {number}"), kind, Currency::Eur);
            let is_short = numbers.below(4) == 0;
            let trade = if is_short { short_sell } else { buy };
            let shown = Decimal::new(value as i64, 2).to_string();
            world.trade(&trade(&accounts[place], &asset, "2024-01-02", "1", "9"));
            world.store.set_price(&price(&asset, DAY, &shown)).unwrap();
            if is_short {
                owed += i128::from(value);
            } else {
                held.push((place, i128::from(value), kind));
            }
        }
        for (place, account) in accounts.iter().enumerate() {
            let amount = numbers.below(9000) as i64 - 2000;
            cash[place] = amount.into();
            world.balance(account, &format!("{} EUR", Decimal::new(amount, 2)));
        }
        let limits = RiskCheck::ALL.map(|check| {
            let limit = numbers.below(100);
            world.limit(check, &limit.to_string());
            i128::from(limit)
        });
        let expenses = numbers.below(3000) + 1;
        world.expenses(&Decimal::new(expenses as i64, 2).to_string());

        let sum = |is_in: &dyn Fn(&(usize, i128, AssetKind)) -> bool| -> i128 {
            held.iter().filter(|one| is_in(one)).map(|one| one.1).sum()
        };
        let total = sum(&|_| true);
        let largest = held.iter().map(|one| one.1).max().unwrap_or(0);
        let of_account = |place: usize| sum(&|one| one.0 == place) + cash[place].max(0);
        let (first, other) = (of_account(0), of_account(1));
        // Each measure as a fraction.
        let expected = [
            Some((100 * largest, total)),
            Some((100 * first.max(other), first + other)),
            Some((0, total)),
            Some((100 * sum(&|one| one.2 == AssetKind::Crypto), total)),
            None,
            Some(((cash[0] + cash[1]).max(0), expenses.into())),
            Some((100 * owed, total)),
        ];
        let findings = world.risks(Scope::Portfolio).findings;
        for ((finding, fraction), limit) in findings.iter().zip(expected).zip(limits) {
            let Some((above, below)) = fraction else {
                continue;
            };
            let told = tell(finding);
            let context = format!("{round} {:?} {told} {above}/{below}", finding.check);
            let Some(Ok(measure)) = &finding.outcome else {
                assert_eq!(below, 0, "{context}");
                continue;
            };
            assert_eq!(measure.side, above.cmp(&(limit * below)), "{context}");
            let exact = above.to_f64().unwrap() / below.to_f64().unwrap();
            let difference = measure.value.to_f64().unwrap() - exact;
            assert!(difference.abs() < 0.00501, "{context}");
        }
    }
}
