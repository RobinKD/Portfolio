//! What an import would do, row by row, before anything is written.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rusqlite::Connection;
use serde::Serialize;

use super::{
    Detected,
    choices::{Choices, Meaning},
    entry::{Entry, EventKind, Field},
    event::{Cause, Event, Place, Reader, Refusal},
    export::entry_of,
    holdings::refuse_uncovered,
    known::Known,
    moment::DateOrder,
    number::{DecimalSign, WrittenNumber},
    party::{Destination, Entity, Parties},
    sheet::Sheet,
    source::{Content, ImportFile},
    tags::{tag_names, text_of_names},
    text::one_line,
    words,
};
use crate::{
    Result,
    domain::{Account, AccountId, Asset, AssetId, AssetKind, ManualItem, ManualItemId},
};

/// More kinds than this are no kinds: another column was chosen.
const MAX_KINDS: usize = 100;

/// What happens to a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Add,
    /// By the choices of the user.
    LeftOut,
    /// One that looks the same is already there. The user can still add it.
    Duplicate,
    /// It could be added, but may not be what the file means, or be there already. The user can
    /// still add it.
    Doubtful(Refusal),
    /// It is already there.
    Present,
    /// It is already there, but not like this. The portfolio keeps its own.
    Different,
    Refused(Refusal),
}

impl Status {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::LeftOut => "left_out",
            Self::Duplicate => "duplicate",
            Self::Doubtful(_) => "doubtful",
            Self::Present => "present",
            Self::Different => "different",
            Self::Refused(_) => "refused",
        }
    }
}

/// One row of the file, or one event of an export.
#[derive(Debug)]
pub(super) struct Row {
    number: u32,
    pub(super) entry: Entry,
    kind: Option<EventKind>,
    /// Positions among the accounts, and among the assets or the manual items.
    account: Option<usize>,
    asset: Option<usize>,
    pub(super) event: Option<Event>,
    pub(super) doubt: Option<Refusal>,
    pub(super) status: Status,
}

/// A row as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRow {
    /// Of its first line in the file, or its rank in an export.
    pub number: u32,
    /// The code of its [`Status`].
    pub status: &'static str,
    /// Also the reason of a doubt.
    pub refusal: Option<Refusal>,
    /// Whether the texts are dates, decimals and codes. Otherwise, they are those of the file.
    pub is_read: bool,
    /// Whether the user can add it or leave it out.
    pub is_optional: bool,
    texts: Entry,
}

/// A text of the file that tells the kind of its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KindFound {
    /// Names it in the [`Choices`].
    pub key: String,
    pub text: String,
    pub rows: usize,
    /// `None` if the user has to tell.
    pub meaning: Option<Meaning>,
}

/// An account or asset of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartyFound {
    /// Names it in the [`Choices`].
    pub key: String,
    pub name: String,
    pub symbol: Option<String>,
    pub isin: Option<String>,
    pub rows: usize,
    /// `new`, `leave_out` or the identifier of the one of the portfolio.
    pub target: String,
    /// The identifier it gets if it is created, so that the next file finds it by any name.
    pub created: Option<String>,
    /// Of a new asset.
    pub kind: Option<AssetKind>,
}

/// An import that waits for the confirmation of the user.
#[derive(Debug)]
pub struct Plan {
    pub(super) known: Known,
    pub(super) rows: Vec<Row>,
    pub(super) new_items: Vec<ManualItem>,
    /// What the file shows about its dates and numbers. The [`Choices`] tell the rest.
    pub dates: Detected<DateOrder>,
    pub numbers: Detected<DecimalSign>,
    pub kinds: Vec<KindFound>,
    pub accounts: Vec<PartyFound>,
    pub assets: Vec<PartyFound>,
    pub new_accounts: Vec<Account>,
    pub new_assets: Vec<Asset>,
    /// The texts with the tags of assets to create. An asset that is already there keeps its own.
    pub(super) asset_tags: BTreeMap<AssetId, String>,
    /// What the file does not tell for all its rows, or for all it creates: the kind, the account,
    /// the currency, or the kind of an asset. The [`Choices`] have a value for them.
    pub untold: BTreeSet<Field>,
}

