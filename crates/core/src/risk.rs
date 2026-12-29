//! Simple measures of what the portfolio or an account is made of, each compared with a limit.
//!
//! They describe and never advise. The shares are those of the [`Allocation`], and what cannot be
//! computed is never said to respect its limit.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

use jiff::{ToSpan, civil::Date};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::{
    Allocation, Base, Error, Group, GroupKey, Grouping, OldPrices, OldRates, Period, Report,
    Result, Scope, Unvalued, UnvaluedPart,
    domain::{AccountId, AssetId, AssetKind, Sum, code_enum},
    math::{add, div, mul},
};

/// Calculations round their last digit: a measure this close to its limit is exactly at it.
const ROUNDING: Decimal = Decimal::from_parts(1, 0, 0, false, 18);
/// Digits of a measure on screen, or more if it would otherwise look like its limit.
const DIGITS: u32 = 2;

code_enum!(
    /// A measure and its limit. All but the reserve are in percent.
    RiskCheck {
        /// Share of the largest asset in the holdings.
        LargestAsset = "largest_asset",
        /// Share of the largest account in all holdings and cash. It never follows a scope.
        LargestAccount = "largest_account",
        /// Share of the holdings with a price in another currency than the one of the report.
        OtherCurrency = "other_currency",
        /// Share of the cryptocurrencies in the holdings.
        Crypto = "crypto",
        /// Fees of the transactions, compared with the average invested capital.
        Fees = "fees",
        /// Months of expenses that the cash of the accounts covers.
        Reserve = "reserve",
        /// Cost of buying back what is owed, compared with the value of what is held.
        ShortSales = "short_sales",
    }
);

impl RiskCheck {
    pub const ALL: [Self; 7] = [
        Self::LargestAsset,
        Self::LargestAccount,
        Self::OtherCurrency,
        Self::Crypto,
        Self::Fees,
        Self::Reserve,
        Self::ShortSales,
    ];

    /// A starting point, not a standard.
    #[must_use]
    pub const fn default_limit(self) -> Decimal {
        let limit = match self {
            Self::LargestAsset => 25,
            Self::LargestAccount | Self::OtherCurrency => 60,
            Self::Crypto => 10,
            Self::Fees => 1,
            Self::Reserve => 3,
            Self::ShortSales => 20,
        };
        Decimal::from_parts(limit, 0, 0, false, 0)
    }

    /// The largest limit that makes sense: what is owed can cost more than what is held, and ten
    /// years are a long reserve.
    const fn largest_limit(self) -> Decimal {
        let limit = match self {
            Self::ShortSales => 1000,
            Self::Reserve => 120,
            _ => 100,
        };
        Decimal::from_parts(limit, 0, 0, false, 0)
    }

    /// Whether the limit is the least there should be rather than the most.
    #[must_use]
    pub const fn is_minimum(self) -> bool {
        matches!(self, Self::Reserve)
    }
}

/// What the user chose. Nothing is off nor excluded by default, and no expenses are known.
#[derive(Debug, Default)]
pub struct RiskSettings {
    limits: BTreeMap<RiskCheck, Decimal>,
    pub off: BTreeSet<RiskCheck>,
    /// Assets that cannot be the largest one. They still are part of the holdings.
    pub excluded: BTreeSet<AssetId>,
    /// In the currency of the report.
    pub monthly_expenses: Option<Sum>,
}

impl RiskSettings {
    pub fn set_limit(&mut self, check: RiskCheck, limit: Decimal) -> Result<()> {
        if !(Decimal::ZERO..=check.largest_limit()).contains(&limit) {
            return Err(Error::OutOfRange("a limit"));
        }
        self.limits.insert(check, limit);
        Ok(())
    }

    #[must_use]
    pub fn limit(&self, check: RiskCheck) -> Decimal {
        let limit = self.limits.get(&check).copied();
        limit.unwrap_or(check.default_limit())
    }
}

#[derive(Debug)]
pub struct RiskReport {
    /// One for each check, in the order of [`RiskCheck::ALL`].
    pub findings: Vec<RiskFinding>,
    /// What has no known value although a check needs it. It can repeat.
    pub left_out: Vec<UnvaluedPart>,
    pub old_prices: OldPrices,
    /// Those the fees are compared with, from before the twelve months.
    pub old_opening_prices: OldPrices,
    pub old_rates: OldRates,
    /// Whether some of the cash is an estimate.
    pub estimated: bool,
}

