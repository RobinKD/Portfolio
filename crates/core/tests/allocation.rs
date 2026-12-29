//! What the portfolio is made of, computed by hand.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/short.rs"]
mod short;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item};
use jiff::ToSpan;
use portfolio_core::{
    Allocation, Base, Error, GroupKey, Grouping, Period, Report, Scope, Store, Tag, TagId, TagName,
    TagTarget, Unvalued,
    domain::{Account, Asset, AssetKind, Currency, ItemKind, Transaction, TransactionId},
};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

const DAY: &str = "2024-06-30";

struct World {
    store: Store,
    broker: Account,
    share: Asset,
}

/// 600 euros of a fund, 400 dollars of a share at 1.25 dollars for a euro, and 80 euros of cash.
fn world() -> World {
    let mut store = Store::open_in_memory(clock()).unwrap();
    store
        .set_exchange_rate(&rate("2024-01-01", "1.25"))
        .unwrap();
    let (broker, fund) = add_holding(&mut store, Currency::Eur);
    let share = Asset {
        kind: AssetKind::Stock,
        ..asset("Motors", Currency::Usd)
    };
    store.add_asset(&share).unwrap();
    for (asset, quantity, paid, now) in [(&fund, "6", "80", "100"), (&share, "2", "250", "100")] {
        let purchase = buy(&broker, asset, "2024-01-02", quantity, paid);
        store.add_transaction(&purchase).unwrap();
        store.set_price(&price(asset, DAY, now)).unwrap();
    }
    // The 2 shares are now 4, and the price is that of one of them.
    store.set_split(&split(&share, "2024-03-01", 2, 1)).unwrap();
    let known = cash(&broker, "balance", DAY, "80 EUR");
    store.add_cash(&[known]).unwrap();
    World {
        store,
        broker,
        share,
    }
}

impl World {
    fn report(&self) -> Report {
        let period = Period::new(date("2024-01-01"), date(DAY)).unwrap();
        self.store.report(period, Currency::Eur).unwrap()
    }

    fn allocation(&self, base: Base) -> Allocation {
        let report = self.report();
        let found = report.allocation(Scope::Portfolio, base).unwrap();
        // Nothing in these tests is endless: the sums are exact.
        if found.left_out.is_empty() {
            let expected = match base {
                Base::Holdings => report.performance(Scope::Portfolio).unwrap().market_value,
                Base::NetWorth => report.net_worth(Scope::Portfolio).unwrap().unwrap().total,
                Base::HoldingsAndCash | Base::Cash => {
                    unreachable!("the overview has no such total")
                }
            };
            assert_eq!(found.overall, expected);
        }
        found
    }
}

/// Value, share and return of each group.
fn groups(found: &Allocation, by: Grouping) -> Vec<String> {
    let groups = found.groups(by).unwrap().into_iter().map(|group| {
        let show = |number: Option<Decimal>| {
            number.map_or("-".to_owned(), |n| n.round_dp(2).normalize().to_string())
        };
        let key = format!("{:?}", group.key);
        format!(
            "{} {} {} {}",
            key.split('(').next().unwrap(),
            show(Some(group.value)),
            show(group.share),
            show(group.unrealised_percent()),
        )
    });
    groups.collect()
}

#[test]
fn counts_the_holdings_or_everything() {
    let world = world();
    let holdings = world.allocation(Base::Holdings);
    assert_eq!(holdings.total, dec("920"));
    let two = |key: &str| {
        vec![
            format!("{key} 600 65.22 25"),
            format!("{key} 320 34.78 -20"),
        ]
    };
    assert_eq!(groups(&holdings, Grouping::Asset), two("Asset"));
    assert_eq!(groups(&holdings, Grouping::Kind), two("Kind"));
    assert_eq!(groups(&holdings, Grouping::Currency), two("Currency"));
    // 920 for what cost 480 and 400.
    let one = ["Account 920 100 4.55"];
    assert_eq!(groups(&holdings, Grouping::Account), one);

    let worth = world.allocation(Base::NetWorth);
    let three = ["Asset 600 60 25", "Asset 320 32 -20", "Cash 80 8 -"];
    assert_eq!(groups(&worth, Grouping::Asset), three);
    // What includes cash has no return.
    let two = ["Currency 680 68 -", "Currency 320 32 -20"];
    assert_eq!(groups(&worth, Grouping::Currency), two);
}

