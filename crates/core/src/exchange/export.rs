//! Writes what the user entered, one event after the other.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;
use serde::Serialize;

use super::{
    entry::{Entry, EventKind, Field},
    event::{Event, Place},
    tags::text_of_names,
    text::guard,
};
use crate::{
    Error, Result, Scope, Store,
    domain::{
        Account, Asset, CashEntry, Income, ManualItem, ManualValue, Name, Split, Transaction,
        code_enum,
    },
    manual::read_manual,
    record::select,
    store::{read_cash, read_dated, read_incomes, read_transactions},
    tag::{TagId, TagName, Tags, TagsByRecord},
};

code_enum!(
    /// How a file is written.
    Format {
        /// Commas and decimal points.
        Csv = "csv",
        /// Semicolons and decimal commas, for a spreadsheet of a French system.
        CsvFrench = "csv_fr",
        Json = "json",
    }
);

impl Format {
    /// Of the name of a file.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Csv | Self::CsvFrench => "csv",
            Self::Json => "json",
        }
    }
}

/// Name and version of the JSON format. A change that an older version of the application would
/// misread needs a new number.
pub(super) const JSON_FORMAT: &str = "portfolio-exchange";
pub(super) const JSON_VERSION: u32 = 3;
/// Version of a file without any tag, which a version that knows units sold short reads.
const SHORT_JSON_VERSION: u32 = 2;
/// Version of a file without any of both, which every version of the application reads.
const FIRST_JSON_VERSION: u32 = 1;

/// Tells a spreadsheet that the file is in UTF-8.
const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Serialize)]
struct JsonFile<'a> {
    format: &'a str,
    version: u32,
    accounts: Vec<&'a Entry>,
    /// Manual items too: their kind tells them apart.
    assets: Vec<&'a Entry>,
    events: &'a [Entry],
}

impl Store {
    /// Everything the user entered about accounts, assets and manual items, except prices, rates,
    /// links, and the notes of accounts and assets.
    ///
    /// Only JSON has the accounts, assets and manual items without any event. A CSV table has a
    /// byte order mark, and an apostrophe before the texts that a spreadsheet would run.
    pub fn export(&self, format: Format) -> Result<String> {
        // One read transaction, so that everything belongs together.
        let content = Content::read(&*self.connection.unchecked_transaction()?)?;
        match format {
            Format::Csv => Ok(content.table(',', '.')),
            Format::CsvFrench => Ok(content.table(';', ',')),
            Format::Json => {
                let file = JsonFile {
                    format: JSON_FORMAT,
                    version: content.json_version(),
                    accounts: content.accounts.values().collect(),
                    assets: content.assets.values().collect(),
                    events: &content.events,
                };
                // Texts always can be written.
                serde_json::to_string_pretty(&file).map_err(|_| Error::Overflow)
            }
        }
    }
}

/// The names of the tags of each record.
struct TagTexts {
    names: BTreeMap<TagId, TagName>,
    found: TagsByRecord,
}

impl TagTexts {
    fn read(db: &Connection) -> Result<Self> {
        let tags = Tags::read(db)?;
        let found = tags.by_record(db)?;
        let names = tags.all.into_iter().map(|tag| (tag.id, tag.name));
        Ok(Self {
            names: names.collect(),
            found,
        })
    }

    fn of<T: Ord>(&self, records: &BTreeMap<T, Vec<TagId>>, record: T) -> String {
        let tags = records.get(&record).into_iter().flatten();
        text_of_names(tags.filter_map(|tag| self.names.get(tag)))
    }
}

struct Content {
    /// What describes each account, by identifier.
    accounts: BTreeMap<String, Entry>,
    /// The same for the assets and the manual items.
    assets: BTreeMap<String, Entry>,
    /// By date. They name their account and asset by identifier only.
    events: Vec<Entry>,
}

