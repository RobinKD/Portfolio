//! What a merge changes in a portfolio, for the user to check.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{Timestamp, ToSpan, civil::Date};

use super::state::{Mergeable, Row, Rows, State};
use crate::{
    Error,
    alert::Watched,
    dividend::{DividendAnswer, ReportedDividend},
    domain::{
        Account, AccountId, Alert, Asset, AssetId, CashEntry, CashKind, Currency, ExchangeRate,
        Income, Listing, ManualItem, ManualItemId, ManualValue, Name, Origin, PricePoint, Split,
        Transaction,
    },
    market::{Link, ReportedSplit, is_same},
    position::{check, timeline},
    stamp::Merged,
    tag::{Notes, Tag, TagLink, TagRow, Taggable},
};

/// Two clocks are rarely further apart unless one is wrong.
const AHEAD_MINUTES: i32 = 5;

/// What a merge changes, or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    /// Number of changes. Those that are zero are left out.
    pub counts: BTreeMap<(Kind, Effect), usize>,
    /// The changes of what the user entered, except what is only added.
    pub changes: Vec<Change>,
    /// Rules the merged portfolio breaks, whichever side it comes from.
    pub problems: Vec<Problem>,
    /// Both sides have them under the same name or listing, but as different records.
    pub lookalikes: Vec<Lookalike>,
    /// Time of the last change of the other side, if it is ahead of the clock of this device: then
    /// one of both clocks is wrong, and the latest change may not be the last one.
    pub ahead: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Kind {
    Account,
    Asset,
    Transaction,
    Income,
    Cash,
    Item,
    ItemValue,
    Split,
    Price,
    Rate,
    /// The source of the prices of an asset.
    Link,
    /// What the user decided about a reported split or dividend.
    Answer,
    Alert,
    /// An asset the user follows.
    Watched,
    Tag,
    /// Which tags a record has.
    Tagged,
    /// The note of an account or asset.
    Note,
    /// Prices, rates and reports of a source.
    Fetched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    Added,
    Replaced,
    Deleted,
    /// It was deleted on one of both sides.
    BroughtBack,
}

/// One change of something the user entered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    pub effect: Effect,
    /// What this side had, unless it was deleted or unknown.
    pub old: Option<Entity>,
    pub new: Option<Entity>,
    /// The account, asset or item it belongs to.
    pub names: Vec<Name>,
    /// The one of a price or value, which has none of its own.
    pub currency: Option<Currency>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Entity {
    Account(Account),
    Asset(Asset),
    Transaction(Transaction),
    Income(Income),
    Cash(CashEntry),
    Item(ManualItem),
    ItemValue(ManualValue),
    Split(Split),
    Price(PricePoint),
    Rate(ExchangeRate),
    Link(Listing),
    Alert(Alert),
    Tag(Tag),
    Note(String),
}

