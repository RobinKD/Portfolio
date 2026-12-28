//! Changes that later sales block, saved together with these sales.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/short.rs"]
mod short;

use std::collections::{BTreeMap, BTreeSet};

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    BlockedSale, Edit, Error, NewQuantity, Period, Scope, Store,
    domain::{Account, Amount, Asset, Currency, Quantity, Split, Transaction, TransactionId},
};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use short::{buy_back, short_sell};

const FIRST_DAY: Date = Date::constant(2024, 1, 1);

#[cfg(test)]
fn sized(transaction: &Transaction, quantity: &str) -> Transaction {
    Transaction {
        quantity: Quantity::new(dec(quantity)).unwrap(),
        ..transaction.clone()
    }
}

#[cfg(test)]
fn store_of(transactions: &[&Transaction], account: &Account, asset: &Asset) -> Store {
    let mut store = Store::open_in_memory(clock()).unwrap();
    store.add_account(account).unwrap();
    store.add_asset(asset).unwrap();
    for transaction in transactions {
        store.add_transaction(transaction).unwrap();
    }
    store
}

/// The most that each sale can sell, as the user reads it.
#[cfg(test)]
fn proposed(store: &Store, edit: Edit<'_>) -> Vec<(Date, String)> {
    let blockers = store.blockers(edit, &[]).unwrap();
    assert_eq!(blockers.own, None);
    let read = |BlockedSale { sale, held }: &BlockedSale| (sale.date, held.normalize().to_string());
    blockers.sales.iter().map(read).collect()
}

fn accepted(sales: &[BlockedSale]) -> Vec<NewQuantity> {
    let quantity = |sale: &BlockedSale| (sale.sale.id, Quantity::new(sale.held).ok());
    sales.iter().map(quantity).collect()
}

/// Saves the change with what is proposed.
#[cfg(test)]
fn accept(store: &mut Store, edit: Edit<'_>) {
    let shown = store.blockers(edit, &[]).unwrap().sales;
    store
        .edit_with_sales(edit, &shown, &accepted(&shown))
        .unwrap();
}

#[test]
fn a_smaller_purchase_makes_its_sale_smaller() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "200", "10");
    let mut sale = sell(&account, &asset, "2024-03-01", "200", "12.5");
    sale.fee = Amount::new(dec("4.90")).unwrap();
    sale.note = Some("All".to_owned());
    let mut store = store_of(&[&purchase, &sale], &account, &asset);
    let smaller = sized(&purchase, "20");
    let edit = Edit::Update(&smaller);

    let expected = [(date("2024-03-01"), "20".to_owned())];
    assert_eq!(proposed(&store, edit), expected);
    // Asking changes nothing, and the change alone stays refused.
    let refused = store.update_transaction(&smaller);
    assert!(matches!(refused, Err(Error::Oversell { .. })));
    let before = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(before, [purchase, sale.clone()]);

    accept(&mut store, edit);
    // Its price, fee, date and note stay.
    let after = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(after, [smaller, sized(&sale, "20")]);
}

#[test]
fn results_follow_the_chosen_quantities() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Usd));
    let purchase = buy(&account, &asset, "2024-01-10", "200", "10");
    let first = sell(&account, &asset, "2024-02-01", "5", "12.5");
    let second = sell(&account, &asset, "2024-03-01", "195", "12.5");
    let mut store = store_of(&[&purchase, &first, &second], &account, &asset);
    store
        .set_exchange_rate(&rate("2024-01-10", "1.25"))
        .unwrap();
    store.set_price(&price(&asset, "2024-06-28", "12")).unwrap();
    let smaller = sized(&purchase, "20");
    let edit = Edit::Update(&smaller);
    let shown = store.blockers(edit, &[]).unwrap().sales;
    assert_eq!(shown[0].held, dec("15"));
    let ten = [(second.id, Quantity::new(dec("10")).ok())];
    store.edit_with_sales(edit, &shown, &ten).unwrap();
    let year = Period::new(date("2024-01-01"), date("2024-06-28")).unwrap();
    let results = store
        .performance(Scope::Asset(asset.id), year, Currency::Eur)
        .unwrap();
    // Bought at 8 euros: 15 sold at 10, and 5 left at 9.60.
    assert_eq!(results.quantity, Some(dec("5")));
    assert_eq!(results.realised_gain, dec("30"));
    assert_eq!(results.net_gain, dec("38"));
}