impl Plan {
    /// `db` is in a transaction, so that everything belongs together.
    pub(super) fn of(
        file: &ImportFile,
        choices: &Choices,
        db: &Connection,
        last_day: Date,
    ) -> Result<Self> {
        let known = Known::read(db)?;
        let texts = Texts::of(file, choices);
        // What the file shows wins: a choice remembered from another one can be wrong here.
        let reader = Reader::new(
            choices,
            texts.dates.sure().or(choices.dates),
            texts.numbers.sure().or(choices.numbers),
            last_day,
        );
        let mut rows = texts.rows;
        let mut kinds = Kinds::default();
        let mut accounts = Parties::of::<Account>();
        let mut assets = Parties::of::<Asset>();
        let mut items = Parties::of::<ManualItem>();
        texts.accounts.iter().for_each(|entry| accounts.list(entry));
        for entry in texts.assets {
            // Without a value, it would say nothing.
            if !is_manual_item(entry) {
                assets.list(entry);
            }
        }

        let mut untold = BTreeSet::new();
        for row in rows.iter_mut().filter(|row| row.status == Status::Add) {
            // Such as the row of the totals: the user has nothing to tell about it.
            if let Some(refusal) = reader.unusable_date(&row.entry) {
                row.status = Status::Refused(refusal);
                continue;
            }
            match row.find_kind(&mut kinds, reader, choices, &mut untold) {
                Ok(Some(kind)) => row.kind = Some(kind),
                Ok(None) => row.status = Status::LeftOut,
                Err(refusal) => row.status = Status::Refused(refusal),
            }
            let Some(kind) = row.kind else { continue };
            let currency = reader.stated_currency(&row.entry, kind).ok().flatten();
            if currency.is_none() && kind != EventKind::Split && kind != EventKind::Value {
                untold.insert(Field::Currency);
            }
            let currency = currency.or(choices.currency);
            if kind.has_account() {
                if row.entry.get(Field::Account).is_none()
                    && row.entry.get(Field::AccountId).is_none()
                {
                    untold.insert(Field::Account);
                    let name = choices.account_name.as_deref().unwrap_or_default();
                    row.entry.set(Field::Account, one_line(name));
                }
                row.account = accounts.add(&row.entry, currency);
            }
            row.asset = match kind {
                EventKind::Value => items.add(&row.entry, currency),
                // Banks describe the interest of an account in the column of the assets.
                EventKind::Interest if !row.entry.has_asset_code() => None,
                kind if kind.has_asset() => assets.add(&row.entry, currency),
                _ => None,
            };
        }

        let accounts_to = accounts.destinations::<Account>(&known, choices);
        let assets_to = assets.destinations::<Asset>(&known, choices);
        let items_to = items.destinations::<ManualItem>(&known, choices);
        if assets.lack(&assets_to, Field::AssetKind) {
            untold.insert(Field::AssetKind);
        }
        let account = choices.account;
        let account = account.filter(|id| known.accounts.iter().any(|known| known.id == *id));
        for row in rows.iter_mut().filter(|row| row.status == Status::Add) {
            let Some(kind) = row.kind else { continue };
            let read = row.place(kind, account, &accounts_to, &assets_to, &items_to);
            let read = read.and_then(|place| {
                let event = reader.event(&row.entry, kind, place);
                event.map_err(Status::Refused)
            });
            // The values of an item have no currency of their own.
            let stated = reader.stated_currency(&row.entry, kind);
            let item = item_at(&items_to, row.asset, &known.items);
            let read = match (&read, stated) {
                (Ok(Event::Value(_)), stated)
                    if !matches!(stated, Ok(None))
                        && stated != Ok(item.map(|item| item.currency)) =>
                {
                    let refusal = Refusal::of(Cause::Invalid, Field::Currency);
                    Err(Status::Refused(refusal))
                }
                _ => read,
            };
            match read {
                Ok(event) => {
                    row.doubt = reader.doubt(&row.entry, &event);
                    row.event = Some(event);
                }
                Err(status) => row.status = status,
            }
        }
        choose_rows(&mut rows, &known, choices);
        refuse_uncovered(&mut rows, &known);

        let added = || rows.iter().filter(|row| row.status == Status::Add);
        let accounts_needed = added().filter_map(|row| row.account).collect();
        let is_value = |row: &&Row| row.kind == Some(EventKind::Value);
        let items_needed = added()
            .filter(is_value)
            .filter_map(|row| row.asset)
            .collect();
        let assets_needed = added().filter(|row| !is_value(row));
        let assets_needed = assets_needed.filter_map(|row| row.asset).collect();
        Ok(Self {
            dates: texts.dates,
            numbers: texts.numbers,
            kinds: kinds.found,
            accounts: accounts.shown(&accounts_to, AccountId::to_string, |_| None),
            assets: assets.shown(&assets_to, AssetId::to_string, |asset| Some(asset.kind)),
            asset_tags: assets.texts_of_new(&assets_to, Field::AssetTags),
            new_accounts: accounts.new_ones(accounts_to, &accounts_needed),
            new_assets: assets.new_ones(assets_to, &assets_needed),
            new_items: items.new_ones(items_to, &items_needed),
            untold,
            known,
            rows,
        })
    }