impl Content {
    fn read(db: &Connection) -> Result<Self> {
        let accounts: Vec<Account> = select(db, "TRUE", &[])?;
        let assets: Vec<Asset> = select(db, "TRUE", &[])?;
        let items = read_manual(db)?;
        let tags = TagTexts::read(db)?;
        let mut events = Vec::new();
        for asset in &assets {
            events.extend(read_dated(db, asset.id)?.iter().map(split));
        }
        let transactions = read_transactions(db, Scope::Portfolio)?;
        events.extend(
            transactions
                .iter()
                .map(|it| trade(it).with(Field::Tags, tags.of(&tags.found.transactions, it.id))),
        );
        let incomes = read_incomes(db, Scope::Portfolio)?;
        events.extend(
            incomes
                .iter()
                .map(|it| income(it).with(Field::Tags, tags.of(&tags.found.incomes, it.id))),
        );
        events.extend(read_cash(db, Scope::Portfolio)?.iter().map(cash));
        events.extend(items.iter().flat_map(|item| &item.values).map(value));
        events.sort_by(|a, b| a.get(Field::Date).cmp(&b.get(Field::Date)));
        let described = assets
            .iter()
            .map(|it| asset(it).with(Field::AssetTags, tags.of(&tags.found.assets, it.id)));
        let described = described.chain(items.iter().map(|item| manual_item(&item.item)));
        Ok(Self {
            accounts: by(Field::AccountId, accounts.iter().map(account)),
            assets: by(Field::AssetId, described),
            events,
        })
    }

    fn json_version(&self) -> u32 {
        let kinds = self
            .events
            .iter()
            .filter_map(|event| event.get(Field::Kind));
        let mut kinds = kinds.filter_map(EventKind::from_code);
        if self.has_tags() {
            JSON_VERSION
        } else if kinds.any(EventKind::is_short) {
            SHORT_JSON_VERSION
        } else {
            FIRST_JSON_VERSION
        }
    }

    fn has_tags(&self) -> bool {
        let has = |entry: &Entry, field| entry.get(field).is_some();
        self.events.iter().any(|event| has(event, Field::Tags))
            || self.assets.values().any(|it| has(it, Field::AssetTags))
    }

    fn table(&self, separator: char, decimal_sign: char) -> String {
        let mut table = String::from(BYTE_ORDER_MARK);
        let has_tags = self.has_tags();
        let columns = Field::ALL.into_iter().filter(|field| match field {
            // The portfolio has nothing to put in this column.
            Field::Isin => false,
            // Nor always in these, and a file without them stays as it always was.
            Field::Tags | Field::AssetTags => has_tags,
            _ => true,
        });
        let columns: Vec<_> = columns.collect();
        let mut write = |cell: &dyn Fn(Field) -> String| {
            let row: Vec<_> = columns.iter().map(|field| cell(*field)).collect();
            table.push_str(&row.join(separator.encode_utf8(&mut [0; 4])));
            table.push_str("\r\n");
        };
        write(&|field| field.code().to_owned());
        for event in &self.events {
            let described = [
                (&self.accounts, Field::AccountId),
                (&self.assets, Field::AssetId),
            ];
            let described = described.map(|(all, id)| all.get(event.get(id)?));
            write(&|field| {
                let mut texts = [Some(event), described[0], described[1]]
                    .into_iter()
                    .flatten();
                let text = texts.find_map(|entry| entry.get(field)).unwrap_or_default();
                if field.is_number() {
                    text.replace('.', &decimal_sign.to_string())
                } else {
                    quoted(&guard(text))
                }
            });
        }
        table
    }
}

fn by(id: Field, entries: impl Iterator<Item = Entry>) -> BTreeMap<String, Entry> {
    let entries = entries.filter_map(|entry| Some((entry.get(id)?.to_owned(), entry)));
    entries.collect()
}

/// Quotes a text for any separator, because a spreadsheet may not use the one of the file.
fn quoted(text: &str) -> String {
    let is_plain = !text.contains(['"', ',', ';', '\t', '|', '\r', '\n']) && text.trim() == text;
    if is_plain {
        text.to_owned()
    } else {
        format!("\"{}\"", text.replace('"', "\"\""))
    }
}