#[test]
fn keeps_apart_what_is_below_zero() {
    let mut world = world();
    let store = &mut world.store;
    let owed = asset("Airlines", Currency::Usd);
    store.add_asset(&owed).unwrap();
    // The one still owed was sold for 125 dollars, 100 euros, and now costs 160 dollars, 128 euros.
    let sale = short_sell(&world.broker, &owed, "2024-02-01", "2", "125");
    let part = buy_back(&world.broker, &owed, "2024-02-02", "1", "125");
    for trade in [sale, part] {
        store.add_transaction(&trade).unwrap();
    }
    store.set_price(&price(&owed, DAY, "160")).unwrap();
    let second = account("Second");
    store.add_account(&second).unwrap();
    let debit = cash(&second, "balance", DAY, "-30 EUR");
    store.add_cash(&[debit]).unwrap();
    for (name, kind, amount) in [
        ("Home", ItemKind::RealEstate, "1000"),
        ("Sold car", ItemKind::Vehicle, "0"),
        ("Loan", ItemKind::Mortgage, "700"),
    ] {
        let item = item(name, kind, Currency::Eur);
        add_item(store, &item, &[("2024-01-01", amount)]);
    }

    let holdings = world.allocation(Base::Holdings);
    assert_eq!((holdings.total, holdings.overall), (dec("920"), dec("892")));
    let [position] = &holdings.apart.shorts[..] else {
        panic!("one short position");
    };
    let figures = (position.gain, position.buy_back_cost);
    assert_eq!(figures, (dec("-28"), dec("128")));
    assert_eq!(holdings.apart.debts, dec("0"));

    let worth = world.allocation(Base::NetWorth);
    assert_eq!(worth.total, dec("2000"));
    let apart = &worth.apart;
    assert_eq!(
        (apart.debts, apart.negative_cash),
        (dec("-700"), dec("-30"))
    );
    assert_eq!(worth.overall, dec("1242"));
    let accounts = ["Items 1000 50 -", "Account 1000 50 -"];
    let mut found = groups(&worth, Grouping::Account);
    found.sort();
    found.reverse();
    assert_eq!(found, accounts);
    assert_eq!(groups(&worth, Grouping::Kind)[0], "Items 1000 50 -");
}

#[test]
fn leaves_out_only_what_has_no_value() {
    let mut world = world();
    let store = &mut world.store;
    let (unknown, oversold) = (asset("A", Currency::Eur), asset("B", Currency::Eur));
    for asset in [&unknown, &oversold] {
        store.add_asset(asset).unwrap();
    }
    let purchase = buy(&world.broker, &unknown, "2024-01-02", "1", "5");
    store.add_transaction(&purchase).unwrap();
    // Without a rate in 2023, only the return since this purchase is unknown.
    let early = buy(&world.broker, &world.share, "2023-01-02", "0.5", "250");
    store.add_transaction(&early).unwrap();

    let found = world.allocation(Base::NetWorth);
    let [left] = &found.left_out[..] else {
        panic!("one asset");
    };
    assert_eq!(left.what, Unvalued::Holding(world.broker.id, unknown.id));
    assert!(matches!(&left.error, Error::MissingData(missing) if missing.len() == 1));
    let three = ["Asset 600 55.56 25", "Asset 400 37.04 -", "Cash 80 7.41 -"];
    assert_eq!(groups(&found, Grouping::Asset), three);
}

/// A purchase of which one number was mistyped.
fn absurd(world: &mut World, asset: &Asset, day: &str, quantity: &str, paid: &str) {
    let purchase = buy(&world.broker, asset, day, quantity, paid);
    world.store.add_transaction(&purchase).unwrap();
}