#[test]
fn the_first_sale_of_a_day_comes_first() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let [mut a, mut b] = ["4", "6"].map(|units| sell(&account, &asset, "2024-03-01", units, "10"));
    // Whatever the order of their identifiers.
    for (times, expected) in [
        (["09:00", "15:00"], vec![(b.id, "1")]),
        (["15:00", "09:00"], vec![(a.id, "0"), (b.id, "5")]),
    ] {
        [a.time, b.time] = times.map(|time| Some(time.parse().unwrap()));
        let mut store = store_of(&[&purchase, &a, &b], &account, &asset);
        let smaller = sized(&purchase, "5");
        let edit = Edit::Update(&smaller);
        let shown = store.blockers(edit, &[]).unwrap().sales;
        let held: BTreeMap<_, _> = shown.iter().map(|sale| (sale.sale.id, sale.held)).collect();
        let expected = expected.into_iter().map(|(id, held)| (id, dec(held)));
        assert_eq!(held, expected.collect());
        accept(&mut store, edit);
    }
}

#[test]
fn earlier_sales_stay_as_long_as_possible() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let sales = [
        sell(&account, &asset, "2024-02-01", "3", "10"),
        sell(&account, &asset, "2024-03-01", "4", "10"),
        sell(&account, &asset, "2024-04-01", "3", "10"),
        sell(&account, &asset, "2024-06-01", "5", "10"),
    ];
    let later = buy(&account, &asset, "2024-05-01", "5", "10");
    let [first, second, third, last] = &sales;
    let all = [&purchase, first, second, third, &later, last];
    let mut store = store_of(&all, &account, &asset);
    // 5 units: 3 are sold, 2 are left for the second sale and none for the third. The last one
    // sells what was bought later.
    let smaller = sized(&purchase, "5");
    let edit = Edit::Update(&smaller);
    let expected = [(second.date, "2".to_owned()), (third.date, "0".to_owned())];
    assert_eq!(proposed(&store, edit), expected);

    // Another choice: with 1 unit less in March, 1 is left in April.
    let own = [(second.id, Quantity::new(dec("1")).ok())];
    let blockers = store.blockers(edit, &own).unwrap();
    assert_eq!(blockers.sales.len(), 1);
    assert_eq!(blockers.sales[0].held, dec("1"));
    let shown = store.blockers(edit, &[]).unwrap().sales;
    // Not all of it is enough.
    let refused = store.edit_with_sales(edit, &shown, &own);
    assert!(matches!(refused, Err(Error::Oversell { date, .. }) if date == third.date));
    assert_eq!(store.transaction(purchase.id).unwrap(), purchase);
    assert_eq!(store.transaction(second.id).unwrap(), *second);

    accept(&mut store, edit);
    let after = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(
        after,
        [
            smaller,
            first.clone(),
            sized(second, "2"),
            later,
            last.clone()
        ]
    );
}

#[test]
fn splits_are_counted() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let mut store = store_of(&[&purchase], &account, &asset);
    store.set_split(&split(&asset, "2024-02-01", 4, 1)).unwrap();
    let sale = sell(&account, &asset, "2024-03-01", "40", "3");
    store.add_transaction(&sale).unwrap();
    let day = |held: &str| [(sale.date, held.to_owned())];
    // 2.5 units become 10.
    let smaller = sized(&purchase, "2.5");
    assert_eq!(proposed(&store, Edit::Update(&smaller)), day("10"));
    // After the split instead of before it.
    let moved = Transaction {
        date: date("2024-02-20"),
        ..purchase.clone()
    };
    assert_eq!(proposed(&store, Edit::Update(&moved)), day("10"));
    // The split itself: deleted, smaller, and after the sale.
    let february = date("2024-02-01");
    let gone = Edit::DeleteSplit(asset.id, february);
    assert_eq!(proposed(&store, gone), day("10"));
    let smaller = split(&asset, "2024-02-01", 3, 1);
    assert_eq!(proposed(&store, Edit::SetSplit(&smaller)), day("30"));
    let after = split(&asset, "2024-03-02", 4, 1);
    let edit = Edit::UpdateSplit(february, &after);
    assert_eq!(proposed(&store, edit), day("10"));
    // An endless fraction: everything is sold, down to the last decimal.
    let third = split(&asset, "2024-02-01", 1, 3);
    let edit = Edit::SetSplit(&third);
    assert_eq!(
        proposed(&store, edit),
        day("3.3333333333333333333333333333")
    );
    accept(&mut store, edit);
    let held = store.held_quantity(account.id, asset.id, sale.date);
    assert_eq!(held.unwrap(), dec("0"));
}

