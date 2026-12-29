//! What the portfolio or an account is made of, on one day.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    CashBalance, Error, Missing, NoBalance, OldPrices, OldRates, Result,
    cash::Ledger,
    domain::{AccountId, AssetId, AssetKind, Currency, ManualItemId, TagId},
    manual::ValuedItem,
    math::{add, div, mul, sub},
    performance::{Holding, held_at_cost},
    position::{Position, timeline},
    rates::Rates,
    report::is_old_price,
    worth::net_worths,
};

/// What an [`Allocation`] counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The units held.
    Holdings,
    /// Also cash, but nothing without an account.
    HoldingsAndCash,
    /// Only the cash of the accounts.
    Cash,
    /// Also cash and what the user owns without a market price.
    NetWorth,
}

/// How the parts of an [`Allocation`] are put together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    Asset,
    Kind,
    Account,
    /// That of the price, whatever the asset itself holds.
    Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupKey {
    Asset(AssetId),
    Kind(AssetKind),
    Account(AccountId),
    Currency(Currency),
    Cash,
    Item(ManualItemId),
    /// All manual items together. They belong to no account.
    Items,
    Tag(TagId),
    /// The assets without a tag.
    Untagged,
    /// The smallest groups together: see [`Allocation::merged`].
    Others,
}

/// The shares of what is counted, which are never negative, and what cannot have a share.
///
/// Amounts are in one currency and not rounded. [`total`](Self::total) and [`Apart`] add up to the
/// [market value](crate::Performance::market_value) of the scope, or to its
/// [net worth](crate::NetWorth::total), unless something is [left out](Self::left_out).
#[derive(Debug)]
pub struct Allocation {
    parts: Vec<Part>,
    /// Sum of what is counted, which the shares are of.
    pub total: Decimal,
    pub apart: Apart,
    /// Total + everything apart.
    pub overall: Decimal,
    /// What has no known value. Every total is incomplete with one.
    pub left_out: Vec<UnvaluedPart>,
    pub old_prices: OldPrices,
    /// Those of the values and of the returns.
    pub old_rates: OldRates,
    /// Whether some of the cash is an [estimate](CashBalance::estimated).
    pub estimated: bool,
    /// Accounts with a known cash balance, if cash counts.
    pub balances: BTreeSet<AccountId>,
}

/// What counts in the overview but is no part of a whole. All but the shorts are zero for the
/// [holdings](Base::Holdings).
#[derive(Debug, Default)]
pub struct Apart {
    pub shorts: Vec<ShortPosition>,
    /// Zero or below.
    pub debts: Decimal,
    /// Sum of the balances below zero.
    pub negative_cash: Decimal,
    /// Like [`NetWorth::short_exchange`](crate::NetWorth::short_exchange).
    pub short_exchange: Decimal,
}

/// Units an account owes.
#[derive(Debug)]
pub struct ShortPosition {
    pub account: AccountId,
    pub asset: AssetId,
    /// Unrealised gain, which is what the overview counts.
    pub gain: Decimal,
    pub buy_back_cost: Decimal,
}

/// Something whose value cannot be computed, and why.
#[derive(Debug)]
pub struct UnvaluedPart {
    pub what: Unvalued,
    pub error: Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unvalued {
    Holding(AccountId, AssetId),
    /// The cash of an account in one currency.
    Cash(AccountId),
    Item(ManualItemId),
}

#[derive(Debug)]
pub struct Group {
    pub key: GroupKey,
    pub value: Decimal,
    /// In percent. `None` if nothing counted is worth anything.
    pub share: Option<Decimal>,
    pub assets: BTreeSet<AssetId>,
    /// Those it is in.
    pub accounts: BTreeSet<AccountId>,
    /// What its units cost. `None` if it is unknown or too large, or if there is something else than
    /// units.
    cost: Option<Decimal>,
}

impl Group {
    /// Return of the units since their purchase, in percent, like
    /// [`Performance::unrealised_percent`](crate::Performance::unrealised_percent).
    #[must_use]
    pub fn unrealised_percent(&self) -> Option<Decimal> {
        let cost = self.cost?;
        let gain = self.value.checked_sub(cost)?;
        gain.checked_mul(Decimal::ONE_HUNDRED)?.checked_div(cost)
    }
}

#[derive(Debug)]
struct Part {
    what: What,
    /// `None` for what belongs to no account.
    account: Option<AccountId>,
    currency: Currency,
    value: Decimal,
    /// For units, if it can be computed: the exchange rate of a purchase can be missing.
    cost: Option<Decimal>,
}

#[derive(Debug, Clone, Copy)]
enum What {
    Asset(AssetId, AssetKind),
    Cash,
    Item(ManualItemId),
}

impl Part {
    fn key(&self, by: Grouping) -> GroupKey {
        match (by, self.what) {
            (Grouping::Currency, _) => GroupKey::Currency(self.currency),
            (Grouping::Account, _) => self.account.map_or(GroupKey::Items, GroupKey::Account),
            (_, What::Cash) => GroupKey::Cash,
            (Grouping::Asset, What::Asset(asset, _)) => GroupKey::Asset(asset),
            (Grouping::Asset, What::Item(item)) => GroupKey::Item(item),
            (Grouping::Kind, What::Asset(_, kind)) => GroupKey::Kind(kind),
            (Grouping::Kind, What::Item(_)) => GroupKey::Items,
        }
    }
}

impl Allocation {
    /// The groups, from the largest.
    pub fn groups(&self, by: Grouping) -> Result<Vec<Group>> {
        self.grouped(|part| vec![part.key(by)])
    }

