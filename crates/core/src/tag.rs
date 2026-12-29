//! Tags on assets, transactions and income, and notes on accounts and assets. They change no figure.
//!
//! Files of other devices can hold anything: a tag, link or note that this application would not
//! have written is left out alone, and more of them than the limits allow are hidden.

mod link;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
};

use icu_normalizer::ComposingNormalizerBorrowed;
use rusqlite::Connection;

pub(crate) use link::{Noted, Notes, TagLink, TagRow, Taggable, resolved};

use crate::{
    Error, Result, Store,
    domain::{
        Account, AccountId, Asset, AssetId, Income, IncomeId, Name, Transaction, TransactionId,
    },
    exchange::is_hidden,
    record::{
        Record, bring_back_with_parent, insert, select, select_id, select_rows, tombstone,
        tombstone_with_parent, update, upsert,
    },
    stamp::{WENT_WITH_PARENT, later, with_parent},
};

pub use crate::domain::TagId;

/// Tags of a portfolio.
pub const MAX_TAGS: usize = 1_000;
/// Tags of one asset, transaction or income.
pub const MAX_TAGS_PER_RECORD: usize = 100;
/// In characters.
pub const MAX_TAG_NAME: usize = 60;
pub const MAX_NOTE: usize = 2_000;

/// Take no place, but make one picture of several, or tell letters apart.
pub(crate) const JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];
/// Separates the tags of a record in a file, so no name has it.
pub(crate) const TAG_SEPARATOR: char = ';';

/// The name of a tag: one short line without hidden characters, except those that join letters or
/// pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagName(Name);

impl TagName {
    /// Takes away hidden characters and repeated spaces. Refuses a name that is empty
    /// ([`Error::EmptyName`]), too long or with a semicolon ([`Error::InvalidTag`]).
    pub fn new(text: &str) -> Result<Self> {
        let visible: String = text
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|c| JOINERS.contains(c) || !is_hidden(*c))
            .collect();
        let words: Vec<_> = visible.split(' ').filter(|word| !word.is_empty()).collect();
        let name = words.join(" ");
        if name
            .trim_matches(|c| c == ' ' || JOINERS.contains(&c))
            .is_empty()
        {
            return Err(Error::EmptyName);
        }
        if name.contains(TAG_SEPARATOR) || name.chars().nth(MAX_TAG_NAME).is_some() {
            return Err(Error::InvalidTag);
        }
        Name::new(&name).map(Self)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub(crate) const fn as_name(&self) -> &Name {
        &self.0
    }

    /// Two names with the same key are the same for the user. An accent can be written as one
    /// character with its letter or as two, which look alike.
    pub(crate) fn key(&self) -> String {
        let name = self.as_str().to_lowercase();
        ComposingNormalizerBorrowed::new_nfc()
            .normalize(&name)
            .into_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub id: TagId,
    pub name: TagName,
}

/// A tag and the number of records that have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagUse {
    pub tag: Tag,
    pub assets: usize,
    pub transactions: usize,
    pub incomes: usize,
}

/// Something that can have tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagTarget {
    Asset(AssetId),
    Transaction(TransactionId),
    Income(IncomeId),
}

/// The tags of the records that have some, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagsByRecord {
    pub assets: BTreeMap<AssetId, Vec<TagId>>,
    pub transactions: BTreeMap<TransactionId, Vec<TagId>>,
    pub incomes: BTreeMap<IncomeId, Vec<TagId>>,
}

/// Something that can have a note of its own. A transaction has it among its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTarget {
    Account(AccountId),
    Asset(AssetId),
}

/// The notes of the accounts and assets that have one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotesByRecord {
    pub accounts: BTreeMap<AccountId, String>,
    pub assets: BTreeMap<AssetId, String>,
}

impl Store {
    /// All tags by name, also those without any record. A [merge](Self::merge) can leave two with the
    /// same name, which [`join_tags`](Self::join_tags) makes one.
    pub fn tags(&self) -> Result<Vec<TagUse>> {
        let db = self.connection.unchecked_transaction()?;
        let tags = Tags::read(&db)?;
        let found = tags.by_record(&db)?;
        let (assets, transactions) = (uses(&found.assets), uses(&found.transactions));
        let incomes = uses(&found.incomes);
        let count = |uses: &BTreeMap<TagId, usize>, tag: &Tag| uses.get(&tag.id).copied();
        let tags = tags.all.into_iter().map(|tag| TagUse {
            assets: count(&assets, &tag).unwrap_or(0),
            transactions: count(&transactions, &tag).unwrap_or(0),
            incomes: count(&incomes, &tag).unwrap_or(0),
            tag,
        });
        Ok(tags.collect())
    }