#[test]
fn a_moved_purchase_blocks_only_where_it_was() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (first, share) = add_holding(&mut store, Currency::Eur);
    let (second, fund) = (account("Second"), asset("Fund", Currency::Usd));
    store.add_account(&second).unwrap();
    store.add_asset(&fund).unwrap();
    let purchase = buy(&first, &share, "2024-01-10", "10", "10");
    let sale = sell(&first, &share, "2024-03-01", "6", "10");
    let others = [
        buy(&second, &share, "2024-01-10", "6", "10"),
        sell(&second, &share, "2024-03-01", "6", "10"),
        buy(&first, &fund, "2024-01-10", "6", "10"),
        sell(&first, &fund, "2024-03-01", "6", "10"),
    ];
    for transaction in [&purchase, &sale].into_iter().chain(&others) {
        store.add_transaction(transaction).unwrap();
    }
    let to_account = Transaction {
        account: second.id,
        ..purchase.clone()
    };
    let to_asset = Transaction {
        asset: fund.id,
        ..purchase.clone()
    };
    for moved in [&to_account, &to_asset] {
        let blockers = store.blockers(Edit::Update(moved), &[]).unwrap();
        let expected = BlockedSale {
            sale: sale.clone(),
            held: dec("0"),
        };
        assert_eq!(blockers.sales, [expected]);
    }
    accept(&mut store, Edit::Update(&to_account));
    assert!(matches!(
        store.transaction(sale.id),
        Err(Error::NotFound(_))
    ));
    assert_eq!(store.transactions(Scope::Portfolio).unwrap().len(), 5);
}

#[test]
fn a_moved_sale_can_block_where_it_goes() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (first, share) = add_holding(&mut store, Currency::Eur);
    let second = account("Second");
    store.add_account(&second).unwrap();
    let sale = sell(&first, &share, "2024-02-01", "6", "10");
    let later = sell(&second, &share, "2024-03-01", "6", "10");
    for transaction in [
        &buy(&first, &share, "2024-01-10", "6", "10"),
        &buy(&second, &share, "2024-01-10", "8", "10"),
        &sale,
        &later,
    ] {
        store.add_transaction(transaction).unwrap();
    }
    let moved = Transaction {
        account: second.id,
        ..sale
    };
    let expected = [(later.date, "2".to_owned())];
    assert_eq!(proposed(&store, Edit::Update(&moved)), expected);
}

#[test]
fn a_deleted_purchase_deletes_the_sale_it_covered() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let sale = sell(&account, &asset, "2024-03-01", "10", "10");
    let mut store = store_of(&[&purchase, &sale], &account, &asset);
    let edit = Edit::Delete(purchase.id);
    assert_eq!(proposed(&store, edit), [(sale.date, "0".to_owned())]);
    accept(&mut store, edit);
    assert!(store.transactions(Scope::Portfolio).unwrap().is_empty());
}

#[test]
fn a_purchase_moved_after_a_sale_blocks_it() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let first = sell(&account, &asset, "2024-03-01", "4", "10");
    let second = sell(&account, &asset, "2024-05-01", "6", "10");
    let store = store_of(&[&purchase, &first, &second], &account, &asset);
    let moved = Transaction {
        date: date("2024-04-01"),
        ..purchase
    };
    let expected = [(first.date, "0".to_owned())];
    assert_eq!(proposed(&store, Edit::Update(&moved)), expected);
}