    /// Number of rows with each [`Status`], by its code.
    #[must_use]
    pub fn counts(&self) -> BTreeMap<&'static str, usize> {
        let mut counts = BTreeMap::new();
        for row in &self.rows {
            *counts.entry(row.status.code()).or_default() += 1;
        }
        counts
    }

    /// The rows from `start` on, at most `count`, all of them or those with this status.
    #[must_use]
    pub fn rows(&self, status: Option<&str>, start: usize, count: usize) -> Vec<ShownRow> {
        let rows = self.rows.iter();
        let rows = rows.filter(|row| status.is_none_or(|status| row.status.code() == status));
        rows.skip(start)
            .take(count)
            .map(|row| self.show(row))
            .collect()
    }

    fn show(&self, row: &Row) -> ShownRow {
        let read = row.event.as_ref().map(|event| {
            let (mut texts, place) = entry_of(event);
            let account = |id: AccountId| {
                let mut all = self.known.accounts.iter().chain(&self.new_accounts);
                all.find(|account| account.id == id)
                    .map(|account| account.name.as_str())
            };
            let asset = |id: AssetId| {
                let mut all = self.known.assets.iter().chain(&self.new_assets);
                all.find(|asset| asset.id == id)
                    .map(|asset| asset.name.as_str())
            };
            let item = |id: ManualItemId| {
                let mut all = self.known.items.iter().chain(&self.new_items);
                all.find(|item| item.id == id)
                    .map(|item| item.name.as_str())
            };
            // What is not added is not created either: it keeps the name in the file.
            let file = |field| row.entry.get(field);
            let name = place
                .account
                .and_then(|id| account(id).or(file(Field::Account)));
            texts.set(Field::Account, name.unwrap_or_default());
            let name = place.asset.and_then(|id| asset(id).or(file(Field::Asset)));
            let name = name.or_else(|| place.item.and_then(|id| item(id).or(file(Field::Asset))));
            texts.set(Field::Asset, name.unwrap_or_default());
            if matches!(event, Event::Trade(_) | Event::Income(_)) {
                let tags = tag_names(file(Field::Tags).unwrap_or_default());
                texts.set(Field::Tags, text_of_names(tags.iter()));
            }
            texts
        });
        ShownRow {
            number: row.number,
            status: row.status.code(),
            refusal: match row.status {
                Status::Refused(cause) | Status::Doubtful(cause) => Some(cause),
                _ => None,
            },
            is_read: read.is_some(),
            is_optional: row.event.is_some()
                && matches!(
                    row.status,
                    Status::Add | Status::LeftOut | Status::Duplicate | Status::Doubtful(_)
                ),
            texts: read.unwrap_or_else(|| row.entry.clone()),
        }
    }
}

impl Row {
    fn new((entry, number): (Entry, u32)) -> Self {
        Self {
            number,
            entry,
            kind: None,
            account: None,
            asset: None,
            event: None,
            doubt: None,
            status: Status::Add,
        }
    }

