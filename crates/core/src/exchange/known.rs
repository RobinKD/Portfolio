//! What the portfolio holds before an import, to recognise what a file repeats.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use super::{
    entry::{EventKind, Field},
    event::{Cause, Event, Refusal},
    plan::{Row, Status},
};
use crate::{
    Result, Scope,
    dividend::PAID_WITHIN,
    domain::{
        Account, AccountId, Asset, AssetId, CashKind, Currency, ManualItem, ManualItemId, Split,
        Transaction,
    },
    manual::read_manual,
    market::{Link, is_same},
    record::select,
    store::{read_cash, read_dated, read_incomes, read_transactions},
};

/// Everything a plan depends on: it holds as long as this stays the same.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Known {
    pub(super) accounts: Vec<Account>,
    pub(super) assets: Vec<Asset>,
    pub(super) items: Vec<ManualItem>,
    pub(super) transactions: Vec<Transaction>,
    pub(super) splits: BTreeMap<AssetId, Vec<Split>>,
    links: Vec<Link>,
    events: Events,
}

/// Account, kind, asset, day, amounts and currency.
type Look = (
    AccountId,
    &'static str,
    Option<AssetId>,
    Date,
    [Decimal; 2],
    Currency,
);

/// How many events of the portfolio look the same.
type Looks = BTreeMap<Look, usize>;

/// What stays the same in an event with another date or price: account, kind, asset, and quantity or
/// amount. That of a dividend can be before or after tax.
type Likeness = (AccountId, &'static str, Option<AssetId>, Option<Decimal>);

const SIMILAR: Refusal = Refusal::of(Cause::Similar, Field::Date);
/// Between the days that two sources give to one event.
const SAME_DAYS: i32 = 3;

/// The day of what there is one of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum DayOf {
    Balance(AccountId, Currency, Date),
    Value(ManualItemId, Date),
    Split(AssetId, Date),
}

/// Events by their identifier, their day and their look.
#[derive(Debug, Default, PartialEq, Eq)]
struct Events {
    by_id: BTreeMap<String, Event>,
    by_day: BTreeMap<DayOf, Event>,
    looks: Looks,
}

impl Known {
    /// `db` is in a transaction, so that everything belongs together.
    pub(super) fn read(db: &Connection) -> Result<Self> {
        let assets: Vec<Asset> = select(db, "TRUE ORDER BY name, id", &[])?;
        let mut splits = BTreeMap::new();
        for asset in &assets {
            splits.insert(asset.id, read_dated::<Split>(db, asset.id)?);
        }
        let transactions = read_transactions(db, Scope::Portfolio)?;
        let items = read_manual(db)?;
        let mut events = Events::default();
        let trades = transactions.iter().cloned().map(Event::Trade);
        let incomes = read_incomes(db, Scope::Portfolio)?.into_iter();
        let cash = read_cash(db, Scope::Portfolio)?.into_iter();
        let values = items.iter().flat_map(|item| &item.values);
        trades
            .chain(incomes.map(Event::Income))
            .chain(cash.map(Event::Cash))
            .chain(values.copied().map(Event::Value))
            .chain(splits.values().flatten().copied().map(Event::Split))
            .for_each(|event| events.add(event));
        Ok(Self {
            accounts: select(db, "TRUE ORDER BY name, id", &[])?,
            assets,
            items: items.into_iter().map(|item| item.item).collect(),
            transactions,
            splits,
            links: select(db, "TRUE", &[])?,
            events,
        })
    }