    pub fn tag(&self, tag: TagId) -> Result<Tag> {
        Ok(select_id::<TagRow>(&self.connection, &tag.to_string())?.tag)
    }

    /// Refused with [`Error::TagNameTaken`] if another tag has this name, whatever its case, and
    /// with [`Error::TooManyTags`] beyond [`MAX_TAGS`].
    pub fn add_tag(&mut self, tag: &Tag) -> Result<()> {
        self.write(|db, now| {
            let tags = Tags::read(db)?;
            tags.require_free(tag)?;
            if tags.all.len() >= MAX_TAGS {
                return Err(Error::TooManyTags);
            }
            insert(db, &TagRow::live(tag), now)
        })
    }

    /// Gives a tag another name. Refused with [`Error::TagNameTaken`] like a new one.
    pub fn rename_tag(&mut self, tag: &Tag) -> Result<()> {
        self.write(|db, now| {
            Tags::read(db)?.require_free(tag)?;
            update(db, &TagRow::live(tag), now)
        })
    }

    /// Makes one tag of two: the records of `from` get `into`, and `from` is deleted.
    pub fn join_tags(&mut self, from: TagId, into: TagId) -> Result<()> {
        self.write(|db, now| {
            let ids = [from.to_string(), into.to_string()];
            for id in &ids {
                select_id::<TagRow>(db, id)?;
            }
            if from == into {
                return Ok(());
            }
            // Both change at the same time, which is later than their last changes. So when each of
            // two devices joins the tags into another one, the latest join wins as a whole: one of
            // both tags always stays.
            let stamp: String = db.query_row(
                &format!(
                    "SELECT max({}) FROM tag WHERE id IN (?2, ?3)",
                    later("?1", "updated_at")
                ),
                [now, &ids[0], &ids[1]],
                |row| row.get(0),
            )?;
            db.execute(
                "UPDATE tag SET updated_at = ?1, joined_into = NULL WHERE id = ?2",
                [&stamp, &ids[1]],
            )?;
            db.execute(
                "UPDATE tag SET updated_at = ?1, deleted_at = ?1, joined_into = ?3 WHERE id = ?2",
                [&stamp, &ids[0], &ids[1]],
            )?;
            Ok(())
        })
    }

    /// Deletes a tag, also from every record that has it, with those joined into it.
    pub fn delete_tag(&mut self, tag: TagId) -> Result<()> {
        self.write(|db, now| {
            select_id::<TagRow>(db, &tag.to_string())?;
            let tags = Tags::read(db)?;
            let same = tags.targets.iter().filter(|(_, target)| **target == tag);
            for (joined, _) in same {
                let joined = joined.to_string();
                tombstone_with_parent::<TagLink<AssetId>>(db, "tag_id = ?1", &joined)?;
                tombstone_with_parent::<TagLink<TransactionId>>(db, "tag_id = ?1", &joined)?;
                tombstone_with_parent::<TagLink<IncomeId>>(db, "tag_id = ?1", &joined)?;
                // Told apart from a tag that whoever deletes this one does not know to be joined
                // into it: a merge brings that one back.
                let stamp = with_parent("updated_at");
                let sql = format!(
                    "UPDATE tag SET updated_at = {stamp}, deleted_at = {stamp}
                     WHERE id = ?1 AND deleted_at IS NOT NULL"
                );
                db.execute(&sql, [&joined])?;
            }
            let id = tag.to_string();
            tombstone::<TagRow>(db, "id = ?2", &[now, &id])?;
            // It can be one that a merge brought back.
            db.execute("UPDATE tag SET joined_into = NULL WHERE id = ?1", [&id])?;
            Ok(())
        })
    }

    pub fn tags_by_record(&self) -> Result<TagsByRecord> {
        let db = self.connection.unchecked_transaction()?;
        Tags::read(&db)?.by_record(&db)
    }

    /// Gives a record exactly these tags. The time of its own last change stays. Refused with
    /// [`Error::TooManyTags`] beyond [`MAX_TAGS_PER_RECORD`].
    pub fn set_tags(&mut self, of: TagTarget, tags: &[TagId]) -> Result<()> {
        let wanted: BTreeSet<_> = tags.iter().copied().collect();
        if wanted.len() > MAX_TAGS_PER_RECORD {
            return Err(Error::TooManyTags);
        }
        self.write(|db, now| match of {
            TagTarget::Asset(id) => {
                select_id::<Asset>(db, &id.to_string())?;
                set_links(db, id, wanted, now)
            }
            TagTarget::Transaction(id) => {
                select_id::<Transaction>(db, &id.to_string())?;
                set_links(db, id, wanted, now)
            }
            TagTarget::Income(id) => {
                select_id::<Income>(db, &id.to_string())?;
                set_links(db, id, wanted, now)
            }
        })
    }

