//! Merging tags, their links and the notes of accounts and assets.
//!
//! | Table | What wins | Beyond the latest change |
//! |---|---|---|
//! | `tag` | latest | Two with the same name stay two. One [joined](Store::join_tags) on one side and renamed later on the other is back, with its records. So is one joined into a tag that was deleted without knowing it |
//! | `asset_tag`, `transaction_tag`, `income_tag` | latest | Hidden without a live record or a live tag, which they never bring back |
//! | `account_note`, `asset_note` | latest | Go and come back with their account or asset, which a note brings back like all that the user typed |
//!
//! What is beyond the limits of a portfolio or a record is hidden, always the same whatever the order
//! of the merges.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use rusqlite::Connection;

use super::state::{Mergeable, Rows};
#[cfg(doc)]
use crate::Store;
use crate::{
    Result,
    domain::{AccountId, AssetId, IncomeId, TransactionId},
    record::copy_rows,
    tag::{
        MAX_TAGS, MAX_TAGS_PER_RECORD, Noted, Notes, TagId, TagLink, TagRow, Taggable, resolved,
    },
};

impl Mergeable for TagRow {}
impl<T: Taggable> Mergeable for TagLink<T> {
    const KEY: usize = 2;
}
impl<T: Noted> Mergeable for Notes<T> {}

/// The tags, their links and the notes, deleted ones included.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Labels {
    pub(super) tags: Rows<TagRow>,
    pub(super) of_assets: Rows<TagLink<AssetId>>,
    pub(super) of_transactions: Rows<TagLink<TransactionId>>,
    pub(super) of_incomes: Rows<TagLink<IncomeId>>,
    pub(super) account_notes: Rows<Notes<AccountId>>,
    pub(super) asset_notes: Rows<Notes<AssetId>>,
}

/// What a tag or a note can belong to: the records that are not deleted.
pub(super) struct Owners {
    pub(super) accounts: BTreeSet<AccountId>,
    pub(super) assets: BTreeSet<AssetId>,
    pub(super) transactions: BTreeSet<TransactionId>,
    pub(super) incomes: BTreeSet<IncomeId>,
}

impl Owners {
    fn read(db: &Connection) -> Result<Self> {
        Ok(Self {
            accounts: live_ids(db, "account")?,
            assets: live_ids(db, "asset")?,
            transactions: live_ids(db, "transaction")?,
            incomes: live_ids(db, "income")?,
        })
    }
}

fn live_ids<T: std::str::FromStr + Ord>(db: &Connection, table: &str) -> Result<BTreeSet<T>> {
    let sql = format!("SELECT id FROM \"{table}\" WHERE deleted_at IS NULL");
    let mut statement = db.prepare(&sql)?;
    let ids = statement.query_map([], |row| row.get::<_, String>(0))?;
    // The records are checked where they are read.
    ids.filter_map(|id| id.map(|id| id.parse().ok()).transpose())
        .collect::<rusqlite::Result<_>>()
        .map_err(Into::into)
}

impl Labels {
    pub(super) fn read(db: &Connection) -> Result<Self> {
        Ok(Self {
            tags: Rows::read(db)?,
            of_assets: Rows::read(db)?,
            of_transactions: Rows::read(db)?,
            of_incomes: Rows::read(db)?,
            account_notes: Rows::read(db)?,
            asset_notes: Rows::read(db)?,
        })
    }

    pub(super) fn join(&self, other: &Self) -> Self {
        Self {
            tags: self.tags.join(&other.tags),
            of_assets: self.of_assets.join(&other.of_assets),
            of_transactions: self.of_transactions.join(&other.of_transactions),
            of_incomes: self.of_incomes.join(&other.of_incomes),
            account_notes: self.account_notes.join(&other.account_notes),
            asset_notes: self.asset_notes.join(&other.asset_notes),
        }
    }

