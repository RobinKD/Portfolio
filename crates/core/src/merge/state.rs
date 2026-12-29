//! All rows of a portfolio, and the merge of two of them.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use rusqlite::{Connection, params_from_iter, types::Value};

use super::labels::{Labels, Owners};
use crate::{
    Error, Result,
    alert::Watched,
    dividend::{DividendAnswer, ReportedDividend},
    domain::{
        Account, Alert, Asset, AssetId, CashEntry, ExchangeRate, Income, ManualItem, ManualValue,
        Origin, PricePoint, Split, Transaction,
    },
    market::{Link, ReportedSplit},
    record::{Record, if_readable, read_row},
    stamp::{Merged, Stamp},
};

/// A record that can be merged.
pub(super) trait Mergeable: Record + Clone {
    /// Number of columns, from the first, that name the row.
    const KEY: usize = 1;

    /// Whether the row wins over one that does not, whatever their times.
    fn outranks(_row: &Row<Self>) -> bool {
        false
    }
}

impl Mergeable for Account {}
impl Mergeable for Asset {}
impl Mergeable for Transaction {}
impl Mergeable for Income {}
impl Mergeable for CashEntry {}
impl Mergeable for ManualItem {}
impl Mergeable for Link {}
impl Mergeable for Alert {}
impl Mergeable for Watched {}
impl Mergeable for ManualValue {
    const KEY: usize = 2;
}
impl Mergeable for Split {
    const KEY: usize = 2;
}
impl Mergeable for ReportedDividend {
    const KEY: usize = 2;
}
impl Mergeable for DividendAnswer {
    const KEY: usize = 3;
}
impl Mergeable for PricePoint {
    const KEY: usize = 2;

    fn outranks(row: &Row<Self>) -> bool {
        row.record.origin == Origin::Manual || row.stamp.given_back
    }
}
impl Mergeable for ExchangeRate {
    fn outranks(row: &Row<Self>) -> bool {
        row.record.origin == Origin::Manual || row.stamp.given_back
    }
}
impl Mergeable for ReportedSplit {
    const KEY: usize = 2;

