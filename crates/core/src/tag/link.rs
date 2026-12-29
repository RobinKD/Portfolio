//! Rows of the tags, of their links and of the notes.

use std::{
    collections::BTreeMap,
    fmt::{Debug, Display},
    str::FromStr,
};

use rusqlite::types::Value;

use super::{MAX_NOTE, Tag, TagId, TagName};
use crate::{
    Error, Result,
    domain::{AccountId, AssetId, IncomeId, TransactionId},
    record::{Fields, Record},
};

/// A tag as it is stored, deleted ones included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TagRow {
    pub(crate) tag: Tag,
    /// The tag that has its records now. If it is live all the same, a merge
    /// [brought it back](crate::Merge).
    pub(crate) joined_into: Option<TagId>,
}

impl TagRow {
    pub(crate) fn live(tag: &Tag) -> Self {
        Self {
            tag: tag.clone(),
            joined_into: None,
        }
    }
}

impl Record for TagRow {
    const TABLE: &'static str = "tag";
    const COLUMNS: &'static [&'static str] = &["id", "name", "joined_into"];
    const OPTIONAL: bool = true;

    fn values(&self) -> Vec<Value> {
        vec![
            self.tag.id.to_string().into(),
            self.tag.name.as_str().to_owned().into(),
            self.joined_into.map(|tag| tag.to_string()).into(),
        ]
    }

    // What is refused here disappears from restored backups and merges. So a change of what
    // `TagName` accepts, or of the characters it hides, needs a new version of the schema.
    fn read(fields: &Fields<'_>) -> Result<Self> {
        let name = |text: &str| {
            let name = TagName::new(text).ok()?;
            (name.as_str() == text).then_some(name)
        };
        Ok(Self {
            tag: Tag {
                id: fields.id(0)?,
                name: fields.get(1, name)?,
            },
            joined_into: fields.optional(2, |text| text.parse().ok())?,
        })
    }
}

/// The live tag that each tag is now, if there is one: itself, or the one it was joined into, which
/// can have been joined too. Each row comes with whether it is live.
pub(crate) fn resolved<'a>(
    rows: impl Iterator<Item = (&'a TagRow, bool)>,
) -> BTreeMap<TagId, TagId> {
    let next: BTreeMap<_, _> = rows
        .map(|(row, is_live)| {
            let id = row.tag.id;
            // One that is joined into itself, in a file made to harm, is not live for that.
            let into = row.joined_into.filter(|into| *into != id);
            (id, if is_live { Some(id) } else { into })
        })
        .collect();
    let mut found: BTreeMap<TagId, Option<TagId>> = BTreeMap::new();
    for &start in next.keys() {
        let mut path = Vec::new();
        let mut at = start;
        let end = loop {
            if let Some(known) = found.get(&at) {
                break *known;
            }
            // For now: a file that was made to harm can lead back here.
            found.insert(at, None);
            path.push(at);
            match next.get(&at).copied().flatten() {
                Some(next) if next == at => break Some(at),
                Some(next) => at = next,
                None => break None,
            }
        };
        found.extend(path.into_iter().map(|tag| (tag, end)));
    }
    let found = found.into_iter();
    found.filter_map(|(tag, end)| Some((tag, end?))).collect()
}

/// The identifier of something that can have tags.
pub(crate) trait Taggable: Copy + Ord + Debug + Display + FromStr {
    const TABLE: &'static str;
    const COLUMNS: &'static [&'static str];
}

impl Taggable for AssetId {
    const TABLE: &'static str = "asset_tag";
    const COLUMNS: &'static [&'static str] = &["asset_id", "tag_id"];
}

impl Taggable for TransactionId {
    const TABLE: &'static str = "transaction_tag";
    const COLUMNS: &'static [&'static str] = &["transaction_id", "tag_id"];
}

impl Taggable for IncomeId {
    const TABLE: &'static str = "income_tag";
    const COLUMNS: &'static [&'static str] = &["income_id", "tag_id"];
}

/// Says that a record has a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TagLink<T> {
    pub(crate) record: T,
    /// Can have been joined into another one since.
    pub(crate) tag: TagId,
}

impl<T: Taggable> Record for TagLink<T> {
    const TABLE: &'static str = T::TABLE;
    const COLUMNS: &'static [&'static str] = T::COLUMNS;
    const OPTIONAL: bool = true;

    fn values(&self) -> Vec<Value> {
        vec![self.record.to_string().into(), self.tag.to_string().into()]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            record: fields.id(0)?,
            tag: fields.id(1)?,
        })
    }
}

/// The identifier of something whose note has a table of its own.
pub(crate) trait Noted: Copy + Ord + Debug + Display + FromStr {
    const TABLE: &'static str;
    const COLUMNS: &'static [&'static str];
}

impl Noted for AccountId {
    const TABLE: &'static str = "account_note";
    const COLUMNS: &'static [&'static str] = &["account_id", "note"];
}

impl Noted for AssetId {
    const TABLE: &'static str = "asset_note";
    const COLUMNS: &'static [&'static str] = &["asset_id", "note"];
}

/// The note of an account or asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notes<T> {
    pub(crate) of: T,
    pub(crate) text: String,
}

impl<T> Notes<T> {
    pub(crate) fn new(of: T, text: &str) -> Result<Self> {
        if text.trim().is_empty() || text.chars().nth(MAX_NOTE).is_some() {
            return Err(Error::NoteTooLong);
        }
        let text = text.to_owned();
        Ok(Self { of, text })
    }
}

impl<T: Noted> Record for Notes<T> {
    const TABLE: &'static str = T::TABLE;
    const COLUMNS: &'static [&'static str] = T::COLUMNS;
    const OPTIONAL: bool = true;

    fn values(&self) -> Vec<Value> {
        vec![self.of.to_string().into(), self.text.clone().into()]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let of = fields.id(0)?;
        fields.get(1, |text| Self::new(of, text).ok())
    }
}
