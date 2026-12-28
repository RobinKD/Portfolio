//! What the user owns or owes without a market price, by the values they enter.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::{
    Period, Result, Series, Store,
    domain::{Amount, Currency, ManualItem, ManualItemId, ManualValue},
    record::{
        insert, require_change, select, select_id, tombstone, tombstone_with_parent, update, upsert,
    },
    series,
};

/// An item with all its values, by date.
#[derive(Debug)]
pub(crate) struct ValuedItem {
    pub(crate) item: ManualItem,
    pub(crate) values: Vec<ManualValue>,
}

impl ValuedItem {
    pub(crate) fn value_on(&self, day: Date) -> Option<ManualValue> {
        value_on(&self.values, day)
    }
}

/// The value that applies on a day: the latest one on or before it. The values are sorted.
pub(crate) fn value_on(values: &[ManualValue], day: Date) -> Option<ManualValue> {
    let after = values.partition_point(|value| value.date <= day);
    values.get(..after)?.last().copied()
}

impl Store {
    /// Records an item with its first value, both of them or none.
    pub fn add_manual_item(
        &mut self,
        item: &ManualItem,
        (date, amount): (Date, Amount),
    ) -> Result<()> {
        let value = ManualValue {
            item: item.id,
            date,
            amount,
        };
        self.write(|db, now| {
            insert(db, item, now)?;
            insert(db, &value, now)
        })
    }

    /// Replaces the item with the same id. A new currency changes the meaning of its values; it does
    /// not convert them.
    pub fn update_manual_item(&mut self, item: &ManualItem) -> Result<()> {
        self.write(|db, now| update(db, item, now))
    }

    /// Deletes an item with all its values.
    pub fn delete_manual_item(&mut self, item: ManualItemId) -> Result<()> {
        self.write(|db, now| {
            let id = item.to_string();
            let values = [now, &id];
            tombstone_with_parent::<ManualValue>(db, "item_id = ?1", &id)?;
            require_change::<ManualItem>(tombstone::<ManualItem>(db, "id = ?2", &values)?)
        })
    }

    pub fn manual_item(&self, item: ManualItemId) -> Result<ManualItem> {
        select_id(&self.connection, &item.to_string())
    }

    pub fn manual_items(&self) -> Result<Vec<ManualItem>> {
        read_items(&self.connection)
    }

    /// Records a value, replacing one of the same item and date.
    pub fn set_manual_value(&mut self, value: &ManualValue) -> Result<()> {
        self.write(|db, now| {
            select_id::<ManualItem>(db, &value.item.to_string())?;
            upsert(db, value, now)
        })
    }

    pub fn delete_manual_value(&mut self, item: ManualItemId, date: Date) -> Result<()> {
        self.write(|db, now| {
            let values = [now, &item.to_string(), &date.to_string()];
            let deleted = tombstone::<ManualValue>(db, "item_id = ?2 AND date = ?3", &values)?;
            require_change::<ManualValue>(deleted)
        })
    }

    pub fn manual_values(&self, item: ManualItemId) -> Result<Vec<ManualValue>> {
        read_values(&self.connection, item)
    }

    /// The value that applies on a day: the latest one on or before it, or `None` before the first.
    pub fn manual_value_on(&self, item: ManualItemId, day: Date) -> Result<Option<ManualValue>> {
        Ok(value_on(&self.manual_values(item)?, day))
    }

    /// The value of an item, in its currency, on the days of the window.
    pub fn manual_series(
        &self,
        item: ManualItemId,
        period: Period,
        window: Period,
    ) -> Result<Series<Amount>> {
        let values = self.manual_values(item)?;
        Ok(series::manual_values(&values, period, window))
    }
}

fn read_items(db: &Connection) -> Result<Vec<ManualItem>> {
    select(db, "TRUE ORDER BY name, id", &[])
}

fn read_values(db: &Connection, item: ManualItemId) -> Result<Vec<ManualValue>> {
    select(db, "item_id = ?1 ORDER BY date", &[&item.to_string()])
}

/// Every item with its values. `db` is in a transaction, so that they belong together.
pub(crate) fn read_manual(db: &Connection) -> Result<Vec<ValuedItem>> {
    let items = read_items(db)?.into_iter().map(|item| {
        let values = read_values(db, item.id)?;
        Ok(ValuedItem { item, values })
    });
    items.collect()
}

/// The first day an item needs an exchange rate for results in the displayed currency.
pub(crate) fn first_foreign_value(items: &[ValuedItem], displayed: Currency) -> Option<Date> {
    let foreign = items.iter().filter(|item| item.item.currency != displayed);
    let first = foreign.filter_map(|item| item.values.first());
    first.map(|value| value.date).min()
}