    /// `None` for a kind to leave out.
    fn find_kind(
        &self,
        kinds: &mut Kinds,
        reader: Reader,
        choices: &Choices,
        untold: &mut BTreeSet<Field>,
    ) -> std::result::Result<Option<EventKind>, Refusal> {
        let meaning = match self.entry.get(Field::Kind) {
            Some(text) => {
                let meaning = kinds.meaning(text, choices);
                meaning.ok_or(Refusal::of(Cause::Invalid, Field::Kind))?
            }
            None => {
                untold.insert(Field::Kind);
                let missing = Refusal::of(Cause::Missing, Field::Kind);
                choices.default_kind.ok_or(missing)?
            }
        };
        reader.kind(&self.entry, meaning)
    }

    fn place(
        &self,
        kind: EventKind,
        account: Option<AccountId>,
        accounts: &[Destination<Account>],
        assets: &[Destination<Asset>],
        items: &[Destination<ManualItem>],
    ) -> std::result::Result<Place, Status> {
        let is_value = kind == EventKind::Value;
        Ok(Place {
            account: at(accounts, self.account)?.or(account),
            asset: at(assets, self.asset.filter(|_| !is_value))?,
            item: at(items, self.asset.filter(|_| is_value))?,
        })
    }
}

fn at<T: Entity>(
    destinations: &[Destination<T>],
    position: Option<usize>,
) -> std::result::Result<Option<T::Id>, Status> {
    let to = position.and_then(|position| destinations.get(position));
    to.map(Destination::id).transpose()
}

fn item_at<'a>(
    items: &'a [Destination<ManualItem>],
    position: Option<usize>,
    known: &'a [ManualItem],
) -> Option<&'a ManualItem> {
    match items.get(position?)? {
        Destination::Existing(id) => known.iter().find(|item| item.id == *id),
        Destination::New(_, new) => new.as_ref().ok(),
        Destination::LeaveOut => None,
    }
}

/// Leaves out what the user left out and what is already there.
fn choose_rows(rows: &mut [Row], known: &Known, choices: &Choices) {
    for row in rows.iter_mut().filter(|row| row.status == Status::Add) {
        if choices.rows.get(&row.number) == Some(&false) {
            row.status = Status::LeftOut;
        }
    }
    known.compare(rows);
    for row in rows
        .iter_mut()
        .filter(|row| row.status == Status::Duplicate)
    {
        if choices.rows.get(&row.number) == Some(&true) {
            row.status = Status::Add;
        }
    }
    let is_accepted = |row: &Row| choices.doubtful || choices.rows.get(&row.number) == Some(&true);
    for row in rows.iter_mut().filter(|row| row.status == Status::Add) {
        if let Some(doubt) = row.doubt.filter(|_| !is_accepted(row)) {
            row.status = Status::Doubtful(doubt);
        }
    }
}

/// The kinds of the file, by the words of their text.
#[derive(Default)]
struct Kinds {
    found: Vec<KindFound>,
    positions: BTreeMap<String, usize>,
}

impl Kinds {
    fn meaning(&mut self, text: &str, choices: &Choices) -> Option<Meaning> {
        // Of an unknown sign, such as a plus, no word is left.
        let key = Some(words::fold(text)).filter(|key| !key.is_empty());
        let key = key.unwrap_or_else(|| text.to_owned());
        if let Some(found) = self
            .positions
            .get(&key)
            .and_then(|at| self.found.get_mut(*at))
        {
            found.rows += 1;
            return found.meaning;
        }
        let chosen = choices.kinds.get(&key).copied();
        let meaning = chosen.or_else(|| words::kind(text).map(Meaning::Kind));
        if self.found.len() < MAX_KINDS {
            self.positions.insert(key.clone(), self.found.len());
            self.found.push(KindFound {
                key,
                text: one_line(text),
                rows: 1,
                meaning,
            });
        }
        meaning
    }
}

/// The rows of a file, and how their texts are read.
struct Texts<'a> {
    rows: Vec<Row>,
    dates: Detected<DateOrder>,
    numbers: Detected<DecimalSign>,
    /// What an export describes, also without events.
    accounts: &'a [Entry],
    assets: &'a [Entry],
}