#[derive(Debug)]
pub struct RiskFinding {
    pub check: RiskCheck,
    pub limit: Decimal,
    /// `None` if the check is off.
    pub outcome: Option<std::result::Result<RiskMeasure, RiskGap>>,
    /// Those the measure is about, or that it cannot be computed for. From the largest, or the
    /// latest for the fees.
    pub assets: Vec<AssetId>,
    pub accounts: Vec<AccountId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskMeasure {
    /// Rounded, but never so much that it would be on another side of the limit.
    pub value: Decimal,
    /// Where it is, compared with the limit.
    pub side: Ordering,
    pub is_respected: bool,
}

/// Why there is no measure.
#[derive(Debug)]
pub enum RiskGap {
    /// No units with a value.
    NothingHeld,
    /// Neither units with a value nor cash above zero.
    NothingOwned,
    /// No units during the twelve months.
    NothingInvested,
    /// Every asset held is excluded.
    AllExcluded,
    /// Units are owed, and none are held to compare them with.
    OnlyShorts,
    /// No cash balance is known.
    NoBalance,
    /// The user did not enter their monthly expenses.
    NoExpenses,
    /// The assets and accounts of the finding have no known value: see [`RiskReport::left_out`].
    Incomplete,
    /// The calculation fails, for instance because the fees lack a price.
    Failed(Error),
}

impl From<Error> for RiskGap {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl RiskMeasure {
    fn new(check: RiskCheck, value: Decimal, limit: Decimal) -> Self {
        let distance = value.checked_sub(limit);
        let is_at = distance.is_some_and(|distance| distance.abs() <= ROUNDING);
        let side = if is_at {
            Ordering::Equal
        } else {
            value.cmp(&limit)
        };
        let rounded = (DIGITS..=ROUNDING.scale())
            .map(|digits| {
                value.round_dp_with_strategy(digits, RoundingStrategy::MidpointAwayFromZero)
            })
            .find(|rounded| rounded.cmp(&limit) == side);
        let crossed = if check.is_minimum() {
            Ordering::Less
        } else {
            Ordering::Greater
        };
        Self {
            value: if is_at {
                limit
            } else {
                rounded.unwrap_or(value)
            },
            side,
            is_respected: side != crossed,
        }
    }
}

/// The twelve months that end on this day, which the fees need: see [`Report::risks`].
pub fn risk_period(day: Date) -> Result<Period> {
    let start = day.checked_sub(12.months()).and_then(|day| day.tomorrow());
    Period::new(start.map_err(|_| Error::InvalidPeriod)?, day)
}

/// The value of a measure and what it is about.
#[derive(Default)]
struct Found {
    value: Decimal,
    assets: Vec<AssetId>,
    accounts: Vec<AccountId>,
}

type Measured = std::result::Result<Found, RiskGap>;

/// The checks that need the holdings of the scope.
const OF_HOLDINGS: [RiskCheck; 4] = [
    RiskCheck::LargestAsset,
    RiskCheck::OtherCurrency,
    RiskCheck::Crypto,
    RiskCheck::ShortSales,
];

/// What the checks need, computed once. An allocation is `None` if no check needs it or if a total
/// is too large, the only way for it to fail as a whole.
struct Contents<'a> {
    report: &'a Report,
    scope: Scope,
    settings: &'a RiskSettings,
    holdings: Option<Allocation>,
    /// Holdings and cash of the whole portfolio.
    everything: Option<Allocation>,
    /// Cash of the scope.
    cash: Option<Allocation>,
    /// Those of the fees.
    old_rates: OldRates,
}

impl Report {
    /// Compares what the scope is made of at the end with the limits. The report must be about a
    /// [`risk_period`].
    #[must_use]
    pub fn risks(&self, scope: Scope, settings: &RiskSettings) -> RiskReport {
        let is_on = |check: &RiskCheck| !settings.off.contains(check);
        let allocate = |checks: &[RiskCheck], scope, base| {
            let is_needed = checks.iter().any(is_on);
            is_needed
                .then(|| self.allocation(scope, base).ok())
                .flatten()
        };
        let (account, reserve) = ([RiskCheck::LargestAccount], [RiskCheck::Reserve]);
        let mut contents = Contents {
            report: self,
            scope,
            settings,
            holdings: allocate(&OF_HOLDINGS, scope, Base::Holdings),
            everything: allocate(&account, Scope::Portfolio, Base::HoldingsAndCash),
            cash: allocate(&reserve, scope, Base::Cash),
            old_rates: OldRates::new(),
        };
        let mut report = RiskReport {
            findings: RiskCheck::ALL.map(|check| contents.finding(check)).into(),
            left_out: Vec::new(),
            old_prices: OldPrices::new(),
            old_opening_prices: OldPrices::new(),
            old_rates: contents.old_rates,
            estimated: false,
        };
        for (used, checks) in [
            (contents.holdings, OF_HOLDINGS.as_slice()),
            (contents.everything, &account),
            (contents.cash, &reserve),
        ] {
            let Some(used) = used else { continue };
            let is_needed = |out: &UnvaluedPart| {
                let mut checks = checks.iter().filter(|check| is_on(check));
                checks.any(|check| self.needs(*check, out))
            };
            let left_out = used.left_out.into_iter().filter(is_needed);
            report.left_out.extend(left_out);
            report.old_prices.extend(used.old_prices);
            report.old_rates.extend(used.old_rates);
            report.estimated |= used.estimated;
        }
        if is_on(&RiskCheck::Fees) {
            // If this fails, the check itself tells why.
            let opening = self.old_opening_prices(scope);
            report.old_opening_prices = opening.unwrap_or_default();
        }
        report
    }