/// Something only the user can correct. The figures concerned give an error until then, except where
/// it says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// See [`Error::Oversell`].
    Oversell {
        account: Name,
        asset: Name,
        date: Date,
    },
    /// See [`Error::OverBuyBack`].
    OverBuyBack {
        account: Name,
        asset: Name,
        date: Date,
    },
    /// Units held and units sold short in one account at the same time. See [`Error::BuyWhileShort`]
    /// and [`Error::ShortWhileHeld`].
    HeldAndShort {
        account: Name,
        asset: Name,
        date: Date,
    },
    /// Two different known balances. See [`Error::TwoBalances`].
    TwoBalances {
        account: Name,
        date: Date,
        currency: Currency,
    },
    /// Probably the same split, entered with another date on each side. Both count, so that the
    /// figures are wrong without an error.
    TwoSplits { asset: Name, dates: [Date; 2] },
    /// The currency of the asset was changed on one side, while the other had its prices from a
    /// source, in the currency before. They now count in the new one, without an error.
    TwoCurrencies { asset: Name },
    /// Transactions, incomes, deposits or withdrawals of an account that each side entered on its
    /// own, exactly alike. Both of each count, so that the figures are wrong without an error.
    Twice {
        kind: Kind,
        account: Name,
        count: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lookalike {
    /// An account, asset, item or tag.
    pub kind: Kind,
    pub name: Name,
}

impl Merge {
    pub(super) fn of(ours: &State, theirs: &State, merged: &State, now: Timestamp) -> Self {
        let mut report = Report {
            merged,
            counts: BTreeMap::new(),
            changes: Vec::new(),
        };
        report.compare(&ours.accounts, &merged.accounts);
        report.compare(&ours.assets, &merged.assets);
        report.compare(&ours.transactions, &merged.transactions);
        report.compare(&ours.incomes, &merged.incomes);
        report.compare(&ours.cash, &merged.cash);
        report.compare(&ours.items, &merged.items);
        report.compare(&ours.values, &merged.values);
        report.compare(&ours.splits, &merged.splits);
        report.compare(&ours.prices, &merged.prices);
        report.compare(&ours.rates, &merged.rates);
        report.compare(&ours.links, &merged.links);
        report.compare(&ours.reported_splits, &merged.reported_splits);
        report.compare(&ours.reported_dividends, &merged.reported_dividends);
        report.compare(&ours.answers, &merged.answers);
        report.compare(&ours.alerts, &merged.alerts);
        report.compare(&ours.watched, &merged.watched);
        let (our, new) = (&ours.labels, &merged.labels);
        report.compare(&our.tags, &new.tags);
        report.compare(&our.of_assets, &new.of_assets);
        report.compare(&our.of_transactions, &new.of_transactions);
        report.compare(&our.of_incomes, &new.of_incomes);
        report.compare(&our.account_notes, &new.account_notes);
        report.compare(&our.asset_notes, &new.asset_notes);
        let limit = now.checked_add(AHEAD_MINUTES.minutes()).unwrap_or(now);
        Self {
            counts: report.counts,
            changes: report.changes,
            problems: [
                problems(merged),
                two_currencies(ours, theirs, merged),
                entered_twice(ours, theirs, merged),
            ]
            .concat(),
            lookalikes: lookalikes(ours, theirs, merged),
            ahead: theirs.newest().filter(|&newest| newest > limit),
        }
    }
}

struct Report<'a> {
    merged: &'a State,
    counts: BTreeMap<(Kind, Effect), usize>,
    changes: Vec<Change>,
}

impl Report<'_> {
    fn compare<T: Shown>(&mut self, ours: &Rows<T>, merged: &Rows<T>) {
        for (key, row) in &merged.0 {
            let old = ours.0.get(key);
            let Some(effect) = effect(old, row) else {
                continue;
            };
            let old = old.filter(|old| old.live).map(|old| &old.record);
            let new = row.live.then_some(&row.record);
            // A value the user gave back is replaced by a fetched one, and it is still theirs.
            let kinds = [old, new].into_iter().flatten().map(T::kind);
            let Some(kind) = kinds.min() else {
                continue;
            };
            *self.counts.entry((kind, effect)).or_default() += 1;
            let (old, new) = (old.and_then(T::entity), new.and_then(T::entity));
            if effect == Effect::Added
                || matches!(kind, Kind::Fetched | Kind::Answer)
                || (old.is_none() && new.is_none())
            {
                continue;
            }
            let (names, currency) = row.record.owners(self.merged);
            self.changes.push(Change {
                kind,
                effect,
                old,
                new,
                names,
                currency,
            });
        }
    }
}