    /// The groups of each tag, from the largest. An asset counts whole in each of its tags, so the
    /// shares can add up to more than everything.
    pub fn groups_by_tag(&self, tags: &BTreeMap<AssetId, Vec<TagId>>) -> Result<Vec<Group>> {
        self.grouped(|part| match part.what {
            What::Asset(asset, _) => match tags.get(&asset) {
                Some(tags) if !tags.is_empty() => tags.iter().copied().map(GroupKey::Tag).collect(),
                _ => vec![GroupKey::Untagged],
            },
            What::Cash | What::Item(_) => vec![part.key(Grouping::Kind)],
        })
    }

    fn grouped(&self, keys: impl Fn(&Part) -> Vec<GroupKey>) -> Result<Vec<Group>> {
        let mut groups = BTreeMap::new();
        let parts = self.parts.iter();
        for (part, key) in parts.flat_map(|part| keys(part).into_iter().map(move |key| (part, key)))
        {
            let asset = match part.what {
                What::Asset(asset, _) => Some(asset),
                What::Cash | What::Item(_) => None,
            };
            let group = Group {
                key,
                value: part.value,
                share: self.share(part.value)?,
                assets: asset.into_iter().collect(),
                accounts: part.account.into_iter().collect(),
                cost: part.cost,
            };
            let known = groups.remove(&group.key);
            let group = match known {
                Some(known) => self.join(group.key, known, &group)?,
                None => group,
            };
            groups.insert(group.key, group);
        }
        let mut groups: Vec<_> = groups.into_values().collect();
        groups.sort_by_key(|group| std::cmp::Reverse(group.value));
        Ok(groups)
    }

    /// All of these groups as a single one, or `None` without any.
    pub fn merged(&self, groups: &[Group]) -> Result<Option<Group>> {
        let mut merged = None;
        for group in groups {
            let none = Group {
                key: GroupKey::Others,
                value: Decimal::ZERO,
                share: None,
                assets: BTreeSet::new(),
                accounts: BTreeSet::new(),
                cost: Some(Decimal::ZERO),
            };
            merged = Some(self.join(GroupKey::Others, merged.unwrap_or(none), group)?);
        }
        Ok(merged)
    }

    fn join(&self, key: GroupKey, mut group: Group, other: &Group) -> Result<Group> {
        group.assets.extend(&other.assets);
        group.accounts.extend(&other.accounts);
        let value = add(group.value, other.value)?;
        let cost = group.cost.zip(other.cost);
        // Costs that are too large only hide the return.
        let cost = cost.and_then(|(a, b)| a.checked_add(b));
        Ok(Group {
            key,
            value,
            share: self.share(value)?,
            assets: group.assets,
            accounts: group.accounts,
            cost,
        })
    }

    fn share(&self, value: Decimal) -> Result<Option<Decimal>> {
        if self.total.is_zero() {
            return Ok(None);
        }
        // In this order, the largest amount does not overflow.
        mul(div(value, self.total)?, Decimal::ONE_HUNDRED).map(Some)
    }
}

/// What everything is valued with: like in a performance and in a net worth.
pub(crate) struct Valuation<'a> {
    pub(crate) rates: &'a Rates,
    pub(crate) day: Date,
    pub(crate) currency: Currency,
}