#[test]
fn a_cost_too_large_only_hides_the_return() {
    let mut world = world();
    let (one, two) = (asset("A", Currency::Eur), asset("B", Currency::Eur));
    // Each cost of the first is possible, but not their sum. That of the second is not.
    let huge = "50000000000000000000000000000";
    for asset in [&one, &two] {
        world.store.add_asset(asset).unwrap();
        world.store.set_price(&price(asset, DAY, "40")).unwrap();
    }
    absurd(&mut world, &one, "2024-01-02", "1", huge);
    absurd(&mut world, &two, "2024-01-02", "2", huge);

    let report = world.report();
    let found = report.allocation(Scope::Portfolio, Base::NetWorth).unwrap();
    assert!(found.left_out.is_empty());
    let worth = report.net_worth(Scope::Portfolio).unwrap().unwrap();
    assert_eq!((found.overall, worth.total), (dec("1120"), dec("1120")));
    let second = "Asset 80 7.14 -".to_owned();
    assert!(groups(&found, Grouping::Asset).contains(&second));

    let mut world = self::world();
    let (one, two) = (asset("A", Currency::Eur), asset("B", Currency::Eur));
    for asset in [&one, &two] {
        world.store.add_asset(asset).unwrap();
        world.store.set_price(&price(asset, DAY, "40")).unwrap();
        absurd(&mut world, asset, "2024-01-02", "1", huge);
    }
    let found = world.report();
    let found = found.allocation(Scope::Portfolio, Base::Holdings).unwrap();
    assert_eq!(groups(&found, Grouping::Account), ["Account 1000 100 -"]);
}

#[test]
fn tells_every_old_rate_it_uses() {
    let mut world = world();
    let used = world.allocation(Base::Holdings).old_rates;
    // That of the purchase in dollars is recent. The one of the last day is not.
    assert_eq!(used.keys().collect::<Vec<_>>(), [&date(DAY)]);

    // Everything is in euros now but the money of a short sale, which only the net worth converts.
    for purchase in world.store.transactions(Scope::Portfolio).unwrap() {
        world.store.delete_transaction(purchase.id).unwrap();
    }
    let owed = asset("Airlines", Currency::Eur);
    world.store.add_asset(&owed).unwrap();
    world.store.set_price(&price(&owed, DAY, "90")).unwrap();
    let mut sale = short_sell(&world.broker, &owed, "2024-01-02", "1", "125");
    sale.price_currency = Currency::Usd;
    world.store.add_transaction(&sale).unwrap();
    assert!(world.allocation(Base::Holdings).old_rates.is_empty());
    let worth = world.report().net_worth(Scope::Portfolio).unwrap();
    let found = world.allocation(Base::NetWorth);
    assert_eq!(found.old_rates, worth.unwrap().old_rates);
    assert_eq!(found.old_rates.len(), 1);

    // The return of units held needs the rate of their purchase.
    let bought = asset("Trains", Currency::Eur);
    world.store.add_asset(&bought).unwrap();
    world.store.set_price(&price(&bought, DAY, "90")).unwrap();
    let mut purchase = buy(&world.broker, &bought, "2024-03-01", "1", "100");
    purchase.price_currency = Currency::Usd;
    world.store.add_transaction(&purchase).unwrap();
    let used = world.allocation(Base::Holdings).old_rates;
    assert_eq!(used.keys().collect::<Vec<_>>(), [&date("2024-03-01")]);
}