fn effect<T: Shown>(old: Option<&Row<T>>, new: &Row<T>) -> Option<Effect> {
    let was_live = old.is_some_and(|old| old.live);
    let brought_back = |row: &Row<T>| row.live && row.stamp.merged == Merged::BroughtBack;
    let is_brought_back = brought_back(new) && !old.is_some_and(brought_back);
    match (was_live, new.live) {
        (_, true) if is_brought_back => Some(Effect::BroughtBack),
        (false, true) if old.is_some() => Some(Effect::BroughtBack),
        (false, true) => Some(Effect::Added),
        (true, false) => Some(Effect::Deleted),
        (true, true) if old.is_some_and(|old| !old.record.looks_like(&new.record)) => {
            Some(Effect::Replaced)
        }
        _ => None,
    }
}

/// How a record is shown to the user.
trait Shown: Mergeable + PartialEq {
    fn kind(&self) -> Kind;

    fn entity(&self) -> Option<Entity>;

    /// Names of the account, asset or item it belongs to, and the currency it takes from there.
    fn owners(&self, _state: &State) -> (Vec<Name>, Option<Currency>) {
        (Vec::new(), None)
    }

    /// Whether the user sees no difference.
    fn looks_like(&self, other: &Self) -> bool {
        self == other
    }
}

impl State {
    fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts
            .0
            .get(&format!("{id} "))
            .map(|row| &row.record)
    }

    fn asset(&self, id: AssetId) -> Option<&Asset> {
        self.assets.0.get(&format!("{id} ")).map(|row| &row.record)
    }

    fn item(&self, id: ManualItemId) -> Option<&ManualItem> {
        self.items.0.get(&format!("{id} ")).map(|row| &row.record)
    }

    fn names(&self, account: Option<AccountId>, asset: Option<AssetId>) -> Vec<Name> {
        let account = account.and_then(|id| self.account(id));
        let asset = asset.and_then(|id| self.asset(id));
        let names = [account.map(|a| &a.name), asset.map(|a| &a.name)];
        names.into_iter().flatten().cloned().collect()
    }

    fn of_asset(&self, asset: AssetId) -> (Vec<Name>, Option<Currency>) {
        let currency = self.asset(asset).map(|asset| asset.currency);
        (self.names(None, Some(asset)), currency)
    }
}

impl Shown for Account {
    fn kind(&self) -> Kind {
        Kind::Account
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Account(self.clone()))
    }
}

impl Shown for Asset {
    fn kind(&self) -> Kind {
        Kind::Asset
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Asset(self.clone()))
    }
}

impl Shown for Transaction {
    fn kind(&self) -> Kind {
        Kind::Transaction
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Transaction(self.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(Some(self.account), Some(self.asset)), None)
    }
}

impl Shown for Income {
    fn kind(&self) -> Kind {
        Kind::Income
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Income(self.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(Some(self.account), self.kind.asset()), None)
    }
}

impl Shown for CashEntry {
    fn kind(&self) -> Kind {
        Kind::Cash
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Cash(self.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(Some(self.account), None), None)
    }
}

impl Shown for ManualItem {
    fn kind(&self) -> Kind {
        Kind::Item
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Item(self.clone()))
    }
}

impl Shown for ManualValue {
    fn kind(&self) -> Kind {
        Kind::ItemValue
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::ItemValue(*self))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        let item = state.item(self.item);
        let name = item.map(|item| item.name.clone());
        (name.into_iter().collect(), item.map(|item| item.currency))
    }
}

impl Shown for Split {
    fn kind(&self) -> Kind {
        Kind::Split
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Split(*self))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        state.of_asset(self.asset)
    }
}

impl Shown for PricePoint {
    fn kind(&self) -> Kind {
        kind_of(self.origin, Kind::Price)
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Price(*self))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        state.of_asset(self.asset)
    }
}

impl Shown for ExchangeRate {
    fn kind(&self) -> Kind {
        kind_of(self.origin, Kind::Rate)
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Rate(*self))
    }
}

fn kind_of(origin: Origin, by_hand: Kind) -> Kind {
    match origin {
        Origin::Manual => by_hand,
        Origin::Fetched => Kind::Fetched,
    }
}