    /// Brings what the user changed of the tags of a record, from `known` to `tags`, to those it has
    /// now: what something else changed since `known` was read stays, and a tag that was joined
    /// into another one meanwhile stands for that one. Refused with [`Error::NotFound`] if a tag
    /// that is new for the record is gone, and with [`Error::TooManyTags`] like
    /// [`set_tags`](Self::set_tags).
    pub fn change_tags(&mut self, of: TagTarget, known: &[TagId], tags: &[TagId]) -> Result<()> {
        self.write(|db, now| match of {
            TagTarget::Asset(id) => {
                select_id::<Asset>(db, &id.to_string())?;
                change_links(db, id, known, tags, now)
            }
            TagTarget::Transaction(id) => {
                select_id::<Transaction>(db, &id.to_string())?;
                change_links(db, id, known, tags, now)
            }
            TagTarget::Income(id) => {
                select_id::<Income>(db, &id.to_string())?;
                change_links(db, id, known, tags, now)
            }
        })
    }

    pub fn notes(&self) -> Result<NotesByRecord> {
        let db = self.connection.unchecked_transaction()?;
        Ok(NotesByRecord {
            accounts: read_notes(&db)?,
            assets: read_notes(&db)?,
        })
    }

    /// Replaces the note of an account or asset; one without text removes it. Refused with
    /// [`Error::NoteTooLong`] beyond [`MAX_NOTE`].
    pub fn set_note(&mut self, of: NoteTarget, note: &str) -> Result<()> {
        self.write(|db, now| match of {
            NoteTarget::Account(id) => {
                select_id::<Account>(db, &id.to_string())?;
                write_note(db, id, note, now)
            }
            NoteTarget::Asset(id) => {
                select_id::<Asset>(db, &id.to_string())?;
                write_note(db, id, note, now)
            }
        })
    }
}

/// The tags of a database.
pub(crate) struct Tags {
    /// By name.
    pub(crate) all: Vec<Tag>,
    /// The one that each tag is now: itself, or the one it was joined into.
    targets: BTreeMap<TagId, TagId>,
}

impl Tags {
    pub(crate) fn read(db: &Connection) -> Result<Self> {
        let live: Vec<TagRow> = select(db, "TRUE", &[])?;
        let joined = "SELECT id, name, joined_into FROM tag
                      WHERE deleted_at IS NOT NULL AND joined_into IS NOT NULL";
        let joined: Vec<TagRow> = select_rows(db, joined, &[])?;
        let rows = live.iter().map(|row| (row, true));
        let targets = resolved(rows.chain(joined.iter().map(|row| (row, false))));
        let mut all: Vec<_> = live.into_iter().map(|row| row.tag).collect();
        all.sort_by_cached_key(|tag| (tag.name.key(), tag.id));
        Ok(Self { all, targets })
    }

    pub(crate) fn by_record(&self, db: &Connection) -> Result<TagsByRecord> {
        Ok(TagsByRecord {
            assets: self.links(db)?,
            transactions: self.links(db)?,
            incomes: self.links(db)?,
        })
    }

    fn links<T: Taggable>(&self, db: &Connection) -> Result<BTreeMap<T, Vec<TagId>>> {
        let ranks = self.all.iter().zip(0_usize..);
        let ranks: BTreeMap<_, _> = ranks.map(|(tag, rank)| (tag.id, rank)).collect();
        let mut found: BTreeMap<T, BTreeSet<_>> = BTreeMap::new();
        for link in select::<TagLink<T>>(db, "TRUE", &[])? {
            if let Some(tag) = self.targets.get(&link.tag) {
                let tags = found.entry(link.record).or_default();
                tags.insert((ranks.get(tag), *tag));
            }
        }
        let tags = |tags: BTreeSet<_>| tags.into_iter().map(|(_, tag)| tag).collect();
        let found = found.into_iter();
        Ok(found.map(|(record, found)| (record, tags(found))).collect())
    }

    fn require_free(&self, tag: &Tag) -> Result<()> {
        let key = tag.name.key();
        let is_other = |other: &Tag| other.id != tag.id && other.name.key() == key;
        if self.all.iter().any(is_other) {
            return Err(Error::TagNameTaken);
        }
        Ok(())
    }
}

/// Number of records with each tag.
fn uses<T>(tags: &BTreeMap<T, Vec<TagId>>) -> BTreeMap<TagId, usize> {
    let mut uses = BTreeMap::new();
    for tag in tags.values().flatten() {
        *uses.entry(*tag).or_default() += 1;
    }
    uses
}

