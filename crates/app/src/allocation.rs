//! Command of the allocation: what the portfolio or an account is made of today.

use portfolio_core::{
    Allocation, Base, Group, GroupKey, Grouping, Period, Scope, ShortPosition, Unvalued,
    UnvaluedPart,
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, parse},
    evolution::{OldPrice, by_age, is_uncertain},
    manual_commands::{OldItem, old_items},
    overview::{OldRateData, old_rates_data},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Beyond this many groups, the smallest ones are also given as a single one.
const FIRST_GROUPS: usize = 10;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseChoice {
    Holdings,
    NetWorth,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationData {
    day: String,
    /// What the shares are of.
    total: String,
    /// The total and what is apart: the market value or the net worth of the overview.
    overall: String,
    asset: GroupsData,
    kind: GroupsData,
    account: GroupsData,
    currency: GroupsData,
    /// An asset counts whole in each of its tags, so these shares can add up to more than 100.
    tag: Vec<GroupData>,
    shorts: Vec<ShortData>,
    /// Zero or below, like the cash.
    debts: String,
    negative_cash: String,
    short_exchange: String,
    /// The totals are incomplete with any.
    left_out: Vec<LeftOutData>,
    old: Vec<OldPrice>,
    old_rates: Vec<OldRateData>,
    old_items: Vec<OldItem>,
    estimated: bool,
    /// A reported split waits for the user, like in the overview.
    uncertain: bool,
}

/// From the largest.
#[derive(Debug, Serialize)]
struct GroupsData {
    all: Vec<GroupData>,
    /// Those after the first ones, together. `None` if there are few.
    others: Option<GroupData>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupData {
    kind: &'static str,
    /// Id or code, for a kind that has several groups.
    id: Option<String>,
    value: String,
    share: Option<String>,
    /// Since the purchase.
    return_percent: Option<String>,
    assets: Vec<String>,
    accounts: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShortData {
    account: String,
    asset: String,
    gain: String,
    buy_back_cost: String,
}

/// A holding, or the cash of an account without an asset, or a manual item.
#[derive(Debug, Serialize)]
struct LeftOutData {
    account: Option<String>,
    asset: Option<String>,
    item: Option<String>,
    error: ApiError,
}

impl From<Group> for GroupData {
    fn from(group: Group) -> Self {
        let (kind, id) = match group.key {
            GroupKey::Asset(asset) => ("asset", Some(asset.to_string())),
            GroupKey::Kind(kind) => ("kind", Some(kind.code().to_owned())),
            GroupKey::Account(account) => ("account", Some(account.to_string())),
            GroupKey::Currency(currency) => ("currency", Some(currency.code().to_owned())),
            GroupKey::Item(item) => ("item", Some(item.to_string())),
            GroupKey::Cash => ("cash", None),
            GroupKey::Items => ("items", None),
            GroupKey::Tag(tag) => ("tag", Some(tag.to_string())),
            GroupKey::Untagged => ("untagged", None),
            GroupKey::Others => ("others", None),
        };
        Self {
            kind,
            id,
            value: decimal_text(group.value),
            share: group.share.map(decimal_text),
            return_percent: group.unrealised_percent().map(decimal_text),
            assets: group.assets.iter().map(ToString::to_string).collect(),
            accounts: group.accounts.iter().map(ToString::to_string).collect(),
        }
    }
}

impl From<&ShortPosition> for ShortData {
    fn from(short: &ShortPosition) -> Self {
        Self {
            account: short.account.to_string(),
            asset: short.asset.to_string(),
            gain: decimal_text(short.gain),
            buy_back_cost: decimal_text(short.buy_back_cost),
        }
    }
}

impl From<UnvaluedPart> for LeftOutData {
    fn from(left_out: UnvaluedPart) -> Self {
        let (account, asset, item) = match left_out.what {
            Unvalued::Holding(account, asset) => (Some(account), Some(asset), None),
            Unvalued::Cash(account) => (Some(account), None, None),
            Unvalued::Item(item) => (None, None, Some(item)),
        };
        Self {
            account: account.map(|id| id.to_string()),
            asset: asset.map(|id| id.to_string()),
            item: item.map(|id| id.to_string()),
            error: left_out.error.into(),
        }
    }
}

fn groups(allocation: &Allocation, by: Grouping) -> Result<GroupsData> {
    let groups = allocation.groups(by)?;
    let others = allocation.merged(groups.get(FIRST_GROUPS..).unwrap_or_default())?;
    Ok(GroupsData {
        all: groups.into_iter().map(GroupData::from).collect(),
        others: others.map(GroupData::from),
    })
}

/// What the portfolio or an account is made of today, put together in every way.
#[command(async)]
pub fn allocation(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    base: BaseChoice,
    currency: &str,
) -> Result<AllocationData> {
    let currency = parse_currency(currency)?;
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let today = portfolio.today();
    let (report, uncertain, old_items, tags) = portfolio.with(|store| {
        let day = Period::new(today, today)?;
        let with_items = matches!((base, scope), (BaseChoice::NetWorth, Scope::Portfolio));
        Ok::<_, ApiError>((
            store.report(day, currency)?,
            is_uncertain(store, scope, day)?,
            if with_items {
                old_items(store, today)?
            } else {
                Vec::new()
            },
            store.tags_by_record()?.assets,
        ))
    })?;
    // The other commands do not wait for the calculation.
    let found = report.allocation(
        scope,
        match base {
            BaseChoice::Holdings => Base::Holdings,
            BaseChoice::NetWorth => Base::NetWorth,
        },
    )?;
    Ok(AllocationData {
        day: today.to_string(),
        total: decimal_text(found.total),
        overall: decimal_text(found.overall),
        asset: groups(&found, Grouping::Asset)?,
        kind: groups(&found, Grouping::Kind)?,
        account: groups(&found, Grouping::Account)?,
        currency: groups(&found, Grouping::Currency)?,
        tag: found
            .groups_by_tag(&tags)?
            .into_iter()
            .map(GroupData::from)
            .collect(),
        shorts: found.apart.shorts.iter().map(ShortData::from).collect(),
        debts: decimal_text(found.apart.debts),
        negative_cash: decimal_text(found.apart.negative_cash),
        short_exchange: decimal_text(found.apart.short_exchange),
        old_rates: old_rates_data(&found.old_rates),
        old: by_age(found.old_prices),
        left_out: found.left_out.into_iter().map(LeftOutData::from).collect(),
        old_items,
        estimated: found.estimated,
        uncertain,
    })
}