#[test]
fn a_sale_of_more_than_held_says_what_is_held() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let first = sell(&account, &asset, "2024-03-01", "2", "10");
    let sale = sell(&account, &asset, "2024-03-01", "3", "10");
    let last = sell(&account, &asset, "2024-05-01", "5", "10");
    let all = [&purchase, &first, &sale, &last];
    let store = store_of(&all, &account, &asset);
    // The other sale of that day comes first. The last one is left out until this one is right.
    let larger = sized(&sale, "9");
    let blockers = store.blockers(Edit::Update(&larger), &[]).unwrap();
    assert_eq!(blockers.own, Some(dec("8")));
    assert!(blockers.sales.is_empty());
    // All that is held on that day: nothing is left for the last one.
    let larger = sized(&sale, "8");
    let expected = [(last.date, "0".to_owned())];
    assert_eq!(proposed(&store, Edit::Update(&larger)), expected);
    // A new one, before the purchase.
    let new = sell(&account, &asset, "2024-01-01", "1", "10");
    let blockers = store.blockers(Edit::Add(&new), &[]).unwrap();
    assert_eq!(blockers.own, Some(dec("0")));
}

#[test]
fn what_was_not_shown_is_not_changed() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-01-10", "10", "10");
    let sale = sell(&account, &asset, "2024-03-01", "10", "10");
    store.add_transaction(&purchase).unwrap();
    store.add_transaction(&sale).unwrap();
    let smaller = sized(&purchase, "4");
    let edit = Edit::Update(&smaller);
    let mut outdated = |shown: &[BlockedSale]| {
        let result = store.edit_with_sales(edit, shown, &accepted(shown));
        assert!(matches!(result, Err(Error::Outdated)), "{result:?}");
        assert_eq!(store.transaction(purchase.id).unwrap(), purchase);
        store.blockers(edit, &[]).unwrap().sales
    };
    let shown = outdated(&[]);
    // Another process changes each of these after it was shown.
    let mut other = Store::open(&path, clock()).unwrap();
    let priced = Transaction {
        unit_price: Amount::new(dec("11")).unwrap(),
        ..sale.clone()
    };
    other.update_transaction(&priced).unwrap();
    let shown = outdated(&shown);
    let early = buy(&account, &asset, "2024-02-01", "1", "10");
    other.add_transaction(&early).unwrap();
    let shown = outdated(&shown);
    assert_eq!(shown[0].held, dec("5"));
    let second = sell(&account, &asset, "2024-04-01", "1", "10");
    other.add_transaction(&second).unwrap();
    let shown = outdated(&shown);
    assert_eq!(shown.len(), 2);
    // A sale that was not shown, or is gone when the user asks again.
    let unknown = [(purchase.id, None)];
    let result = store.edit_with_sales(edit, &shown, &unknown);
    assert!(matches!(result, Err(Error::Outdated)));
    other.delete_transaction(second.id).unwrap();
    let result = store.blockers(edit, &accepted(&shown));
    assert!(matches!(result, Err(Error::Outdated)));
    accept(&mut store, edit);
    let after = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(after, [smaller, early, sized(&priced, "5")]);
}

/// An endless fraction ends after 28 digits, and the count below after fewer.
const CLOSE: f64 = 1e-9;

/// A sale of more than what is held: its id, its day and what is held.
type Excess = (TransactionId, Date, f64);

/// What the change has to reduce, counted without the code under test: the history after the change
/// is played day by day, and each sale keeps what is left for it.
#[cfg(test)]
fn expected(
    mut transactions: Vec<Transaction>,
    mut splits: Vec<Split>,
    edit: Edit<'_>,
) -> Vec<Excess> {
    let mut own = None;
    match edit {
        Edit::Add(new) | Edit::Update(new) => {
            transactions.retain(|old| old.id != new.id);
            transactions.push(new.clone());
            own = Some(new.id);
        }
        Edit::Delete(id) => transactions.retain(|old| old.id != id),
        Edit::SetSplit(new) => {
            splits.retain(|old| (old.asset, old.date) != (new.asset, new.date));
            splits.push(*new);
        }
        Edit::DeleteSplit(asset, day) => {
            splits.retain(|old| (old.asset, old.date) != (asset, day));
        }
        _ => unreachable!(),
    }
    let mut excess = Vec::new();
    let holdings: BTreeSet<_> = transactions.iter().map(|t| (t.account, t.asset)).collect();
    for holding in holdings {
        let mut held = 0.0;
        for day in 0..40 {
            let day = FIRST_DAY + day.days();
            for split in &splits {
                if (split.asset, split.date) == (holding.1, day) {
                    held *= f64::from(split.numerator.get()) / f64::from(split.denominator.get());
                }
            }
            let mut today: Vec<_> = transactions
                .iter()
                .filter(|t| (t.account, t.asset) == holding && t.date == day)
                .collect();
            today.sort_by_key(|t| (own == Some(t.id), t.id));
            let (bought, sold): (Vec<_>, Vec<_>) = today.into_iter().partition(|t| t.kind.opens());
            let units = |t: &Transaction| t.quantity.get().to_f64().unwrap();
            held += bought.into_iter().map(units).sum::<f64>();
            for sale in sold {
                if units(sale) > held + CLOSE {
                    excess.push((sale.id, day, held));
                    held = 0.0;
                } else {
                    held -= units(sale);
                }
            }
        }
    }
    excess
}

