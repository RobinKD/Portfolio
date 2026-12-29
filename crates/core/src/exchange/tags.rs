//! Tags in files: the names of all those of a record in one text, with semicolons between them.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;

use super::text::one_line_with;
use crate::{
    Result,
    domain::{AssetId, IncomeId, TransactionId},
    record::{insert, upsert},
    tag::{
        JOINERS, MAX_TAGS, MAX_TAGS_PER_RECORD, TAG_SEPARATOR, Tag, TagId, TagLink, TagName,
        TagRow, Taggable, Tags, bring_back_links, deleted_with_tags,
    },
};

/// The text of a cell that can hold tags: without hidden characters, but with those that join
/// letters or pictures, which other texts lose.
pub(super) fn tag_text(text: &str) -> String {
    one_line_with(text, &JOINERS)
}

/// The tags that a text names, once each and up to the limit of a record. A name that cannot be one
/// is left out alone.
pub(super) fn tag_names(text: &str) -> Vec<TagName> {
    let mut known = BTreeSet::new();
    let names = text.split(TAG_SEPARATOR);
    let names = names.filter_map(|name| TagName::new(name).ok());
    names
        .filter(|name| known.insert(name.key()))
        .take(MAX_TAGS_PER_RECORD)
        .collect()
}

pub(super) fn text_of_names<'a>(names: impl Iterator<Item = &'a TagName>) -> String {
    let names: Vec<_> = names.map(TagName::as_str).collect();
    names.join(&format!("{TAG_SEPARATOR} "))
}

/// Gives the tags of a file to what an import records, by their names.
pub(super) struct TagImporter<'a> {
    db: &'a Connection,
    now: &'a str,
    by_name: BTreeMap<String, TagId>,
    count: usize,
    /// The records with tags to give back: asking for each one would be slow.
    deleted: BTreeSet<String>,
}

impl<'a> TagImporter<'a> {
    pub(super) fn new(db: &'a Connection, now: &'a str) -> Result<Self> {
        let tags = Tags::read(db)?.all;
        let count = tags.len();
        // The first of two with the same name.
        let by_name = tags.into_iter().rev();
        let mut deleted = deleted_with_tags::<AssetId>(db)?;
        deleted.extend(deleted_with_tags::<TransactionId>(db)?);
        deleted.extend(deleted_with_tags::<IncomeId>(db)?);
        Ok(Self {
            db,
            now,
            by_name: by_name.map(|tag| (tag.name.key(), tag.id)).collect(),
            count,
            deleted,
        })
    }

    /// Also gives back those it had, if it was deleted. Creates the tags that are new, as long as the
    /// portfolio can have more.
    pub(super) fn add<T: Taggable>(&mut self, record: T, text: Option<&str>) -> Result<()> {
        let had = if self.deleted.contains(&record.to_string()) {
            bring_back_links(self.db, record)?
        } else {
            0
        };
        let names = tag_names(text.unwrap_or_default()).into_iter();
        for name in names.take(MAX_TAGS_PER_RECORD.saturating_sub(had)) {
            let known = self.by_name.get(&name.key()).copied();
            let Some(tag) = known.map_or_else(|| self.create(name), |tag| Ok(Some(tag)))? else {
                continue;
            };
            upsert(self.db, &TagLink { record, tag }, self.now)?;
        }
        Ok(())
    }

    fn create(&mut self, name: TagName) -> Result<Option<TagId>> {
        if self.count >= MAX_TAGS {
            return Ok(None);
        }
        let id = TagId::random();
        self.by_name.insert(name.key(), id);
        self.count += 1;
        insert(self.db, &TagRow::live(&Tag { id, name }), self.now)?;
        Ok(Some(id))
    }
}
