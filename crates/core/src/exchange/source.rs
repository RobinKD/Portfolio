//! A file to import, before it is understood: a table of any origin, or an export in JSON.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{
    choices::Choices,
    entry::{Entry, Field},
    export::{JSON_FORMAT, JSON_VERSION},
    sheet::{Layout, MAX_CELL, MAX_ROWS, Sheet},
    tags::tag_text,
    text::lines,
    words,
};
use crate::{Error, Result};

/// The content of a file to import.
#[derive(Debug)]
pub struct ImportFile(pub(super) Content);

#[derive(Debug)]
pub(super) enum Content {
    Table(Sheet),
    Export(Export),
}

/// What a JSON file of this application holds.
#[derive(Debug)]
pub(super) struct Export {
    /// Also those without any event.
    pub(super) accounts: Vec<Entry>,
    pub(super) assets: Vec<Entry>,
    /// Each with what describes its account and its asset, like the rows of a table.
    pub(super) events: Vec<Entry>,
}

/// Read first: the rest can have another form in another version.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

type Texts = BTreeMap<String, String>;

#[derive(Deserialize)]
struct Lists {
    accounts: Vec<Texts>,
    assets: Vec<Texts>,
    events: Vec<Texts>,
}

impl ImportFile {
    /// Reads a table with [`Sheet::read`], or the JSON of [`Store::export`](crate::Store::export).
    pub fn read(content: &[u8], layout: Layout) -> Result<Self> {
        let json = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
        if json.trim_ascii_start().starts_with(b"{") {
            return Ok(Self(Content::Export(read_json(json)?)));
        }
        Ok(Self(Content::Table(Sheet::read(content, layout)?)))
    }

    /// The table, unless it is an export in JSON.
    #[must_use]
    pub const fn sheet(&self) -> Option<&Sheet> {
        match &self.0 {
            Content::Table(sheet) => Some(sheet),
            Content::Export(_) => None,
        }
    }

    /// The columns that the header tells.
    #[must_use]
    pub fn proposed_choices(&self) -> Choices {
        let header = self.sheet().and_then(|sheet| sheet.header.as_deref());
        let header = header.unwrap_or_default();
        let columns: BTreeMap<_, _> = words::columns(header).into_iter().collect();
        let amount = columns.get(&Field::Amount);
        let amount = amount.and_then(|column| header.get(*column));
        Choices {
            total_with_fee: amount.is_some_and(|name| words::is_net(name)),
            columns,
            ..Choices::default()
        }
    }
}

fn read_json(content: &[u8]) -> Result<Export> {
    let not_ours = |_| Error::NotATable;
    let header: Header = serde_json::from_slice(content).map_err(not_ours)?;
    if header.format != JSON_FORMAT {
        return Err(Error::NotATable);
    }
    if header.version > JSON_VERSION {
        return Err(Error::NewerExport);
    }
    let file: Lists = serde_json::from_slice(content).map_err(not_ours)?;
    if file.accounts.len() + file.assets.len() + file.events.len() > MAX_ROWS {
        return Err(Error::TooLarge);
    }
    let (accounts, assets) = (entries(file.accounts)?, entries(file.assets)?);
    let mut events = entries(file.events)?;
    for (described, id) in [(&accounts, Field::AccountId), (&assets, Field::AssetId)] {
        let by_id: BTreeMap<_, _> = described
            .iter()
            .filter_map(|entry| Some((entry.get(id)?, entry)))
            .collect();
        for event in &mut events {
            if let Some(description) = event.get(id).and_then(|id| by_id.get(id)) {
                event.complete(description);
            }
        }
    }
    Ok(Export {
        accounts,
        assets,
        events,
    })
}

fn entries(list: Vec<Texts>) -> Result<Vec<Entry>> {
    let entry = |(texts, number): (Texts, u32)| {
        let mut entry = Entry::default();
        for (name, text) in texts {
            if text.chars().nth(MAX_CELL).is_some() {
                return Err(Error::MalformedTable(number));
            }
            if let Some(field) = Field::from_code(&name) {
                let text = if field.is_tags() {
                    tag_text(&text)
                } else {
                    lines(&text)
                };
                entry.set(field, text);
            }
        }
        Ok(entry)
    };
    list.into_iter().zip(1..).map(entry).collect()
}