/// What a scope has. Only its holdings count without the ledgers and the items.
pub(crate) struct Content<'a> {
    pub(crate) holdings: Vec<Holding<'a>>,
    pub(crate) ledgers: BTreeMap<AccountId, Ledger>,
    pub(crate) items: &'a [ValuedItem],
}

/// Units held or owed at the end of the day.
struct Valued {
    is_short: bool,
    value: Decimal,
    /// Or what the units owed were sold for.
    cost: Result<Decimal>,
    old_price: Option<Date>,
    old_rates: OldRates,
}

impl Valuation<'_> {
    pub(crate) fn allocate(&self, content: Content<'_>) -> Result<Allocation> {
        let mut found = Allocation {
            parts: Vec::new(),
            total: Decimal::ZERO,
            apart: Apart::default(),
            overall: Decimal::ZERO,
            left_out: Vec::new(),
            old_prices: OldPrices::new(),
            old_rates: OldRates::new(),
            estimated: false,
            balances: BTreeSet::new(),
        };
        let mut shorts = BTreeMap::<_, Vec<_>>::new();
        for holding in content.holdings {
            if let Some(account) = self.add_holding(&holding, &mut found)? {
                shorts.entry(account).or_default().push(holding);
            }
        }
        for (account, ledger) in content.ledgers {
            for balance in ledger.balances(account, self.day, self.rates)? {
                self.add_cash(balance, &mut found)?;
            }
            if let Some(shorts) = shorts.get(&account) {
                self.add_short_exchange(account, ledger, shorts, &mut found)?;
            }
        }
        for item in content.items {
            self.add_item(item, &mut found)?;
        }

        for part in &found.parts {
            found.total = add(found.total, part.value)?;
        }
        let apart = &found.apart;
        let gains = apart.shorts.iter().map(|short| short.gain);
        let others = [apart.debts, apart.negative_cash, apart.short_exchange];
        found.overall = gains.chain(others).try_fold(found.total, add)?;
        Ok(found)
    }

    /// Returns the account of a short position.
    fn add_holding(
        &self,
        holding: &Holding<'_>,
        found: &mut Allocation,
    ) -> Result<Option<AccountId>> {
        let Some(account) = holding.transactions.first().map(|t| t.account) else {
            return Ok(None);
        };
        let asset = &holding.data.asset;
        let valued = self.value(holding).and_then(|valued| match valued {
            // Without the amount of the sale, there is no gain.
            Some(Valued {
                is_short: true,
                cost: Err(error),
                ..
            }) => Err(error),
            valued => Ok(valued),
        });
        let valued = match valued {
            Ok(Some(valued)) => valued,
            Ok(None) => return Ok(None),
            Err(error) => {
                let what = Unvalued::Holding(account, asset.id);
                found.left_out.push(UnvaluedPart { what, error });
                return Ok(None);
            }
        };
        found.old_rates.extend(valued.old_rates);
        let old_price = valued.old_price.map(|day| (asset.id, day));
        found.old_prices.extend(old_price);
        if !valued.is_short {
            found.parts.push(Part {
                what: What::Asset(asset.id, asset.kind),
                account: Some(account),
                currency: asset.currency,
                value: valued.value,
                cost: valued.cost.ok(),
            });
            return Ok(None);
        }
        found.apart.shorts.push(ShortPosition {
            account,
            asset: asset.id,
            gain: sub(valued.cost?, valued.value)?,
            buy_back_cost: valued.value,
        });
        Ok(Some(account))
    }

    /// `None` if there are no units.
    fn value(&self, holding: &Holding<'_>) -> Result<Option<Valued>> {
        let data = holding.data;
        let events = timeline(holding.transactions.iter().copied(), &data.splits);
        let until = events.partition_point(|event| event.date() <= self.day);
        let (events, _) = events.split_at(until);
        let mut position = Position::EMPTY;
        for event in events {
            position.apply(*event, Decimal::ZERO)?;
        }
        if position.is_empty() {
            return Ok(None);
        }
        let mut missing = BTreeSet::new();
        let mut old_rates = OldRates::new();
        let cost = held_at_cost(events, |trade| {
            let amount = mul(trade.quantity.get(), trade.unit_price.get())?;
            let (from, date) = (trade.price_currency, trade.date);
            let converted =
                self.rates
                    .convert_noting(amount, from, self.currency, date, &mut old_rates)?;
            if converted.is_none() {
                missing.insert(Missing::ExchangeRate { date });
            }
            Ok(converted.unwrap_or_default())
        });
        let is_short = position.is_short();
        let Some(price) = data.closing_prices.last().copied().flatten() else {
            if !is_short {
                missing.clear();
            }
            let (asset, date) = (data.asset.id, self.day);
            missing.insert(Missing::Price { asset, date });
            // Report a missing rate of the same day in the same go.
            let rate = self.convert(Decimal::ONE, data.asset.currency, &mut old_rates);
            if let Err(Error::MissingData(rate)) = rate {
                missing.extend(rate);
            }
            return Err(Error::MissingData(missing.into_iter().collect()));
        };
        let value = data.value(position, price, self.day)?;
        let value = self.convert(value, data.asset.currency, &mut old_rates)?;
        Ok(Some(Valued {
            is_short,
            value,
            cost: if missing.is_empty() {
                cost.map(|(_, cost)| cost)
            } else {
                Err(Error::MissingData(missing.into_iter().collect()))
            },
            old_price: is_old_price(price.date, self.day).then_some(price.date),
            old_rates,
        }))
    }

    fn add_cash(&self, balance: CashBalance, found: &mut Allocation) -> Result<()> {
        let mut old_rates = OldRates::new();
        let (account, currency) = (balance.account, balance.currency);
        found.balances.insert(account);
        let amount = match balance.amount {
            Ok(amount) => self.convert(amount, currency, &mut old_rates),
            Err(NoBalance::Missing(missing)) => Err(Error::MissingData(missing)),
            Err(NoBalance::Overflow) => Err(Error::Overflow),
            Err(NoBalance::Two(day)) => Err(Error::TwoBalances(day)),
        };
        let value = match amount {
            Ok(amount) => amount,
            Err(error) => {
                let what = Unvalued::Cash(account);
                found.left_out.push(UnvaluedPart { what, error });
                return Ok(());
            }
        };
        found.old_rates.extend(old_rates);
        found.estimated |= balance.estimated;
        if value < Decimal::ZERO {
            found.apart.negative_cash = add(found.apart.negative_cash, value)?;
        } else if !value.is_zero() {
            found.parts.push(Part {
                what: What::Cash,
                account: Some(account),
                currency,
                value,
                cost: None,
            });
        }
        Ok(())
    }

    /// What the net worth counts between the gain of the short positions and the cash.
    fn add_short_exchange(
        &self,
        account: AccountId,
        ledger: Ledger,
        shorts: &[Holding<'_>],
        found: &mut Allocation,
    ) -> Result<()> {
        let ledgers = BTreeMap::from([(account, ledger)]);
        let ends = [self.day];
        let worths = net_worths(shorts, &ledgers, &[], self.rates, &ends, self.currency);
        let day = worths.and_then(|worths| {
            let day = worths.days?.pop().flatten();
            day.ok_or_else(|| Error::MissingData(worths.missing.into_iter().collect()))
        });
        let what = Unvalued::Cash(account);
        match day {
            Ok(day) => {
                found.old_rates.extend(day.old_rates);
                found.apart.short_exchange = add(found.apart.short_exchange, day.short_exchange)?;
            }
            // For the same reason.
            Err(_) if found.left_out.iter().any(|out| out.what == what) => {}
            Err(error) => found.left_out.push(UnvaluedPart { what, error }),
        }
        Ok(())
    }

    fn add_item(&self, valued: &ValuedItem, found: &mut Allocation) -> Result<()> {
        let Some(known) = valued.value_on(self.day) else {
            return Ok(());
        };
        let ValuedItem { item, .. } = valued;
        let value = match self.convert(known.amount.get(), item.currency, &mut found.old_rates) {
            Ok(value) => value,
            Err(error) => {
                let what = Unvalued::Item(item.id);
                found.left_out.push(UnvaluedPart { what, error });
                return Ok(());
            }
        };
        if item.kind.is_debt() {
            found.apart.debts = sub(found.apart.debts, value)?;
        } else if !value.is_zero() {
            found.parts.push(Part {
                what: What::Item(item.id),
                account: None,
                currency: item.currency,
                value,
                cost: None,
            });
        }
        Ok(())
    }

    /// Converts with the latest rate on or before the day.
    fn convert(&self, amount: Decimal, from: Currency, old: &mut OldRates) -> Result<Decimal> {
        let (to, date) = (self.currency, self.day);
        let converted = self.rates.convert_noting(amount, from, to, date, old)?;
        converted.ok_or_else(|| Error::MissingData(vec![Missing::ExchangeRate { date }]))
    }
}
