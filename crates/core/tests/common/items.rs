//! Fictitious things without a market price, and debts, for the tests that need them.

use portfolio_core::{
    Store,
    domain::{Amount, Currency, ItemKind, ManualItem, ManualItemId, ManualValue, Name},
};

use crate::common::{date, dec};

pub fn item(name: &str, kind: ItemKind, currency: Currency) -> ManualItem {
    ManualItem {
        id: ManualItemId::random(),
        name: Name::new(name).unwrap(),
        kind,
        currency,
        note: None,
    }
}

pub fn value(item: &ManualItem, day: &str, amount: &str) -> ManualValue {
    ManualValue {
        item: item.id,
        date: date(day),
        amount: Amount::new(dec(amount)).unwrap(),
    }
}

/// Records an item with at least one value.
pub fn add_item(store: &mut Store, item: &ManualItem, values: &[(&str, &str)]) {
    let mut values = values.iter().map(|(day, amount)| value(item, day, amount));
    let first = values.next().unwrap();
    store
        .add_manual_item(item, (first.date, first.amount))
        .unwrap();
    for value in values {
        store.set_manual_value(&value).unwrap();
    }
}