    fn outranks(row: &Row<Self>) -> bool {
        row.live && row.record.ignored
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row<T> {
    pub(super) record: T,
    pub(super) stamp: Stamp,
    pub(super) live: bool,
    /// Whether the database has the row as the application writes it now: marked, and with the time
    /// of the last change as the one of the deletion.
    exact: bool,
}

impl<T: Mergeable> Row<T> {
    /// The row without what a merge derived from others.
    fn undone(&self) -> Self {
        let mut row = self.clone();
        row.live = match row.stamp.merged {
            Merged::Unchanged => row.live,
            Merged::BroughtBack => false,
            Merged::Hidden => true,
        };
        row.stamp.merged = Merged::Unchanged;
        row.exact = true;
        row
    }

    fn derive(&mut self, live: bool, merged: Merged) {
        self.live = live;
        self.stamp.merged = merged;
    }

    /// The row that wins. Both are undone.
    fn later(self, other: Self) -> Self {
        // At the same time, a row deleted with what it belongs to is the same change as the live
        // one: whoever deleted it knew it, so it is no reason to bring back what it belongs to.
        let order = |row: &Self| (T::outranks(row), row.stamp.time, row.stamp, row.live);
        // The text of the values has no meaning, but it is the same on both sides.
        let content = |row: &Self| format!("{:?}", row.record.values());
        let is_other = order(&other)
            .cmp(&order(&self))
            .then_with(|| content(&other).cmp(&content(&self)));
        if is_other.is_gt() { other } else { self }
    }
}

/// The rows of a table, by the text of their key.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Rows<T>(pub(super) BTreeMap<String, Row<T>>);

impl<T: Mergeable + PartialEq> Rows<T> {
    pub(super) fn read(db: &Connection) -> Result<Self> {
        let sql = format!(
            "SELECT {}, updated_at, deleted_at FROM \"{}\"",
            T::COLUMNS.join(", "),
            T::TABLE
        );
        let mut statement = db.prepare(&sql)?;
        let mut found = statement.query([])?;
        let mut rows = BTreeMap::new();
        let read = |row: &rusqlite::Row<'_>| {
            let record: T = read_row(row)?;
            let updated: String = row.get("updated_at")?;
            let deleted: Option<String> = row.get("deleted_at")?;
            let stamp = Stamp::parse(&updated).ok_or(Error::Corrupt {
                table: T::TABLE,
                column: "updated_at",
            })?;
            Ok(Row {
                stamp,
                live: deleted.is_none(),
                exact: deleted.is_none_or(|deleted| deleted == updated),
                record,
            })
        };
        while let Some(row) = found.next()? {
            if let Some(row) = if_readable::<T, _>(read(row))? {
                rows.insert(key_of(&row.record), row);
            }
        }
        Ok(Self(rows))
    }

    pub(super) fn join(&self, other: &Self) -> Self {
        let mut rows: BTreeMap<_, _> = self
            .0
            .iter()
            .map(|(k, row)| (k.clone(), row.undone()))
            .collect();
        for (key, theirs) in &other.0 {
            let theirs = theirs.undone();
            let row = match rows.remove(key) {
                Some(ours) => ours.later(theirs),
                None => theirs,
            };
            rows.insert(key.clone(), row);
        }
        Self(rows)
    }

    /// Writes the rows that are not the same in the database.
    pub(super) fn write(&self, stored: &Self, db: &Connection) -> Result<()> {
        let columns = T::COLUMNS.join(", ");
        let values = "?, ".repeat(T::COLUMNS.len() + 1);
        let assignments = T::COLUMNS.iter().chain(&["updated_at", "deleted_at"]);
        let assignments = assignments.map(|column| format!("{column} = excluded.{column}"));
        let sql = format!(
            "INSERT INTO \"{}\" ({columns}, updated_at, deleted_at) VALUES ({values}?)
             ON CONFLICT DO UPDATE SET {}",
            T::TABLE,
            assignments.collect::<Vec<_>>().join(", ")
        );
        let mut statement = db.prepare(&sql)?;
        for (key, row) in &self.0 {
            if stored.0.get(key) != Some(row) {
                let updated = Value::from(row.stamp.to_string());
                let deleted = if row.live {
                    Value::Null
                } else {
                    updated.clone()
                };
                let values = row.record.values().into_iter();
                statement.execute(params_from_iter(values.chain([updated, deleted])))?;
            }
        }
        Ok(())
    }

    pub(super) fn live(&self) -> impl Iterator<Item = &T> {
        self.0
            .values()
            .filter(|row| row.live)
            .map(|row| &row.record)
    }

    pub(super) fn newest(&self) -> Option<Timestamp> {
        self.0.values().map(|row| row.stamp.time).max()
    }

    /// Brings back the deleted rows that are needed.
    fn bring_back(&mut self, is_needed: impl Fn(&T) -> bool) {
        for row in self.0.values_mut() {
            if !row.live && is_needed(&row.record) {
                row.derive(true, Merged::BroughtBack);
            }
        }
    }

    /// Like [`bring_back`](Self::bring_back), without those deleted with what they belong to.
    pub(super) fn bring_back_own(&mut self, is_needed: impl Fn(&T) -> bool) {
        for row in self.0.values_mut() {
            if !row.live && !row.stamp.with_parent && is_needed(&row.record) {
                row.derive(true, Merged::BroughtBack);
            }
        }
    }

    /// Marks the rows deleted at the same time as their asset.
    fn mark_deleted_with(
        &mut self,
        deleted: &BTreeMap<AssetId, Timestamp>,
        asset: impl Fn(&T) -> AssetId,
    ) {
        for row in self.0.values_mut() {
            let unmarked = !row.live && !row.stamp.with_parent;
            if unmarked && deleted.get(&asset(&row.record)) == Some(&row.stamp.time) {
                row.stamp.with_parent = true;
                // So that it is written like this.
                row.exact = false;
            }
        }
    }

    /// Makes the rows follow what they belong to.
    fn follow(&mut self, has_parents: impl Fn(&T) -> bool) {
        for row in self.0.values_mut() {
            match has_parents(&row.record) {
                false if row.live => row.derive(false, Merged::Hidden),
                true if !row.live && row.stamp.with_parent => {
                    row.derive(true, Merged::BroughtBack);
                }
                _ => {}
            }
        }
    }

    /// Like [`follow`](Self::follow), or only hides those without what they belong to.
    pub(super) fn follow_if(&mut self, comes_back: bool, has_parents: impl Fn(&T) -> bool) {
        if comes_back {
            self.follow(has_parents);
        } else {
            self.hide(|record| !has_parents(record));
        }
    }

    /// Hides live rows, like those of something deleted.
    fn hide(&mut self, mut is_hidden: impl FnMut(&T) -> bool) {
        for row in self.0.values_mut() {
            if row.live && is_hidden(&row.record) {
                match row.stamp.merged {
                    // As it was before it came back.
                    Merged::BroughtBack => row.derive(false, Merged::Unchanged),
                    _ => row.derive(false, Merged::Hidden),
                }
            }
        }
    }

    /// Keeps this many live rows of each group, the first ones by their key.
    pub(super) fn limit<G: Ord>(&mut self, most: usize, group: impl Fn(&T) -> G) {
        let mut counts = BTreeMap::new();
        self.hide(|record| {
            let count = counts.entry(group(record)).or_insert(0_usize);
            *count += 1;
            *count > most
        });
    }
}

fn key_of<T: Mergeable>(record: &T) -> String {
    let mut key = String::new();
    for value in record.values().iter().take(T::KEY) {
        if let Value::Text(text) = value {
            key.push_str(text);
            key.push(' ');
        }
    }
    key
}

/// Everything a portfolio holds, deleted rows included.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct State {
    pub(super) accounts: Rows<Account>,
    pub(super) assets: Rows<Asset>,
    pub(super) items: Rows<ManualItem>,
    pub(super) transactions: Rows<Transaction>,
    pub(super) incomes: Rows<Income>,
    pub(super) cash: Rows<CashEntry>,
    pub(super) values: Rows<ManualValue>,
    pub(super) splits: Rows<Split>,
    pub(super) prices: Rows<PricePoint>,
    pub(super) rates: Rows<ExchangeRate>,
    pub(super) links: Rows<Link>,
    pub(super) reported_splits: Rows<ReportedSplit>,
    pub(super) reported_dividends: Rows<ReportedDividend>,
    pub(super) answers: Rows<DividendAnswer>,
    pub(super) alerts: Rows<Alert>,
    pub(super) watched: Rows<Watched>,
    pub(super) labels: Labels,
}

