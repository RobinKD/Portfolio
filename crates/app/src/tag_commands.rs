//! Commands for tags, and for the notes of accounts and assets.

use std::{collections::BTreeMap, fmt::Display};

use portfolio_core::{
    NoteTarget, NotesByRecord, Tag, TagId, TagName, TagTarget, TagUse, TagsByRecord,
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{ApiError, Portfolio, commands::was_added, data::parse};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Deserialize)]
pub struct TagData {
    id: String,
    name: String,
}

/// A tag with the number of records that have it.
#[derive(Debug, Serialize)]
pub struct TagUseData {
    id: String,
    name: String,
    assets: usize,
    transactions: usize,
    incomes: usize,
}

/// By the identifier of the record. Those without any tag are left out.
#[derive(Debug, Serialize)]
pub struct RecordTagsData {
    assets: BTreeMap<String, Vec<String>>,
    transactions: BTreeMap<String, Vec<String>>,
    incomes: BTreeMap<String, Vec<String>>,
}

/// By the identifier of the record. Those without a note are left out.
#[derive(Debug, Serialize)]
pub struct NotesData {
    accounts: BTreeMap<String, String>,
    assets: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaggedKind {
    Asset,
    Transaction,
    Income,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotedKind {
    Account,
    Asset,
}

impl TryFrom<TagData> for Tag {
    type Error = ApiError;

    fn try_from(tag: TagData) -> Result<Self> {
        Ok(Self {
            id: parse(&tag.id, "tag")?,
            name: TagName::new(&tag.name)?,
        })
    }
}

impl From<TagUse> for TagUseData {
    fn from(used: TagUse) -> Self {
        Self {
            id: used.tag.id.to_string(),
            name: used.tag.name.as_str().to_owned(),
            assets: used.assets,
            transactions: used.transactions,
            incomes: used.incomes,
        }
    }
}

impl From<TagsByRecord> for RecordTagsData {
    fn from(tags: TagsByRecord) -> Self {
        Self {
            assets: by_text(tags.assets, texts),
            transactions: by_text(tags.transactions, texts),
            incomes: by_text(tags.incomes, texts),
        }
    }
}

impl From<NotesByRecord> for NotesData {
    fn from(notes: NotesByRecord) -> Self {
        Self {
            accounts: by_text(notes.accounts, |note| note),
            assets: by_text(notes.assets, |note| note),
        }
    }
}

fn by_text<K: Display, V, T>(values: BTreeMap<K, V>, data: fn(V) -> T) -> BTreeMap<String, T> {
    let values = values.into_iter();
    values
        .map(|(id, value)| (id.to_string(), data(value)))
        .collect()
}

fn texts(tags: Vec<TagId>) -> Vec<String> {
    tags.iter().map(ToString::to_string).collect()
}

/// All tags, by name.
#[command(async)]
pub fn tags(portfolio: State<'_, Portfolio>) -> Result<Vec<TagUseData>> {
    portfolio.with(|store| Ok(store.tags()?.into_iter().map(TagUseData::from).collect()))
}

/// Creates or renames a tag.
#[command(async)]
pub fn save_tag(portfolio: State<'_, Portfolio>, tag: TagData, is_new: bool) -> Result<()> {
    let tag = Tag::try_from(tag)?;
    portfolio.with(|store| {
        if !is_new {
            return Ok(store.rename_tag(&tag)?);
        }
        if !was_added(store.tag(tag.id), &tag)? {
            store.add_tag(&tag)?;
        }
        Ok(())
    })
}

/// Gives `into` to what has `from`, which is then deleted.
#[command(async)]
pub fn join_tags(portfolio: State<'_, Portfolio>, from: &str, into: &str) -> Result<()> {
    let (from, into) = (parse(from, "tag")?, parse(into, "tag")?);
    portfolio.with(|store| Ok(store.join_tags(from, into)?))
}

#[command(async)]
pub fn delete_tag(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "tag")?;
    portfolio.with(|store| Ok(store.delete_tag(id)?))
}

/// The tags of everything that has some, each time by name.
#[command(async)]
pub fn record_tags(portfolio: State<'_, Portfolio>) -> Result<RecordTagsData> {
    portfolio.with(|store| Ok(store.tags_by_record()?.into()))
}

/// Changes the tags of a record from the `known` ones to these. What something else changed since
/// the interface read the known ones stays.
#[command(async)]
pub fn set_tags(
    portfolio: State<'_, Portfolio>,
    kind: TaggedKind,
    id: &str,
    known: Vec<String>,
    tags: Vec<String>,
) -> Result<()> {
    let target = match kind {
        TaggedKind::Asset => TagTarget::Asset(parse(id, "asset")?),
        TaggedKind::Transaction => TagTarget::Transaction(parse(id, "transaction")?),
        TaggedKind::Income => TagTarget::Income(parse(id, "income")?),
    };
    let ids = |tags: Vec<String>| -> Result<Vec<TagId>> {
        let ids = tags.iter().map(|tag| parse(tag, "tag"));
        ids.collect()
    };
    let (known, tags) = (ids(known)?, ids(tags)?);
    portfolio.with(|store| Ok(store.change_tags(target, &known, &tags)?))
}

#[command(async)]
pub fn notes(portfolio: State<'_, Portfolio>) -> Result<NotesData> {
    portfolio.with(|store| Ok(store.notes()?.into()))
}

/// Replaces the note of an account or asset. An empty one removes it.
#[command(async)]
pub fn set_note(
    portfolio: State<'_, Portfolio>,
    kind: NotedKind,
    id: &str,
    note: &str,
) -> Result<()> {
    let target = match kind {
        NotedKind::Account => NoteTarget::Account(parse(id, "account")?),
        NotedKind::Asset => NoteTarget::Asset(parse(id, "asset")?),
    };
    portfolio.with(|store| Ok(store.set_note(target, note)?))
}