impl Shown for Link {
    fn kind(&self) -> Kind {
        Kind::Link
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Link(self.listing.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        state.of_asset(self.asset)
    }

    fn looks_like(&self, other: &Self) -> bool {
        self.listing == other.listing
    }
}

impl Shown for ReportedSplit {
    fn kind(&self) -> Kind {
        if self.ignored {
            Kind::Answer
        } else {
            Kind::Fetched
        }
    }

    fn entity(&self) -> Option<Entity> {
        None
    }
}

impl Shown for ReportedDividend {
    fn kind(&self) -> Kind {
        Kind::Fetched
    }

    fn entity(&self) -> Option<Entity> {
        None
    }
}

impl Shown for DividendAnswer {
    fn kind(&self) -> Kind {
        Kind::Answer
    }

    fn entity(&self) -> Option<Entity> {
        None
    }
}

impl Shown for Alert {
    fn kind(&self) -> Kind {
        Kind::Alert
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Alert(self.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(None, self.rule.asset()), None)
    }
}

impl Shown for Watched {
    fn kind(&self) -> Kind {
        Kind::Watched
    }

    /// Only counted: a mark has nothing to compare.
    fn entity(&self) -> Option<Entity> {
        None
    }
}

impl Shown for TagRow {
    fn kind(&self) -> Kind {
        Kind::Tag
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Tag(self.tag.clone()))
    }

    /// Joining another tag into it changes nothing about it.
    fn looks_like(&self, other: &Self) -> bool {
        self.tag == other.tag
    }
}

impl<T: Taggable> Shown for TagLink<T> {
    fn kind(&self) -> Kind {
        Kind::Tagged
    }

    /// Only counted: a link has nothing to compare.
    fn entity(&self) -> Option<Entity> {
        None
    }
}

impl Shown for Notes<AccountId> {
    fn kind(&self) -> Kind {
        Kind::Note
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Note(self.text.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(Some(self.of), None), None)
    }
}

impl Shown for Notes<AssetId> {
    fn kind(&self) -> Kind {
        Kind::Note
    }

    fn entity(&self) -> Option<Entity> {
        Some(Entity::Note(self.text.clone()))
    }

    fn owners(&self, state: &State) -> (Vec<Name>, Option<Currency>) {
        (state.names(None, Some(self.of)), None)
    }
}

fn problems(state: &State) -> Vec<Problem> {
    let mut holdings: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for transaction in state.transactions.live() {
        let holding = holdings.entry((transaction.asset, transaction.account));
        holding.or_default().push(transaction);
    }
    let mut splits: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for split in state.splits.live() {
        splits.entry(split.asset).or_default().push(*split);
    }
    let mut problems = Vec::new();
    for ((asset, account), transactions) in holdings {
        let splits = splits.get(&asset).map_or(&[][..], Vec::as_slice);
        if let Err(error) = check(&timeline(transactions, splits))
            && let (Some(account), Some(asset)) = (state.account(account), state.asset(asset))
        {
            let (account, asset) = (account.name.clone(), asset.name.clone());
            problems.extend(impossible_holding(&error, account, asset));
        }
    }
    for (&asset, splits) in &splits {
        // By date, like the keys of the rows.
        for pair in splits.windows(2) {
            if let [first, second] = pair
                && is_same(first, second)
                && let Some(asset) = state.asset(asset)
            {
                problems.push(Problem::TwoSplits {
                    asset: asset.name.clone(),
                    dates: [first.date, second.date],
                });
            }
        }
    }
    let mut balances: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for entry in state.cash.live() {
        if let CashKind::Balance(amount) = entry.kind {
            let day = balances.entry((entry.account, entry.date, entry.currency));
            day.or_default().insert(amount);
        }
    }
    for ((account, date, currency), amounts) in balances {
        if amounts.len() > 1
            && let Some(account) = state.account(account)
        {
            problems.push(Problem::TwoBalances {
                account: account.name.clone(),
                date,
                currency,
            });
        }
    }
    problems
}