    /// The symbol, at the source too, can be an ISIN, perhaps with the exchange after it.
    pub(super) fn asset_names(&self) -> impl Iterator<Item = (AssetId, Field, String)> {
        let symbols = self.assets.iter();
        let symbols = symbols.filter_map(|asset| Some((asset.id, asset.symbol.as_ref()?)));
        let links = self
            .links
            .iter()
            .map(|link| (link.asset, &link.listing.symbol));
        let symbols = symbols.chain(links).flat_map(|(id, symbol)| {
            let whole = symbol.as_str();
            let short = whole.split('.').next().unwrap_or(whole);
            let isin = is_isin(short).then_some((id, Field::Isin, short.to_owned()));
            isin.into_iter()
                .chain([(id, Field::Symbol, whole.to_owned())])
        });
        let names = self.assets.iter().flat_map(|asset| {
            [
                (asset.id, Field::AssetId, asset.id.to_string()),
                (asset.id, Field::Asset, asset.name.as_str().to_owned()),
            ]
        });
        names.chain(symbols)
    }

    /// Compares the rows that could be added with the portfolio, and with each other.
    pub(super) fn compare(&self, rows: &mut [Row]) {
        let events = &self.events;
        // What has the identifier of a row stands for this one, not for another that looks the same.
        let mut looks = events.looks.clone();
        for event in rows.iter().filter_map(|row| row.event.as_ref()) {
            let same = id_of(event).and_then(|id| events.by_id.get(&id));
            if let Some(look) = same.and_then(look) {
                take(&mut looks, &look);
            }
        }
        let mut ids = BTreeSet::new();
        let mut days = BTreeMap::new();
        for row in rows.iter_mut().filter(|row| row.status == Status::Add) {
            if let Some(event) = &row.event {
                row.status = events.compare(event, &mut looks, &mut ids, &mut days);
            }
        }
        self.doubt_similar(rows, &looks);
    }

    /// Points out the row that each event left in `looks` can be, such as one entered by hand on
    /// the next day. No other row stands for these events.
    fn doubt_similar(&self, rows: &mut [Row], looks: &Looks) {
        let mut candidates = BTreeMap::<Likeness, BTreeMap<Date, Vec<usize>>>::new();
        for (index, row) in rows.iter_mut().enumerate() {
            // One left out by the user can be the one, too.
            let Some(event) = row
                .event
                .as_ref()
                .filter(|_| matches!(row.status, Status::Add | Status::LeftOut))
            else {
                continue;
            };
            if let Event::Split(split) = event {
                let known = self.splits.get(&split.asset);
                if known.is_some_and(|known| known.iter().any(|known| is_same(known, split))) {
                    row.doubt = Some(SIMILAR);
                }
            } else if let Some(look) = look(event) {
                let (likeness, date) = likeness(&look);
                let days = candidates.entry(likeness).or_default();
                days.entry(date).or_default().push(index);
            }
        }
        for (look, count) in looks {
            let (likeness, date) = likeness(look);
            let Some(days) = candidates.get_mut(&likeness) else {
                continue;
            };
            let dividends = [EventKind::Dividend, EventKind::OwedDividend];
            let after = if dividends.iter().any(|kind| look.1 == kind.code()) {
                PAID_WITHIN
            } else {
                SAME_DAYS
            };
            let first = date.saturating_sub(SAME_DAYS.days());
            let last = date.saturating_add(after.days());
            for _ in 0..*count {
                let near = days.range_mut(first..=last);
                let near = near.filter(|(_, rows)| !rows.is_empty());
                let nearest = near.min_by_key(|(day, _)| date.duration_until(**day).abs());
                let index = nearest.and_then(|(_, rows)| rows.pop());
                if let Some(row) = index.and_then(|index| rows.get_mut(index)) {
                    row.doubt = Some(SIMILAR);
                }
            }
        }
    }
}

impl Events {
    fn add(&mut self, event: Event) {
        if let Some(look) = look(&event) {
            *self.looks.entry(look).or_default() += 1;
        }
        if let Some(day) = day_of(&event) {
            self.by_day.insert(day, event.clone());
        }
        if let Some(id) = id_of(&event) {
            self.by_id.insert(id, event);
        }
    }