struct Numbers(u64);

#[cfg(test)]
impl Numbers {
    /// Looks random and is the same in every run (xorshift).
    fn below(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from(self.0 % u64::from(limit)).unwrap()
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[usize::try_from(self.below(items.len().try_into().unwrap())).unwrap()]
    }

    fn day(&mut self) -> Date {
        FIRST_DAY + i64::from(self.below(40)).days()
    }

    fn split(&mut self, asset: &Asset) -> Split {
        let (numerator, denominator) = *self.pick(&[(2, 1), (3, 1), (1, 2), (1, 3), (3, 2)]);
        split(asset, &self.day().to_string(), numerator, denominator)
    }

    fn trade(&mut self, accounts: &[Account], assets: &[Asset]) -> Transaction {
        let day = self.day().to_string();
        let units = Decimal::new(i64::from(1 + self.below(1500)), 2).to_string();
        let opens = self.below(2) == 0;
        let (account, asset) = (self.pick(accounts), self.pick(assets));
        // The first asset is bought and sold, the others are sold short and bought back.
        let make = match (assets.first() == Some(asset), opens) {
            (true, true) => buy,
            (true, false) => sell,
            (false, true) => short_sell,
            (false, false) => buy_back,
        };
        let trade = make(account, asset, &day, &units, "10");
        // Identifiers decide the order within a day: the same ones in every run.
        let id = format!("{:08x}-0000-4000-8000-000000000000", self.below(u32::MAX));
        Transaction {
            id: id.parse().unwrap(),
            ..trade
        }
    }
}