fn impossible_holding(error: &Error, account: Name, asset: Name) -> Option<Problem> {
    match *error {
        Error::Oversell { date, .. } => Some(Problem::Oversell {
            account,
            asset,
            date,
        }),
        Error::OverBuyBack { date, .. } => Some(Problem::OverBuyBack {
            account,
            asset,
            date,
        }),
        Error::BuyWhileShort { date, .. } | Error::ShortWhileHeld { date, .. } => {
            Some(Problem::HeldAndShort {
                account,
                asset,
                date,
            })
        }
        _ => None,
    }
}

fn two_currencies(ours: &State, theirs: &State, merged: &State) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (key, asset) in &merged.assets.0 {
        let currency = |side: &State| side.assets.0.get(key).map(|row| row.record.currency);
        let (Some(here), Some(there)) = (currency(ours), currency(theirs)) else {
            continue;
        };
        if here == there || !asset.live {
            continue;
        }
        let before = if here == asset.record.currency {
            theirs
        } else {
            ours
        };
        let listing = |side: &State| {
            let link = side.links.0.get(key).filter(|link| link.live);
            link.map(|link| link.record.listing.clone())
        };
        let linked = listing(merged);
        let is_link_before = linked.is_some() && linked == listing(before);
        let fetched = |side: &State, day: &String| {
            let price = side.prices.0.get(day).filter(|price| price.live);
            let price = price.map(|price| price.record);
            price.filter(|price| price.origin == Origin::Fetched)
        };
        let days = merged.prices.0.range(key.clone()..);
        let mut days = days.take_while(|(day, _)| day.starts_with(key));
        let has_price_before = days.any(|(day, _)| {
            let price = fetched(merged, day);
            price.is_some() && price == fetched(before, day)
        });
        if is_link_before || has_price_before {
            problems.push(Problem::TwoCurrencies {
                asset: asset.record.name.clone(),
            });
        }
    }
    problems
}

fn entered_twice(ours: &State, theirs: &State, merged: &State) -> Vec<Problem> {
    let transactions = repeated(
        &ours.transactions,
        &theirs.transactions,
        |t| (t.account, t.date),
        |a, b| {
            let (id, time, note) = (a.id, a.time, a.note.clone());
            *a == Transaction {
                id,
                time,
                note,
                ..b.clone()
            }
        },
    );
    let incomes = repeated(
        &ours.incomes,
        &theirs.incomes,
        |income| (income.account, income.date),
        |a, b| {
            let (id, note) = (a.id, a.note.clone());
            *a == Income {
                id,
                note,
                ..b.clone()
            }
        },
    );
    // Two equal known balances are no contradiction, and count once.
    let cash = repeated(
        &ours.cash,
        &theirs.cash,
        |entry| (entry.account, entry.date),
        |a, b| {
            let (id, note) = (a.id, a.note.clone());
            !a.is_balance()
                && *a
                    == CashEntry {
                        id,
                        note,
                        ..b.clone()
                    }
        },
    );
    let all = [
        (Kind::Transaction, transactions),
        (Kind::Income, incomes),
        (Kind::Cash, cash),
    ];
    let mut problems = Vec::new();
    for (kind, accounts) in all {
        for (account, count) in accounts {
            if let Some(account) = merged.account(account) {
                problems.push(Problem::Twice {
                    kind,
                    account: account.name.clone(),
                    count,
                });
            }
        }
    }
    problems
}