    /// `ids` and `days` are those of the rows before this one, and `looks` those that no row stands
    /// for yet.
    fn compare<'a>(
        &self,
        event: &'a Event,
        looks: &mut Looks,
        ids: &mut BTreeSet<String>,
        days: &mut BTreeMap<DayOf, &'a Event>,
    ) -> Status {
        if let Some(id) = id_of(event) {
            match self.by_id.get(&id) {
                Some(known) if known == event => return Status::Present,
                Some(_) => return Status::Different,
                None => {}
            }
            if !ids.insert(id) {
                return Status::Refused(Refusal::new(Cause::RepeatedId));
            }
        }
        if let Some(day) = day_of(event) {
            let other = self.by_day.get(&day).or_else(|| days.get(&day).copied());
            return match other {
                Some(other) if says_the_same(other, event) => Status::Present,
                Some(_) => Status::Refused(Refusal::new(Cause::DayTaken)),
                None => {
                    days.insert(day, event);
                    Status::Add
                }
            };
        }
        if look(event).is_some_and(|look| take(looks, &look)) {
            return Status::Duplicate;
        }
        Status::Add
    }
}

fn take(looks: &mut Looks, look: &Look) -> bool {
    match looks.get_mut(look) {
        Some(count) if *count > 0 => {
            *count -= 1;
            true
        }
        _ => false,
    }
}

fn likeness(&(account, kind, asset, date, [amount, _], _): &Look) -> (Likeness, Date) {
    let amount = (kind != EventKind::Dividend.code()).then_some(amount);
    ((account, kind, asset, amount), date)
}

/// Whether both say the same of their day, whatever their identifiers and notes.
fn says_the_same(a: &Event, b: &Event) -> bool {
    match (a, b) {
        (Event::Cash(a), Event::Cash(b)) => a.kind == b.kind,
        (a, b) => a == b,
    }
}

fn id_of(event: &Event) -> Option<String> {
    match event {
        Event::Trade(trade) => Some(trade.id.to_string()),
        Event::Income(income) => Some(income.id.to_string()),
        Event::Cash(entry) => Some(entry.id.to_string()),
        Event::Value(_) | Event::Split(_) => None,
    }
}

fn day_of(event: &Event) -> Option<DayOf> {
    match event {
        Event::Cash(entry) if matches!(entry.kind, CashKind::Balance(_)) => {
            Some(DayOf::Balance(entry.account, entry.currency, entry.date))
        }
        Event::Value(value) => Some(DayOf::Value(value.item, value.date)),
        Event::Split(split) => Some(DayOf::Split(split.asset, split.date)),
        Event::Trade(_) | Event::Income(_) | Event::Cash(_) => None,
    }
}

fn look(event: &Event) -> Option<Look> {
    Some(match event {
        Event::Trade(trade) => (
            trade.account,
            trade.kind.code(),
            Some(trade.asset),
            trade.date,
            [trade.quantity.get(), trade.unit_price.get()],
            trade.price_currency,
        ),
        Event::Income(income) => (
            income.account,
            income.kind.code(),
            income.kind.asset(),
            income.date,
            [income.payment.gross().get(), Decimal::ZERO],
            income.currency,
        ),
        Event::Cash(entry) => (
            entry.account,
            entry.kind.code(),
            None,
            entry.date,
            [entry.kind.amount(), Decimal::ZERO],
            entry.currency,
        ),
        Event::Value(_) | Event::Split(_) => return None,
    })
}

/// Two letters for the country, nine letters or digits, and a digit.
fn is_isin(text: &str) -> bool {
    let (Some(country), Some(rest), Some(last)) = (text.get(..2), text.get(2..11), text.get(11..))
    else {
        return false;
    };
    country.chars().all(|c| c.is_ascii_alphabetic())
        && rest.chars().all(|c| c.is_ascii_alphanumeric())
        && last.len() == 1
        && last.starts_with(|c: char| c.is_ascii_digit())
}