/// The texts of an event without the names of its account and asset, and which these are.
pub(super) fn entry_of(of: &Event) -> (Entry, Place) {
    let place = Place::default();
    match of {
        Event::Trade(it) => {
            let (account, asset) = (Some(it.account), Some(it.asset));
            (
                trade(it),
                Place {
                    account,
                    asset,
                    ..place
                },
            )
        }
        Event::Income(it) => {
            let (account, asset) = (Some(it.account), it.kind.asset());
            (
                income(it),
                Place {
                    account,
                    asset,
                    ..place
                },
            )
        }
        Event::Cash(it) => {
            let account = Some(it.account);
            (cash(it), Place { account, ..place })
        }
        Event::Value(it) => {
            let item = Some(it.item);
            (value(it), Place { item, ..place })
        }
        Event::Split(it) => {
            let asset = Some(it.asset);
            (split(it), Place { asset, ..place })
        }
    }
}

fn account(account: &Account) -> Entry {
    Entry::default()
        .with(Field::Account, account.name.as_str())
        .with(Field::AccountCurrency, account.currency.code())
        .with(Field::AccountId, account.id)
}

fn asset(asset: &Asset) -> Entry {
    let symbol = asset.symbol.as_ref().map_or("", Name::as_str);
    Entry::default()
        .with(Field::Asset, asset.name.as_str())
        .with(Field::Symbol, symbol)
        .with(Field::AssetKind, asset.kind.code())
        .with(Field::AssetCurrency, asset.currency.code())
        .with(Field::AssetId, asset.id)
}

fn manual_item(item: &ManualItem) -> Entry {
    Entry::default()
        .with(Field::Asset, item.name.as_str())
        .with(Field::AssetKind, item.kind.code())
        .with(Field::AssetCurrency, item.currency.code())
        .with(Field::Note, item.note.as_deref().unwrap_or_default())
        .with(Field::AssetId, item.id)
}

fn event(kind: &str, date: Date) -> Entry {
    Entry::default()
        .with(Field::Kind, kind)
        .with(Field::Date, date)
}

fn trade(trade: &Transaction) -> Entry {
    let time = trade.time.map(|time| time.to_string());
    event(trade.kind.code(), trade.date)
        .with(Field::Time, time.unwrap_or_default())
        .with(Field::Quantity, trade.quantity.get())
        .with(Field::Price, trade.unit_price.get())
        .with(Field::Currency, trade.price_currency.code())
        .with(Field::Fee, trade.fee.get())
        .with(Field::FeeCurrency, trade.fee_currency.code())
        .with(Field::Note, trade.note.as_deref().unwrap_or_default())
        .with(Field::Id, trade.id)
        .with(Field::AccountId, trade.account)
        .with(Field::AssetId, trade.asset)
}

fn income(income: &Income) -> Entry {
    let asset = income.kind.asset().map(|asset| asset.to_string());
    event(income.kind.code(), income.date)
        .with(Field::Amount, income.payment.gross().get())
        .with(Field::Tax, income.payment.tax().get())
        .with(Field::Currency, income.currency.code())
        .with(Field::Note, income.note.as_deref().unwrap_or_default())
        .with(Field::Id, income.id)
        .with(Field::AccountId, income.account)
        .with(Field::AssetId, asset.unwrap_or_default())
}

fn cash(entry: &CashEntry) -> Entry {
    event(entry.kind.code(), entry.date)
        .with(Field::Amount, entry.kind.amount())
        .with(Field::Currency, entry.currency.code())
        .with(Field::Note, entry.note.as_deref().unwrap_or_default())
        .with(Field::Id, entry.id)
        .with(Field::AccountId, entry.account)
}

fn value(value: &ManualValue) -> Entry {
    event(EventKind::Value.code(), value.date)
        .with(Field::Amount, value.amount.get())
        .with(Field::AssetId, value.item)
}

fn split(split: &Split) -> Entry {
    event(EventKind::Split.code(), split.date)
        .with(Field::SplitFrom, split.denominator)
        .with(Field::SplitTo, split.numerator)
        .with(Field::AssetId, split.asset)
}