fn change_links<T: Taggable>(
    db: &Connection,
    record: T,
    known: &[TagId],
    wanted: &[TagId],
    now: &str,
) -> Result<()> {
    let tags = Tags::read(db)?;
    let is_gone = |tag: &TagId| !tags.targets.contains_key(tag);
    if wanted
        .iter()
        .any(|tag| !known.contains(tag) && is_gone(tag))
    {
        return Err(Error::NotFound(TagRow::TABLE));
    }
    let resolve = |ids: &[TagId]| -> BTreeSet<_> {
        let found = ids.iter().filter_map(|tag| tags.targets.get(tag));
        found.copied().collect()
    };
    let (known, wanted) = (resolve(known), resolve(wanted));
    let own = format!("{} = ?1", T::COLUMNS[0]);
    let links = select::<TagLink<T>>(db, &own, &[&record.to_string()])?;
    let current = resolve(&links.iter().map(|link| link.tag).collect::<Vec<_>>());
    let result: BTreeSet<_> = current
        .iter()
        .filter(|tag| wanted.contains(tag) || !known.contains(tag))
        .chain(wanted.difference(&known))
        .copied()
        .collect();
    if result.len() > MAX_TAGS_PER_RECORD && !result.is_subset(&current) {
        return Err(Error::TooManyTags);
    }
    set_links(db, record, result, now)
}

fn set_links<T: Taggable>(
    db: &Connection,
    record: T,
    mut wanted: BTreeSet<TagId>,
    now: &str,
) -> Result<()> {
    let tags = Tags::read(db)?;
    if wanted.iter().any(|tag| tags.targets.get(tag) != Some(tag)) {
        return Err(Error::NotFound(TagRow::TABLE));
    }
    let own = format!("{} = ?1", T::COLUMNS[0]);
    let id = record.to_string();
    let mut kept = BTreeSet::new();
    for link in select::<TagLink<T>>(db, &own, &[&id])? {
        match tags.targets.get(&link.tag) {
            Some(tag) if wanted.contains(tag) => {
                kept.insert(*tag);
            }
            _ => {
                let same = format!("{} = ?2 AND tag_id = ?3", T::COLUMNS[0]);
                tombstone::<TagLink<T>>(db, &same, &[now, &id, &link.tag.to_string()])?;
            }
        }
    }
    wanted.retain(|tag| !kept.contains(tag));
    for tag in wanted {
        upsert(db, &TagLink { record, tag }, now)?;
    }
    Ok(())
}

/// Removes the tags of a record that is deleted.
pub(crate) fn delete_links<T: Taggable>(db: &Connection, record: T) -> Result<()> {
    let own = format!("{} = ?1", T::COLUMNS[0]);
    tombstone_with_parent::<TagLink<T>>(db, &own, &record.to_string())
}

/// Gives a record that was deleted and is recorded again the tags it had, and returns their number.
pub(crate) fn bring_back_links<T: Taggable>(db: &Connection, record: T) -> Result<usize> {
    let own = format!("{} = ?1", T::COLUMNS[0]);
    bring_back_with_parent::<TagLink<T>>(db, &own, &record.to_string())
}

/// The records that [`bring_back_links`] changes.
pub(crate) fn deleted_with_tags<T: Taggable>(db: &Connection) -> Result<BTreeSet<String>> {
    let (id, table) = (T::COLUMNS[0], T::TABLE);
    let sql = format!("SELECT DISTINCT {id} FROM {table} WHERE {WENT_WITH_PARENT}");
    let mut statement = db.prepare(&sql)?;
    let ids = statement.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<rusqlite::Result<_>>()?)
}

/// Like [`bring_back_links`], for the note.
pub(crate) fn bring_back_note<T: Noted>(db: &Connection, of: T) -> Result<()> {
    let own = format!("{} = ?1", T::COLUMNS[0]);
    bring_back_with_parent::<Notes<T>>(db, &own, &of.to_string())?;
    Ok(())
}

fn read_notes<T: Noted>(db: &Connection) -> Result<BTreeMap<T, String>> {
    let notes: Vec<Notes<T>> = select(db, "TRUE", &[])?;
    Ok(notes.into_iter().map(|note| (note.of, note.text)).collect())
}

fn write_note<T: Noted + Display>(db: &Connection, of: T, text: &str, now: &str) -> Result<()> {
    let text = text.trim();
    let own = format!("{} = ?1", T::COLUMNS[0]);
    let old: Vec<Notes<T>> = select(db, &own, &[&of.to_string()])?;
    if text.is_empty() {
        let own = format!("{} = ?2", T::COLUMNS[0]);
        tombstone::<Notes<T>>(db, &own, &[now, &of.to_string()])?;
        return Ok(());
    }
    if old.first().is_some_and(|old| old.text == text) {
        return Ok(());
    }
    upsert(db, &Notes::new(of, text)?, now)
}