    /// Whether a check cannot do without the value of this.
    fn needs(&self, check: RiskCheck, out: &UnvaluedPart) -> bool {
        match (check, out.what) {
            (RiskCheck::ShortSales, _) => true,
            // Units owed are no part of what is held. With another error, nobody knows which they are.
            (_, Unvalued::Holding(account, asset)) => {
                !matches!(out.error, Error::MissingData(_)) || !self.owes(account, asset)
            }
            _ => true,
        }
    }
}

impl Contents<'_> {
    fn finding(&mut self, check: RiskCheck) -> RiskFinding {
        let limit = self.settings.limit(check);
        let is_on = !self.settings.off.contains(&check);
        let (outcome, found) = match is_on.then(|| self.measure(check)) {
            None => (None, Found::default()),
            Some(Ok(found)) => {
                let measure = RiskMeasure::new(check, found.value, limit);
                (Some(Ok(measure)), found)
            }
            Some(Err(gap)) => {
                let found = self.concerned(check, &gap);
                (Some(Err(gap)), found)
            }
        };
        RiskFinding {
            check,
            limit,
            outcome,
            assets: found.assets,
            accounts: found.accounts,
        }
    }

    fn measure(&mut self, check: RiskCheck) -> Measured {
        match check {
            RiskCheck::LargestAsset => self.largest_asset(),
            RiskCheck::LargestAccount => self.largest_account(),
            RiskCheck::OtherCurrency => {
                let own = GroupKey::Currency(self.report.currency());
                self.part(check, Grouping::Currency, |key| key != own)
            }
            RiskCheck::Crypto => {
                let crypto = GroupKey::Kind(AssetKind::Crypto);
                self.part(check, Grouping::Kind, |key| key == crypto)
            }
            RiskCheck::Fees => self.fees(),
            RiskCheck::Reserve => self.reserve(),
            RiskCheck::ShortSales => self.short_sales(),
        }
    }

    const fn allocation(&self, check: RiskCheck) -> Option<&Allocation> {
        match check {
            RiskCheck::LargestAccount => self.everything.as_ref(),
            RiskCheck::Reserve => self.cash.as_ref(),
            _ => self.holdings.as_ref(),
        }
    }

    /// What this check lacks a value for.
    fn lacking(&self, check: RiskCheck) -> impl Iterator<Item = Unvalued> {
        let left_out = self.allocation(check).into_iter().flat_map(|a| &a.left_out);
        let needed = left_out.filter(move |out| self.report.needs(check, out));
        needed.map(|out| out.what)
    }

    /// The allocation of this check, if the value of everything it needs is known.
    fn complete(&self, check: RiskCheck) -> std::result::Result<&Allocation, RiskGap> {
        let found = self.allocation(check).ok_or(Error::Overflow)?;
        match self.lacking(check).next() {
            Some(_) => Err(RiskGap::Incomplete),
            None => Ok(found),
        }
    }

    /// The assets and accounts that there is no measure for.
    fn concerned(&self, check: RiskCheck, gap: &RiskGap) -> Found {
        let mut found = Found::default();
        match gap {
            RiskGap::OnlyShorts => found.assets = self.holdings.as_ref().map_or(vec![], owed),
            RiskGap::Incomplete => {
                for what in self.lacking(check) {
                    match what {
                        Unvalued::Holding(_, asset) => found.assets.push(asset),
                        Unvalued::Cash(account) => found.accounts.push(account),
                        Unvalued::Item(_) => {}
                    }
                }
                found.assets = once_each(found.assets);
                found.accounts = once_each(found.accounts);
            }
            _ => {}
        }
        found
    }

    /// The holdings, if they are all known and worth something.
    fn held(&self, check: RiskCheck) -> std::result::Result<&Allocation, RiskGap> {
        let held = self.complete(check)?;
        if held.total.is_zero() {
            return Err(RiskGap::NothingHeld);
        }
        Ok(held)
    }