    /// Makes the rows follow what they belong to. Without `comes_back`, it only hides what the
    /// application would not have left, which only a file made elsewhere has.
    pub(super) fn derive(&mut self, live: &Owners, comes_back: bool) {
        if comes_back {
            self.bring_back_joined();
        }
        self.tags.limit(MAX_TAGS);
        let tags = self.tags.0.values().map(|row| (&row.record, row.live));
        let tags = resolved(tags);
        follow(&mut self.of_assets, &live.assets, &tags, comes_back);
        follow(
            &mut self.of_transactions,
            &live.transactions,
            &tags,
            comes_back,
        );
        follow(&mut self.of_incomes, &live.incomes, &tags, comes_back);
        let accounts = &live.accounts;
        self.account_notes
            .follow_if(comes_back, |note| accounts.contains(&note.of));
        self.asset_notes
            .follow_if(comes_back, |note| live.assets.contains(&note.of));
    }

    /// Brings back the tags joined into one that is deleted, unless they went with it. Of a chain,
    /// only the last one: the others are joined into it.
    fn bring_back_joined(&mut self) {
        // One that went with another tag only leads to where that one is.
        let rows = self.tags.0.values().map(|row| {
            let is_own = row.record.joined_into.is_some() && !row.stamp.with_parent;
            (&row.record, row.live || is_own)
        });
        let kept = resolved(rows);
        self.tags.bring_back_own(|tag| {
            let into = tag.joined_into;
            into.is_some_and(|into| !kept.contains_key(&into))
        });
    }

    /// Writes what is not the same in the database, after the records.
    pub(super) fn write(&self, stored: &Self, db: &Connection) -> Result<()> {
        self.tags.write(&stored.tags, db)?;
        self.of_assets.write(&stored.of_assets, db)?;
        self.of_transactions.write(&stored.of_transactions, db)?;
        self.of_incomes.write(&stored.of_incomes, db)?;
        self.account_notes.write(&stored.account_notes, db)?;
        self.asset_notes.write(&stored.asset_notes, db)
    }

    pub(super) fn newest(&self) -> Option<Timestamp> {
        [
            self.tags.newest(),
            self.of_assets.newest(),
            self.of_transactions.newest(),
            self.of_incomes.newest(),
            self.account_notes.newest(),
            self.asset_notes.newest(),
        ]
        .into_iter()
        .max()
        .flatten()
    }
}

fn follow<T: Taggable>(
    links: &mut Rows<TagLink<T>>,
    live: &BTreeSet<T>,
    tags: &BTreeMap<TagId, TagId>,
    comes_back: bool,
) {
    links.follow_if(comes_back, |link| {
        live.contains(&link.record) && tags.contains_key(&link.tag)
    });
    // Several links can be to tags that are one now.
    let mut shown: BTreeMap<T, BTreeSet<TagId>> = BTreeMap::new();
    links.hide(|link| {
        let Some(tag) = tags.get(&link.tag) else {
            return true;
        };
        let shown = shown.entry(link.record).or_default();
        let is_beyond = shown.len() >= MAX_TAGS_PER_RECORD && !shown.contains(tag);
        if !is_beyond {
            shown.insert(*tag);
        }
        is_beyond
    });
}

/// Copies the tags, links and notes of a file that can come from anyone, after its records.
pub(crate) fn copy_labels(from: &Connection, to: &Connection) -> Result<()> {
    copy_rows::<TagRow>(from, to)?;
    copy_rows::<TagLink<AssetId>>(from, to)?;
    copy_rows::<TagLink<TransactionId>>(from, to)?;
    copy_rows::<TagLink<IncomeId>>(from, to)?;
    copy_rows::<Notes<AccountId>>(from, to)?;
    copy_rows::<Notes<AssetId>>(from, to)?;
    let copied = Labels::read(to)?;
    if copied.newest().is_none() {
        return Ok(());
    }
    let mut checked = copied.clone();
    checked.derive(&Owners::read(to)?, false);
    checked.write(&copied, to)
}