impl<'a> Texts<'a> {
    fn of(file: &'a ImportFile, choices: &Choices) -> Self {
        match &file.0 {
            Content::Table(sheet) => Self::of_table(sheet, choices),
            Content::Export(export) => Self {
                rows: export
                    .events
                    .iter()
                    .cloned()
                    .zip(1..)
                    .map(Row::new)
                    .collect(),
                dates: Detected::Irrelevant,
                numbers: Detected::Sure(DecimalSign::Point),
                accounts: &export.accounts,
                assets: &export.assets,
            },
        }
    }

    fn of_table(sheet: &Sheet, choices: &Choices) -> Self {
        let columns = |wanted: fn(Field) -> bool| -> Vec<usize> {
            let columns = choices.columns.iter();
            let columns = columns.filter(|(field, _)| wanted(**field));
            columns.map(|(_, column)| *column).collect()
        };
        let cells = |columns: Vec<usize>| {
            columns.into_iter().flat_map(|column| {
                let cells = sheet.rows.iter().map(move |row| row.cells.get(column));
                cells.flatten().map(String::as_str)
            })
        };
        let numbers = || cells(columns(Field::is_number));
        let numbers = match DecimalSign::detect(numbers()) {
            Detected::Ambiguous => own_sign(sheet, numbers()),
            detected => detected,
        };
        let dates = DateOrder::detect(cells(columns(|field| field == Field::Date)));
        // "Fee (EUR)" says it once for all its cells.
        let header = sheet.header.as_deref().unwrap_or_default();
        let columns = choices.columns.iter().map(|(field, column)| {
            let name = header.get(*column).filter(|_| field.is_number());
            (
                *field,
                *column,
                name.and_then(|name| words::currency_in(name)),
            )
        });
        let columns: Vec<_> = columns.collect();
        let rows = sheet.rows.iter().map(|line| {
            let mut entry = Entry::default();
            for (field, column, currency) in &columns {
                if field.is_tags() {
                    let text = sheet.tags_in(line, *column);
                    entry.set(*field, text.unwrap_or_default());
                    continue;
                }
                let Some(text) = line.cells.get(*column) else {
                    continue;
                };
                let number = currency.zip(WrittenNumber::new(text));
                match number.filter(|(_, number)| number.currency.is_none()) {
                    Some((currency, _)) => entry.set(*field, format!("{text} {}", currency.code())),
                    None => entry.set(*field, text.as_str()),
                }
            }
            let mut row = Row::new((entry, line.number));
            // Its cells may be those of other columns.
            if line
                .cells
                .iter()
                .skip(sheet.width)
                .any(|cell| !cell.is_empty())
            {
                row.status = Status::Refused(Refusal::new(Cause::TooManyCells));
            }
            row
        });
        Self {
            rows: rows.collect(),
            dates,
            numbers,
            accounts: &[],
            assets: &[],
        }
    }
}

/// Our own tables never separate thousands, and their separator tells the decimal sign. If any
/// number has the other sign, another application wrote the table again.
fn own_sign<'a>(
    sheet: &Sheet,
    mut numbers: impl Iterator<Item = &'a str>,
) -> Detected<DecimalSign> {
    let header = sheet.header.as_deref().unwrap_or_default();
    let ours = [Field::Date, Field::Kind, Field::AccountId, Field::AssetId];
    let is_ours = ours
        .iter()
        .all(|field| header.iter().any(|name| name == field.code()));
    let (sign, other) = match sheet.separator {
        ',' => (DecimalSign::Point, ','),
        ';' => (DecimalSign::Comma, '.'),
        _ => return Detected::Ambiguous,
    };
    if is_ours && !numbers.any(|number| number.contains(other)) {
        Detected::Sure(sign)
    } else {
        Detected::Ambiguous
    }
}

fn is_manual_item(description: &Entry) -> bool {
    let kind = description.get(Field::AssetKind);
    kind.is_some_and(|kind| crate::domain::ItemKind::from_code(kind).is_some())
}