impl State {
    /// `db` is in a transaction, or nothing else uses it.
    pub(super) fn read(db: &Connection) -> Result<Self> {
        let mut state = Self {
            accounts: Rows::read(db)?,
            assets: Rows::read(db)?,
            items: Rows::read(db)?,
            transactions: Rows::read(db)?,
            incomes: Rows::read(db)?,
            cash: Rows::read(db)?,
            values: Rows::read(db)?,
            splits: Rows::read(db)?,
            prices: Rows::read(db)?,
            rates: Rows::read(db)?,
            links: Rows::read(db)?,
            reported_splits: Rows::read(db)?,
            reported_dividends: Rows::read(db)?,
            answers: Rows::read(db)?,
            alerts: Rows::read(db)?,
            watched: Rows::read(db)?,
            labels: Labels::read(db)?,
        };
        state.mark_deleted_with_asset();
        Ok(state)
    }

    /// Versions 1 to 3 of the schema did not mark what went with a deleted asset, but gave all of it
    /// the time of the deletion. Without its mark, the asset would come back without its splits,
    /// prices and link.
    fn mark_deleted_with_asset(&mut self) {
        let assets = self.assets.0.values();
        let deleted: BTreeMap<_, _> = assets
            .filter(|row| !row.live && row.stamp.merged == Merged::Unchanged)
            .map(|row| (row.record.id, row.stamp.time))
            .collect();
        self.splits.mark_deleted_with(&deleted, |split| split.asset);
        self.prices.mark_deleted_with(&deleted, |price| price.asset);
        self.links.mark_deleted_with(&deleted, |link| link.asset);
        self.reported_splits
            .mark_deleted_with(&deleted, |reported| reported.split.asset);
    }

    pub(super) fn merge(&self, other: &Self) -> Self {
        let mut merged = Self {
            accounts: self.accounts.join(&other.accounts),
            assets: self.assets.join(&other.assets),
            items: self.items.join(&other.items),
            transactions: self.transactions.join(&other.transactions),
            incomes: self.incomes.join(&other.incomes),
            cash: self.cash.join(&other.cash),
            values: self.values.join(&other.values),
            splits: self.splits.join(&other.splits),
            prices: self.prices.join(&other.prices),
            rates: self.rates.join(&other.rates),
            links: self.join_links(other),
            reported_splits: self.reported_splits.join(&other.reported_splits),
            reported_dividends: self.reported_dividends.join(&other.reported_dividends),
            answers: self.answers.join(&other.answers),
            alerts: self.alerts.join(&other.alerts),
            watched: self.watched.join(&other.watched),
            labels: self.labels.join(&other.labels),
        };
        merged.derive();
        merged
    }

    /// The fetched prices of both sides end up together. They are complete, and adjusted for the
    /// same splits, only if both sides fetched them in the same way.
    fn join_links(&self, other: &Self) -> Rows<Link> {
        let (our_splits, their_splits) = (self.known_splits(), other.known_splits());
        let mut links = self.links.join(&other.links);
        for (key, row) in &mut links.0 {
            let (Some(ours), Some(theirs)) = (self.links.0.get(key), other.links.0.get(key)) else {
                continue;
            };
            let (ours, theirs) = (&ours.record, &theirs.record);
            let alike =
                ours.listing == theirs.listing && our_splits.get(key) == their_splits.get(key);
            row.record.since = match (ours.since, theirs.since) {
                (Some(ours), Some(theirs)) if alike => Some(ours.max(theirs)),
                _ => None,
            };
            row.record.with_dividends = ours.with_dividends && theirs.with_dividends;
        }
        links
    }