#[test]
fn has_no_shares_without_any_value() {
    let mut world = world();
    let store = &mut world.store;
    for purchase in store.transactions(Scope::Portfolio).unwrap() {
        store.delete_transaction(purchase.id).unwrap();
    }
    let found = world.allocation(Base::Holdings);
    assert!(found.groups(Grouping::Asset).unwrap().is_empty());
    assert!(found.merged(&[]).unwrap().is_none());

    let free = asset("Worthless", Currency::Eur);
    world.store.add_asset(&free).unwrap();
    let purchase = buy(&world.broker, &free, "2024-01-02", "1", "5");
    world.store.add_transaction(&purchase).unwrap();
    world.store.set_price(&price(&free, DAY, "0")).unwrap();
    let found = world.allocation(Base::Holdings);
    assert_eq!(groups(&found, Grouping::Asset), ["Asset 0 - -100"]);

    let gone = sell(&world.broker, &free, "2024-02-02", "1", "5");
    world.store.add_transaction(&gone).unwrap();
    let found = world.allocation(Base::Holdings);
    assert_eq!(groups(&found, Grouping::Asset), [""; 0]);
}

#[test]
fn many_holdings_and_transactions_add_up() {
    let mut world = world();
    let store = &mut world.store;
    let mut purchases = Vec::new();
    for number in 1..=200 {
        let asset = asset(&format!("Asset {number}"), Currency::Eur);
        store.add_asset(&asset).unwrap();
        store
            .set_price(&price(&asset, DAY, &number.to_string()))
            .unwrap();
        purchases.push(buy(&world.broker, &asset, "2024-01-02", "1", "10"));
    }
    for purchase in &purchases {
        for day in 1..=50 {
            let again = Transaction {
                id: TransactionId::random(),
                date: date("2024-01-02") + day.days(),
                ..purchase.clone()
            };
            store.add_transaction(&again).unwrap();
        }
    }
    let report = world.report();
    let found = report.allocation(Scope::Portfolio, Base::Holdings).unwrap();
    // 50 units of each, at 1 to 200 euros, then the first two holdings.
    assert_eq!(found.total, dec("1005920"));
    let groups = found.groups(Grouping::Asset).unwrap();
    assert_eq!(groups.len(), 202);
    assert!(groups.is_sorted_by(|a, b| a.value >= b.value));
    let others = found.merged(&groups[10..]).unwrap().unwrap();
    let first: Decimal = groups[..10].iter().map(|group| group.value).sum();
    assert_eq!(first + others.value, found.total);
    let shares = groups[..10].iter().map(|group| group.share.unwrap());
    let sum = shares.sum::<Decimal>() + others.share.unwrap();
    assert_eq!(sum.round_dp(20), dec("100"));
    assert_eq!(others.assets.len(), 192);
}

#[test]
fn an_asset_counts_whole_in_each_of_its_tags() {
    let mut world = world();
    let fund = world
        .store
        .assets()
        .unwrap()
        .into_iter()
        .find(|it| it.id != world.share.id);
    let tags = ["Risk", "World", "Unused"].map(|name| {
        let (id, name) = (TagId::random(), TagName::new(name).unwrap());
        world.store.add_tag(&Tag { id, name }).unwrap();
        id
    });
    let of_fund = TagTarget::Asset(fund.unwrap().id);
    world.store.set_tags(of_fund, &tags[..2]).unwrap();
    let found = |world: &World, base| -> Vec<_> {
        let tags = world.store.tags_by_record().unwrap().assets;
        let groups = world
            .allocation(base)
            .groups_by_tag(&tags)
            .unwrap()
            .into_iter();
        let mut found: Vec<_> = groups
            .map(|group| (group.key, group.value, group.share.unwrap().round_dp(2)))
            .collect();
        found.sort_unstable();
        found
    };
    let mut expected = vec![
        (GroupKey::Tag(tags[0]), dec("600"), dec("65.22")),
        (GroupKey::Tag(tags[1]), dec("600"), dec("65.22")),
        (GroupKey::Untagged, dec("320"), dec("34.78")),
    ];
    expected.sort_unstable();
    assert_eq!(found(&world, Base::Holdings), expected);
    // Cash has no tag, and is no asset without one.
    let worth = found(&world, Base::NetWorth);
    assert!(
        worth.contains(&(GroupKey::Cash, dec("80"), dec("8"))),
        "{worth:?}"
    );
    assert!(
        worth.contains(&(GroupKey::Untagged, dec("320"), dec("32"))),
        "{worth:?}"
    );
}