/// Number of pairs in each account of a record that only we have and the same one that only they
/// have.
fn repeated<T: Mergeable>(
    ours: &Rows<T>,
    theirs: &Rows<T>,
    day: impl Fn(&T) -> (AccountId, Date),
    is_same: impl Fn(&T, &T) -> bool,
) -> BTreeMap<AccountId, usize> {
    let mut only_ours: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (key, row) in &ours.0 {
        if row.live && !theirs.0.contains_key(key) {
            let same_day = only_ours.entry(day(&row.record)).or_default();
            same_day.push(&row.record);
        }
    }
    let mut found = BTreeMap::new();
    for (key, row) in &theirs.0 {
        if row.live
            && !ours.0.contains_key(key)
            && let Some(same_day) = only_ours.get_mut(&day(&row.record))
            && let Some(at) = same_day.iter().position(|ours| is_same(ours, &row.record))
        {
            same_day.swap_remove(at);
            *found.entry(day(&row.record).0).or_default() += 1;
        }
    }
    found
}

/// Portfolios that did not start from one backup have different identifiers for the same things.
/// They are never merged by name: two accounts can have the same one.
fn lookalikes(ours: &State, theirs: &State, merged: &State) -> Vec<Lookalike> {
    let mut found = BTreeSet::new();
    let mut add = |kind, names: Vec<Name>| {
        found.extend(names.into_iter().map(|name| Lookalike { kind, name }));
    };
    let lower = |name: &Name| name.as_str().to_lowercase();
    add(
        Kind::Account,
        alike(
            &ours.accounts,
            &theirs.accounts,
            |a| vec![lower(&a.name)],
            |a| &a.name,
        ),
    );
    add(
        Kind::Item,
        alike(
            &ours.items,
            &theirs.items,
            |i| vec![lower(&i.name)],
            |i| &i.name,
        ),
    );
    add(Kind::Tag, same_tags(&ours.labels.tags, &merged.labels.tags));
    let mut listings: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for link in ours.links.live().chain(theirs.links.live()) {
        let Listing { source, symbol } = &link.listing;
        // No name holds a line break.
        let text = format!("\n{} {}", source.code(), symbol.as_str());
        listings.entry(link.asset).or_default().push(text);
    }
    let marks = |asset: &Asset| {
        let listings = listings.get(&asset.id).cloned().unwrap_or_default();
        [vec![lower(&asset.name)], listings].concat()
    };
    add(
        Kind::Asset,
        alike(&ours.assets, &theirs.assets, marks, |a| &a.name),
    );
    found.into_iter().collect()
}

/// Names that several tags have now, and only one had here: also when a tag of both sides was renamed.
fn same_tags(ours: &Rows<TagRow>, merged: &Rows<TagRow>) -> Vec<Name> {
    let by_name = |rows: &Rows<TagRow>| {
        let mut found: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for name in rows.live().map(|row| &row.tag.name) {
            found.entry(name.key()).or_default().push(name.clone());
        }
        found.retain(|_, names| names.len() > 1);
        found
    };
    let known = by_name(ours);
    let names = by_name(merged).into_iter();
    let names = names.filter(|(name, _)| !known.contains_key(name));
    names
        .filter_map(|(_, tags)| Some(tags.first()?.as_name().clone()))
        .collect()
}

/// Names of our records that only we have, and that share a mark with one that only they have.
fn alike<T: Mergeable + PartialEq>(
    ours: &Rows<T>,
    theirs: &Rows<T>,
    marks: impl Fn(&T) -> Vec<String>,
    name: impl Fn(&T) -> &Name,
) -> Vec<Name> {
    let only = |rows: &Rows<T>, others: &Rows<T>| -> Vec<T> {
        let rows = rows.0.iter();
        let rows = rows.filter(|(key, row)| row.live && !others.0.contains_key(*key));
        rows.map(|(_, row)| row.record.clone()).collect()
    };
    let known: BTreeSet<_> = only(theirs, ours).iter().flat_map(&marks).collect();
    let ours = only(ours, theirs);
    let ours = ours
        .iter()
        .filter(|record| marks(record).iter().any(|mark| known.contains(mark)));
    ours.map(|record| name(record).clone()).collect()
}
