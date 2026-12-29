//! Commands to merge a backup into the portfolio, once it was read like one to restore.

use portfolio_core::{Change, Effect, Entity, Kind, Merge, Problem};
use serde::Serialize;
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    alert_commands::AlertData,
    data::{
        AccountData, AssetData, CashEntryData, IncomeData, PriceData, RateData, SplitData,
        TransactionData,
    },
    manual_commands::{ManualItemData, ManualValueData},
    market_commands::ListingData,
};

type Result<T> = std::result::Result<T, ApiError>;

/// Changes given at once: two long histories can differ in thousands.
const PAGE: usize = 20;

/// What a merge would change, or changed.
#[derive(Debug, Serialize)]
pub struct MergeData {
    /// Those that are zero are left out.
    counts: Vec<CountData>,
    /// Number of changes that [`merge_changes`] gives, and how many at once.
    changes: usize,
    page: usize,
    /// What the user must correct.
    problems: Vec<ProblemData>,
    /// What both sides have under the same name or listing, as different records.
    lookalikes: Vec<LookalikeData>,
    /// UTC time of the last change of the backup, if it is still to come here.
    ahead: Option<String>,
}

#[derive(Debug, Serialize)]
struct CountData {
    kind: &'static str,
    effect: &'static str,
    count: usize,
}

#[derive(Debug, Serialize)]
struct LookalikeData {
    kind: &'static str,
    name: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ProblemData {
    Oversell {
        account: String,
        asset: String,
        date: String,
    },
    OverBuyBack {
        account: String,
        asset: String,
        date: String,
    },
    HeldAndShort {
        account: String,
        asset: String,
        date: String,
    },
    TwoBalances {
        account: String,
        date: String,
        currency: &'static str,
    },
    TwoSplits {
        asset: String,
        dates: [String; 2],
    },
    TwoCurrencies {
        asset: String,
    },
    Twice {
        entries: &'static str,
        account: String,
        count: usize,
    },
}

/// One change of something the user entered.
#[derive(Debug, Serialize)]
pub struct ChangeData {
    kind: &'static str,
    effect: &'static str,
    /// Like the commands that list this kind.
    old: Option<EntityData>,
    new: Option<EntityData>,
    /// Names of the account, asset or item it belongs to.
    names: Vec<String>,
    /// The one of a price or value.
    currency: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum EntityData {
    Account(AccountData),
    Asset(AssetData),
    Transaction(TransactionData),
    Income(IncomeData),
    Cash(CashEntryData),
    Item(ManualItemData),
    ItemValue(ManualValueData),
    Split(SplitData),
    Price(PriceData),
    Rate(RateData),
    Link(ListingData),
    Alert(AlertData),
    Tag { name: String },
    Note { note: String },
}

impl From<&Merge> for MergeData {
    fn from(merge: &Merge) -> Self {
        let counts = merge.counts.iter();
        let counts = counts.map(|(&(kind, effect), &count)| CountData {
            kind: kind_code(kind),
            effect: effect_code(effect),
            count,
        });
        let lookalikes = merge.lookalikes.iter().map(|alike| LookalikeData {
            kind: kind_code(alike.kind),
            name: alike.name.as_str().to_owned(),
        });
        Self {
            counts: counts.collect(),
            changes: merge.changes.len(),
            page: PAGE,
            problems: merge.problems.iter().filter_map(problem).collect(),
            lookalikes: lookalikes.collect(),
            ahead: merge.ahead.map(|time| time.to_string()),
        }
    }
}

impl MergeData {
    /// Leaves out a last change that is hardly ahead of the clock of this device.
    pub(crate) fn without_clock_unless(mut self, is_wrong: bool) -> Self {
        self.ahead = self.ahead.filter(|_| is_wrong);
        self
    }
}

impl From<&Change> for ChangeData {
    fn from(change: &Change) -> Self {
        let names = change.names.iter().map(|name| name.as_str().to_owned());
        Self {
            kind: kind_code(change.kind),
            effect: effect_code(change.effect),
            old: change.old.clone().and_then(entity),
            new: change.new.clone().and_then(entity),
            names: names.collect(),
            currency: change.currency.map(|currency| currency.code()),
        }
    }
}

const fn kind_code(kind: Kind) -> &'static str {
    match kind {
        Kind::Account => "account",
        Kind::Asset => "asset",
        Kind::Transaction => "transaction",
        Kind::Income => "income",
        Kind::Cash => "cash",
        Kind::Item => "item",
        Kind::ItemValue => "item_value",
        Kind::Split => "split",
        Kind::Price => "price",
        Kind::Rate => "rate",
        Kind::Link => "link",
        Kind::Answer => "answer",
        Kind::Alert => "alert",
        Kind::Watched => "watched",
        Kind::Tag => "tag",
        Kind::Tagged => "tagged",
        Kind::Note => "note",
        _ => "fetched",
    }
}

const fn effect_code(effect: Effect) -> &'static str {
    match effect {
        Effect::Added => "added",
        Effect::Replaced => "replaced",
        Effect::Deleted => "deleted",
        Effect::BroughtBack => "brought_back",
    }
}