    fn largest_asset(&self) -> Measured {
        let check = RiskCheck::LargestAsset;
        let mut groups = self.held(check)?.groups(Grouping::Asset)?;
        groups.retain(|group| group.assets.is_disjoint(&self.settings.excluded));
        let (value, largest) = self.largest(check, groups).ok_or(RiskGap::AllExcluded)?;
        Ok(Found {
            value,
            assets: largest.into_iter().flat_map(|group| group.assets).collect(),
            ..Found::default()
        })
    }

    fn largest_account(&self) -> Measured {
        let check = RiskCheck::LargestAccount;
        let groups = self.complete(check)?.groups(Grouping::Account)?;
        let (value, largest) = self.largest(check, groups).ok_or(RiskGap::NothingOwned)?;
        let accounts = largest.into_iter().flat_map(|group| group.accounts);
        Ok(Found {
            value,
            accounts: accounts.collect(),
            ..Found::default()
        })
    }

    /// The largest share, and the groups that have it or that are above the limit. `None` if
    /// nothing has a share.
    fn largest(&self, check: RiskCheck, mut groups: Vec<Group>) -> Option<(Decimal, Vec<Group>)> {
        let limit = self.settings.limit(check);
        let largest = groups.first()?.share?;
        groups.retain(|group| {
            group.share.is_some_and(|share| {
                share == largest || !RiskMeasure::new(check, share, limit).is_respected
            })
        });
        Some((largest, groups))
    }

    /// The share of the groups with such a key, together, and the assets in them.
    fn part(&self, check: RiskCheck, by: Grouping, is_in: impl Fn(GroupKey) -> bool) -> Measured {
        let held = self.held(check)?;
        let mut value = Decimal::ZERO;
        let mut inside = BTreeSet::new();
        let groups = held.groups(by)?.into_iter();
        for group in groups.filter(|group| is_in(group.key)) {
            value = add(value, group.share.unwrap_or_default())?;
            inside.extend(group.assets);
        }
        let assets = held.groups(Grouping::Asset)?.into_iter();
        let assets = assets.flat_map(|group| group.assets);
        Ok(Found {
            value,
            assets: assets.filter(|asset| inside.contains(asset)).collect(),
            ..Found::default()
        })
    }

    fn fees(&mut self) -> Measured {
        let (performance, old_rates) = self.report.performance_with_old(self.scope)?;
        self.old_rates = old_rates;
        let capital = performance.average_invested_capital;
        let capital = capital.filter(|capital| !capital.is_zero());
        let capital = capital.ok_or(RiskGap::NothingInvested)?;
        Ok(Found {
            value: percent(performance.fees, capital)?,
            assets: self.report.assets_with_fees(self.scope),
            ..Found::default()
        })
    }

    fn reserve(&self) -> Measured {
        let found = self.complete(RiskCheck::Reserve)?;
        if found.balances.is_empty() {
            return Err(RiskGap::NoBalance);
        }
        let expenses = self.settings.monthly_expenses.ok_or(RiskGap::NoExpenses)?;
        let groups = found.groups(Grouping::Kind)?;
        let above = groups.iter().find(|group| group.key == GroupKey::Cash);
        let above = above.map_or(Decimal::ZERO, |group| group.value);
        let cash = add(above, found.apart.negative_cash)?;
        Ok(Found {
            // An overdraft pays for nothing.
            value: div(cash.max(Decimal::ZERO), expenses.get())?,
            accounts: found.balances.iter().copied().collect(),
            ..Found::default()
        })
    }

    fn short_sales(&self) -> Measured {
        let found = self.complete(RiskCheck::ShortSales)?;
        let shorts = &found.apart.shorts;
        if found.total.is_zero() && !shorts.is_empty() {
            return Err(RiskGap::OnlyShorts);
        }
        let held = self.held(RiskCheck::ShortSales)?.total;
        let costs = shorts.iter().map(|short| short.buy_back_cost);
        Ok(Found {
            value: percent(costs.into_iter().try_fold(Decimal::ZERO, add)?, held)?,
            assets: owed(found),
            ..Found::default()
        })
    }
}

/// The assets sold short, from the position that costs the most to buy back.
fn owed(found: &Allocation) -> Vec<AssetId> {
    let mut shorts: Vec<_> = found.apart.shorts.iter().collect();
    shorts.sort_by_key(|short| std::cmp::Reverse(short.buy_back_cost));
    once_each(shorts.into_iter().map(|short| short.asset).collect())
}

/// These, without those that come again.
fn once_each<T: Copy + Ord>(mut all: Vec<T>) -> Vec<T> {
    let mut seen = BTreeSet::new();
    all.retain(|one| seen.insert(*one));
    all
}

fn percent(part: Decimal, whole: Decimal) -> Result<Decimal> {
    // In this order, the largest amount does not overflow.
    mul(div(part, whole)?, Decimal::ONE_HUNDRED)
}