    /// The splits the source of each asset reports, by the key of its link.
    fn known_splits(&self) -> BTreeMap<String, Vec<String>> {
        let mut splits: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for row in self.reported_splits.0.values().map(Row::undone) {
            if row.live {
                let split = row.record.split;
                let known = splits.entry(format!("{} ", split.asset)).or_default();
                known.push(format!(
                    "{} {}:{}",
                    split.date, split.numerator, split.denominator
                ));
            }
        }
        splits
    }

    /// Derives the rows that depend on others.
    fn derive(&mut self) {
        let mut accounts = BTreeSet::new();
        let mut assets = BTreeSet::new();
        for transaction in self.transactions.live() {
            accounts.insert(transaction.account);
            assets.insert(transaction.asset);
        }
        for income in self.incomes.live() {
            accounts.insert(income.account);
            assets.extend(income.kind.asset());
        }
        accounts.extend(self.cash.live().map(|entry| entry.account));
        assets.extend(self.splits.live().map(|split| split.asset));
        let manual = self.prices.live().filter(|p| p.origin == Origin::Manual);
        assets.extend(manual.map(|price| price.asset));
        assets.extend(self.alerts.live().filter_map(|alert| alert.rule.asset()));
        assets.extend(self.watched.live().map(|watched| watched.0));
        accounts.extend(self.labels.account_notes.live().map(|note| note.of));
        assets.extend(self.labels.asset_notes.live().map(|note| note.of));
        let items: BTreeSet<_> = self.values.live().map(|value| value.item).collect();
        self.accounts
            .bring_back(|account| accounts.contains(&account.id));
        self.assets.bring_back(|asset| assets.contains(&asset.id));
        self.items.bring_back(|item| items.contains(&item.id));

        let accounts: BTreeSet<_> = self.accounts.live().map(|account| account.id).collect();
        let assets: BTreeSet<_> = self.assets.live().map(|asset| asset.id).collect();
        let items: BTreeSet<_> = self.items.live().map(|item| item.id).collect();
        self.values.follow(|value| items.contains(&value.item));
        self.splits.follow(|split| assets.contains(&split.asset));
        self.prices.follow(|price| assets.contains(&price.asset));
        self.links.follow(|link| assets.contains(&link.asset));
        self.reported_splits
            .follow(|reported| assets.contains(&reported.split.asset));
        self.reported_dividends
            .follow(|reported| assets.contains(&reported.asset));
        self.answers.follow(|answer| {
            let dividend = answer.dividend;
            accounts.contains(&dividend.account) && assets.contains(&dividend.asset)
        });
        self.alerts.follow(|alert| {
            let asset = alert.rule.asset();
            asset.is_none_or(|asset| assets.contains(&asset))
        });
        self.watched.follow(|watched| assets.contains(&watched.0));
        if self.labels.newest().is_none() {
            return;
        }
        let owners = Owners {
            accounts,
            assets,
            transactions: self.transactions.live().map(|trade| trade.id).collect(),
            incomes: self.incomes.live().map(|income| income.id).collect(),
        };
        self.labels.derive(&owners, true);
    }

    /// Writes what is not the same in the database, a row after those it refers to.
    pub(super) fn write(&self, stored: &Self, db: &Connection) -> Result<()> {
        self.accounts.write(&stored.accounts, db)?;
        self.assets.write(&stored.assets, db)?;
        self.items.write(&stored.items, db)?;
        self.transactions.write(&stored.transactions, db)?;
        self.incomes.write(&stored.incomes, db)?;
        self.cash.write(&stored.cash, db)?;
        self.values.write(&stored.values, db)?;
        self.splits.write(&stored.splits, db)?;
        self.prices.write(&stored.prices, db)?;
        self.rates.write(&stored.rates, db)?;
        self.links.write(&stored.links, db)?;
        self.reported_splits.write(&stored.reported_splits, db)?;
        self.reported_dividends
            .write(&stored.reported_dividends, db)?;
        self.answers.write(&stored.answers, db)?;
        self.alerts.write(&stored.alerts, db)?;
        self.watched.write(&stored.watched, db)?;
        self.labels.write(&stored.labels, db)
    }

    /// Time of the last change.
    pub(super) fn newest(&self) -> Option<Timestamp> {
        [
            self.accounts.newest(),
            self.assets.newest(),
            self.items.newest(),
            self.transactions.newest(),
            self.incomes.newest(),
            self.cash.newest(),
            self.values.newest(),
            self.splits.newest(),
            self.prices.newest(),
            self.rates.newest(),
            self.links.newest(),
            self.reported_splits.newest(),
            self.reported_dividends.newest(),
            self.answers.newest(),
            self.alerts.newest(),
            self.watched.newest(),
            self.labels.newest(),
        ]
        .into_iter()
        .max()
        .flatten()
    }
}