fn problem(problem: &Problem) -> Option<ProblemData> {
    Some(match problem {
        Problem::Oversell {
            account,
            asset,
            date,
        } => ProblemData::Oversell {
            account: account.as_str().to_owned(),
            asset: asset.as_str().to_owned(),
            date: date.to_string(),
        },
        Problem::OverBuyBack {
            account,
            asset,
            date,
        } => ProblemData::OverBuyBack {
            account: account.as_str().to_owned(),
            asset: asset.as_str().to_owned(),
            date: date.to_string(),
        },
        Problem::HeldAndShort {
            account,
            asset,
            date,
        } => ProblemData::HeldAndShort {
            account: account.as_str().to_owned(),
            asset: asset.as_str().to_owned(),
            date: date.to_string(),
        },
        Problem::TwoBalances {
            account,
            date,
            currency,
        } => ProblemData::TwoBalances {
            account: account.as_str().to_owned(),
            date: date.to_string(),
            currency: currency.code(),
        },
        Problem::TwoSplits { asset, dates } => ProblemData::TwoSplits {
            asset: asset.as_str().to_owned(),
            dates: dates.map(|date| date.to_string()),
        },
        Problem::TwoCurrencies { asset } => ProblemData::TwoCurrencies {
            asset: asset.as_str().to_owned(),
        },
        Problem::Twice {
            kind,
            account,
            count,
        } => ProblemData::Twice {
            entries: kind_code(*kind),
            account: account.as_str().to_owned(),
            count: *count,
        },
        _ => return None,
    })
}

fn entity(entity: Entity) -> Option<EntityData> {
    Some(match entity {
        Entity::Account(account) => EntityData::Account(account.into()),
        Entity::Asset(asset) => EntityData::Asset(asset.into()),
        Entity::Transaction(transaction) => EntityData::Transaction(transaction.into()),
        Entity::Income(income) => EntityData::Income(income.into()),
        Entity::Cash(entry) => EntityData::Cash(entry.into()),
        Entity::Item(item) => EntityData::Item(ManualItemData::new(item, None)),
        Entity::ItemValue(value) => EntityData::ItemValue(value.into()),
        Entity::Split(split) => EntityData::Split(split.into()),
        Entity::Price(price) => EntityData::Price(price.into()),
        Entity::Rate(rate) => EntityData::Rate(rate.into()),
        Entity::Link(listing) => EntityData::Link((&listing).into()),
        Entity::Alert(alert) => EntityData::Alert(alert.into()),
        Entity::Tag(tag) => EntityData::Tag {
            name: tag.name.as_str().to_owned(),
        },
        Entity::Note(note) => EntityData::Note { note },
        _ => return None,
    })
}

/// What merging the backup with this number would change, if no other was read since.
#[command(async)]
pub fn preview_merge(portfolio: State<'_, Portfolio>, id: u32) -> Result<MergeData> {
    portfolio.preview_merge(id)
}

/// Some of the changes of the preview or of the merge, from this one.
#[command(async)]
pub fn merge_changes(
    portfolio: State<'_, Portfolio>,
    id: u32,
    start: usize,
) -> Result<Vec<ChangeData>> {
    portfolio.merge_changes(id, |changes| {
        let page = changes.iter().skip(start).take(PAGE);
        page.map(ChangeData::from).collect()
    })
}

/// Merges the backup of the preview, and tells what this changed.
#[command(async)]
pub fn merge_backup(portfolio: State<'_, Portfolio>, id: u32) -> Result<MergeData> {
    portfolio.merge(id)
}