/// Whatever the change, the proposal is what an independent count gives, accepting it always works,
/// and no other sale changes.
#[test]
fn accepting_the_proposal_always_works() {
    let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
    let (mut corrected, mut own_blocked) = (0, 0);
    for _ in 0..120 {
        let accounts = [account("First"), account("Second")];
        let assets = [asset("Share", Currency::Eur), asset("Fund", Currency::Usd)];
        let mut store = Store::open_in_memory(clock()).unwrap();
        for (account, asset) in accounts.iter().zip(&assets) {
            store.add_account(account).unwrap();
            store.add_asset(asset).unwrap();
        }
        for asset in assets.iter().chain(&assets) {
            store.set_split(&numbers.split(asset)).unwrap();
        }
        for _ in 0..40 {
            // Many are sales of more than what is held, and stay out.
            let _ = store.add_transaction(&numbers.trade(&accounts, &assets));
        }
        for _ in 0..8 {
            let before = store.transactions(Scope::Portfolio).unwrap();
            let old = numbers.pick(&before).clone();
            let new = numbers.trade(&accounts, &assets);
            let moved = Transaction {
                id: old.id,
                ..new.clone()
            };
            let resized = Transaction {
                quantity: new.quantity,
                ..old.clone()
            };
            let asset = numbers.pick(&assets);
            let split = numbers.split(asset);
            let splits = assets
                .each_ref()
                .map(|asset| store.splits(asset.id).unwrap());
            let known = store.splits(asset.id).unwrap();
            let edit = match numbers.below(6) {
                0 => Edit::Add(&new),
                1 => Edit::Update(&moved),
                2 => Edit::Update(&resized),
                3 => Edit::Delete(old.id),
                4 => Edit::SetSplit(&split),
                _ => match known.first() {
                    Some(split) => Edit::DeleteSplit(asset.id, split.date),
                    None => continue,
                },
            };

            let blockers = store.blockers(edit, &[]).unwrap();
            assert_eq!(store.transactions(Scope::Portfolio).unwrap(), before);
            let mut expected = expected(before.clone(), splits.concat(), edit);
            if let Some(held) = blockers.own {
                own_blocked += 1;
                assert!(blockers.sales.is_empty());
                let (Edit::Add(own) | Edit::Update(own)) = edit else {
                    panic!("{edit:?}");
                };
                let own = expected.iter().find(|(id, ..)| *id == own.id).unwrap();
                assert!((held.to_f64().unwrap() - own.2).abs() < CLOSE);
                continue;
            }
            let mut found: Vec<Excess> = blockers
                .sales
                .iter()
                .map(|BlockedSale { sale, held }| (sale.id, sale.date, held.to_f64().unwrap()))
                .collect();
            assert!(found.is_sorted_by_key(|(_, day, _)| *day));
            found.sort_by_key(|(id, ..)| *id);
            expected.sort_by_key(|(id, ..)| *id);
            assert_eq!(found.len(), expected.len(), "{found:?} {expected:?}");
            for (found, expected) in found.iter().zip(&expected) {
                assert_eq!((found.0, found.1), (expected.0, expected.1));
                assert!((found.2 - expected.2).abs() < CLOSE);
            }

            let quantities = accepted(&blockers.sales);
            corrected += usize::from(!quantities.is_empty());
            assert_eq!(store.blockers(edit, &quantities).unwrap().sales, []);
            store
                .edit_with_sales(edit, &blockers.sales, &quantities)
                .unwrap();
            let after = store.transactions(Scope::Portfolio).unwrap();
            for old in &before {
                let is_edited = match edit {
                    Edit::Update(new) => new.id == old.id,
                    Edit::Delete(id) => id == old.id,
                    _ => false,
                };
                let new = after.iter().find(|new| new.id == old.id);
                match quantities.iter().find(|(id, _)| *id == old.id) {
                    Some((_, None)) => assert_eq!(new, None),
                    Some(&(_, Some(quantity))) => {
                        assert!(quantity < old.quantity);
                        let smaller = Transaction {
                            quantity,
                            ..old.clone()
                        };
                        assert_eq!(new, Some(&smaller));
                    }
                    None if is_edited => {}
                    None => assert_eq!(new, Some(old)),
                }
            }
            let last = date("2025-01-01");
            for (account, asset) in accounts
                .iter()
                .flat_map(|a| assets.each_ref().map(|b| (a, b)))
            {
                store.held_quantity(account.id, asset.id, last).unwrap();
            }
            // Once an endless fraction is sold, a rest in the last decimal can be left.
            if quantities
                .iter()
                .flat_map(|(_, q)| q)
                .any(|q| q.get().scale() > 6)
            {
                break;
            }
        }
    }
    assert!(
        corrected > 40 && own_blocked > 40,
        "{corrected} {own_blocked}"
    );
}

#[test]
fn a_smaller_short_sale_makes_its_buy_back_smaller() {
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let sale = short_sell(&account, &asset, "2024-01-10", "200", "10");
    let first = buy_back(&account, &asset, "2024-02-01", "50", "9");
    let last = buy_back(&account, &asset, "2024-03-01", "150", "8");
    let mut store = store_of(&[&sale, &first, &last], &account, &asset);
    let smaller = sized(&sale, "60");
    let edit = Edit::Update(&smaller);
    let expected = [(last.date, "10".to_owned())];
    assert_eq!(proposed(&store, edit), expected);
    let refused = store.update_transaction(&smaller);
    assert!(matches!(refused, Err(Error::OverBuyBack { .. })));
    accept(&mut store, edit);
    let after = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(after, [smaller, first, sized(&last, "10")]);

    // One of its own that is too large says what is owed.
    let larger = sized(&after[2], "11");
    let blockers = store.blockers(Edit::Update(&larger), &[]).unwrap();
    assert_eq!(blockers.own, Some(dec("10")));
}
