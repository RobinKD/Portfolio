//! What the performances of one period and currency need, read once.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    Allocation, Base, Error, GainParts, OldRates, Performance, Result, Scope, Units,
    allocation::{Content, Valuation},
    cash::Ledger,
    domain::{
        AccountId, AssetId, CashEntry, Currency, Income, PricePoint, Transaction, TransactionKind,
    },
    gain::gain_parts,
    manual::{ValuedItem, read_manual},
    performance::{AssetData, Computed, Holding, compute, opening_day},
    position::{Event, Position, timeline},
    rates::Rates,
    record::{select_first_of_each, select_id},
    store::{read_cash, read_dated, read_incomes, read_transactions, units_on},
    worth::{NetWorth, NetWorths, net_worths},
};

/// The portfolio as it was at one moment, to compute the performance of many scopes over the same
/// period without reading the market data again for each.
#[derive(Debug)]
pub struct Report {
    transactions: Vec<Transaction>,
    /// Places of the transactions of each holding in this list: each scope needs only its own.
    trades: BTreeMap<(AccountId, AssetId), Vec<usize>>,
    incomes: Vec<Income>,
    cash: Vec<CashEntry>,
    /// Those of the whole portfolio: they belong to no account.
    items: Vec<ValuedItem>,
    assets: BTreeMap<AssetId, AssetData>,
    rates: Rates,
    start: Date,
    /// Sorted.
    ends: Vec<Date>,
    currency: Currency,
}

impl Report {
    /// Reads what the scope needs. `db` is in a transaction, so that all queries see the same state.
    pub(crate) fn read(
        db: &Connection,
        scope: Scope,
        start: Date,
        ends: Vec<Date>,
        currency: Currency,
    ) -> Result<Self> {
        let transactions = read_transactions(db, scope)?;
        let incomes = read_incomes(db, scope)?;
        let cash = read_cash(db, scope)?;
        let items = match scope {
            Scope::Portfolio => read_manual(db)?,
            _ => Vec::new(),
        };
        let asset_ids: BTreeSet<_> = transactions.iter().map(|t| t.asset).collect();
        let mut trades = BTreeMap::<_, Vec<_>>::new();
        for (index, trade) in transactions.iter().enumerate() {
            let holding = (trade.account, trade.asset);
            trades.entry(holding).or_default().push(index);
        }
        let mut assets = BTreeMap::new();
        for asset in asset_ids {
            assets.insert(asset, read_asset_data(db, asset, start, &ends)?);
        }
        let rates = if transactions.iter().any(|t| t.needs_rate(currency))
            || assets.values().any(|data| data.asset.currency != currency)
            || incomes.iter().any(|income| income.currency != currency)
            // The other currency can come from anything that changes a balance.
            || cash.iter().any(CashEntry::is_balance)
            || items.iter().any(|item| item.item.currency != currency)
        {
            Rates::read(db)?
        } else {
            Rates::default()
        };
        Ok(Self {
            transactions,
            trades,
            incomes,
            cash,
            items,
            assets,
            rates,
            start,
            ends,
            currency,
        })
    }

    /// Like [`Store::performance`](crate::Store::performance). Nothing is held in an account or
    /// asset without transactions, even one that does not exist.
    pub fn performance(&self, scope: Scope) -> Result<Performance> {
        Ok(self.performance_with_old(scope)?.0)
    }

    /// The performance, and the old exchange rates it uses.
    pub fn performance_with_old(&self, scope: Scope) -> Result<(Performance, OldRates)> {
        Self::last_of(self.compute(scope)?)
    }

    /// The performance at the last end, or the data it lacks.
    fn last_of(mut computed: Computed) -> Result<(Performance, OldRates)> {
        let last = computed.performances.pop().flatten();
        let missing = || Error::MissingData(computed.missing.into_iter().collect());
        Ok((last.ok_or_else(missing)?, computed.old_rates))
    }

    /// The effect of the exchange rate on the unrealised gain of the scope, whose performance this
    /// is. `None` if nothing is held at the end, for a scope of several assets, and for an asset in the
    /// reporting currency.
    pub fn gain_parts(&self, scope: Scope, performance: &Performance) -> Result<Option<GainParts>> {
        match self.ends.last() {
            Some(&end) if scope.asset().is_some() => {
                gain_parts(&self.holdings(scope), &self.rates, end, performance)
            }
            _ => Ok(None),
        }
    }

    /// Old prices of what the scope holds when the period starts: its first value counts in the net
    /// gain and the return of the period.
    pub fn old_opening_prices(&self, scope: Scope) -> Result<OldPrices> {
        let days = [opening_day(self.start)];
        let old = Self::old_prices(self.holdings(scope), &days, |data, _| data.opening_price)?;
        Ok(old.into_iter().next().unwrap_or_default())
    }

    /// Old prices of what the scope holds at each end.
    pub(crate) fn old_closing_prices(&self, scope: Scope) -> Result<Vec<OldPrices>> {
        Self::old_prices(self.holdings(scope), &self.ends, |data, index| {
            *data.closing_prices.get(index)?
        })
    }

    /// Old prices of what these holdings hold on each of the days, which are sorted.
    pub(crate) fn old_prices(
        holdings: Vec<Holding<'_>>,
        days: &[Date],
        price: impl Fn(&AssetData, usize) -> Option<PricePoint>,
    ) -> Result<Vec<OldPrices>> {
        let mut old = vec![OldPrices::new(); days.len()];
        for Holding { data, transactions } in holdings {
            let mut events = timeline(transactions, &data.splits).into_iter().peekable();
            let mut position = Position::EMPTY;
            for (index, (&day, old)) in days.iter().zip(&mut old).enumerate() {
                while let Some(event) = events.next_if(|event| event.date() <= day) {
                    position.apply(event, Decimal::ZERO)?;
                }
                if let Some(price) = price(data, index)
                    && !position.is_empty()
                    && is_old_price(price.date, day)
                {
                    old.insert(data.asset.id, price.date);
                }
            }
        }
        Ok(old)
    }

    /// Assets of the scope of which units were held or owed during the period, up to its last end, or
    /// that paid something then, and whether units sold short were part of it. A holding whose
    /// transactions cannot have happened is one of them.
    pub(crate) fn active_assets(&self, scope: Scope) -> BTreeMap<AssetId, bool> {
        let end = self.ends.last().copied().unwrap_or(self.start);
        let is_during = |date: Date| (self.start..=end).contains(&date);
        let mut active = BTreeMap::new();
        for Holding { data, transactions } in self.holdings(scope) {
            let traded = transactions.iter().filter(|trade| is_during(trade.date));
            let traded: Vec<_> = traded.map(|trade| trade.kind).collect();
            let short = if traded.is_empty() {
                let events = timeline(transactions, &data.splits).into_iter();
                let mut position = Position::EMPTY;
                let held = events
                    .take_while(|event| event.date() <= end)
                    .try_for_each(|event| position.apply(event, Decimal::ZERO).map(|_| ()));
                if held.is_ok() && position.is_empty() {
                    continue;
                }
                position.is_short()
            } else {
                let mut kinds = traded.iter();
                kinds.any(|kind| {
                    matches!(kind, TransactionKind::ShortSell | TransactionKind::BuyBack)
                })
            };
            *active.entry(data.asset.id).or_default() |= short;
        }
        for income in &self.incomes {
            if let Some(asset) = income.kind.asset()
                && scope.covers(income.account, Some(asset))
                && is_during(income.date)
            {
                *active.entry(asset).or_default() |= income.kind.is_cost();
            }
        }
        active
    }

    /// The part of the performance that belongs to no asset: interest of the accounts of the scope.
    pub(crate) fn income_of_accounts(&self, scope: Scope) -> Result<(Performance, OldRates)> {
        let incomes = self.incomes.iter();
        let incomes: Vec<_> = incomes
            .filter(|income| income.kind.asset().is_none() && scope.covers(income.account, None))
            .collect();
        Self::last_of(self.compute_parts(&[], &incomes, false)?)
    }

    /// The performance from the start to each end.
    pub(crate) fn compute(&self, scope: Scope) -> Result<Computed> {
        let holdings = self.holdings(scope);
        let incomes = self.incomes.iter();
        let incomes: Vec<_> = incomes
            .filter(|income| scope.covers(income.account, income.kind.asset()))
            .collect();
        self.compute_parts(&holdings, &incomes, scope.asset().is_some())
    }

    fn compute_parts(
        &self,
        holdings: &[Holding<'_>],
        incomes: &[&Income],
        single_asset: bool,
    ) -> Result<Computed> {
        let (start, ends) = (self.start, &self.ends);
        let (rates, currency) = (&self.rates, self.currency);
        compute(
            holdings,
            incomes,
            rates,
            start,
            ends,
            currency,
            single_asset,
        )
    }

    /// What the scope is worth at the last end, or `None` if it has nothing else than holdings
    /// then. Data it needs and does not find is listed in [`Error::MissingData`].
    pub fn net_worth(&self, scope: Scope) -> Result<Option<NetWorth>> {
        let worths = self.net_worths(scope)?;
        if !worths.beyond_holdings {
            return Ok(None);
        }
        last_worth(worths).map(Some)
    }

    /// Like the [net worth](Self::net_worth) of the portfolio, also if it has nothing else than
    /// holdings, or nothing at all.
    pub fn wealth(&self) -> Result<NetWorth> {
        last_worth(self.net_worths(Scope::Portfolio)?)
    }

    /// What the scope is worth at each end.
    pub(crate) fn net_worths(&self, scope: Scope) -> Result<NetWorths> {
        net_worths(
            &self.holdings(scope),
            &self.ledgers(scope)?,
            self.items(scope),
            &self.rates,
            &self.ends,
            self.currency,
        )
    }

    /// What the portfolio or an account is made of at the last end.
    pub fn allocation(&self, scope: Scope, base: Base) -> Result<Allocation> {
        let valuation = Valuation {
            rates: &self.rates,
            // Every report has an end.
            day: self.ends.last().copied().unwrap_or(self.start),
            currency: self.currency,
        };
        let holdings = match base {
            Base::Cash => Vec::new(),
            _ => self.holdings(scope),
        };
        let (ledgers, items) = match base {
            Base::Holdings => (BTreeMap::new(), [].as_slice()),
            Base::HoldingsAndCash | Base::Cash => (self.ledgers(scope)?, [].as_slice()),
            Base::NetWorth => (self.ledgers(scope)?, self.items(scope)),
        };
        valuation.allocate(Content {
            holdings,
            ledgers,
            items,
        })
    }

    fn ledgers(&self, scope: Scope) -> Result<BTreeMap<AccountId, Ledger>> {
        let entries = self.cash.iter();
        let entries = entries.filter(|entry| scope.covers(entry.account, None));
        let splits_of = |asset| {
            let data = self.assets.get(&asset);
            Ok(data.map(|data| data.splits.clone()).unwrap_or_default())
        };
        Ledger::of_accounts(entries, &self.transactions, &self.incomes, splits_of)
    }

    fn items(&self, scope: Scope) -> &[ValuedItem] {
        match scope {
            Scope::Portfolio => &self.items,
            _ => &[],
        }
    }

    /// Market value of all holdings at the last end, without what else the net worth needs.
    pub(crate) fn market_value(&self) -> Result<Decimal> {
        let holdings = self.holdings(Scope::Portfolio);
        let worths = net_worths(
            &holdings,
            &BTreeMap::new(),
            &[],
            &self.rates,
            &self.ends,
            self.currency,
        )?;
        Ok(last_worth(worths)?.holdings)
    }

    /// Assets of which units are held or owed at the last end, in any account.
    pub(crate) fn held_assets(&self) -> Result<BTreeSet<AssetId>> {
        let end = self.ends.last();
        let mut held = BTreeSet::new();
        for holding in self.holdings(Scope::Portfolio) {
            let mut position = Position::EMPTY;
            for event in timeline(holding.transactions, &holding.data.splits) {
                if Some(&event.date()) <= end {
                    position.apply(event, Decimal::ZERO)?;
                }
            }
            if !position.is_empty() {
                held.insert(holding.data.asset.id);
            }
        }
        Ok(held)
    }

    pub(crate) const fn currency(&self) -> Currency {
        self.currency
    }

    /// Whether the last transaction of the account with this asset is about units it owes.
    pub(crate) fn owes(&self, account: AccountId, asset: AssetId) -> bool {
        let is_counted = |trade: &&Transaction| {
            (trade.account, trade.asset) == (account, asset)
                && Some(&trade.date) <= self.ends.last()
        };
        let events = timeline(self.transactions.iter().filter(is_counted), &[]);
        matches!(events.last(), Some(Event::Trade(trade))
            if matches!(trade.kind, TransactionKind::ShortSell | TransactionKind::BuyBack))
    }

    /// Assets with a fee in the scope since the start, from the latest.
    pub(crate) fn assets_with_fees(&self, scope: Scope) -> Vec<AssetId> {
        let mut assets = Vec::new();
        for trade in self.transactions.iter().rev() {
            let is_counted = trade.date >= self.start
                && Some(&trade.date) <= self.ends.last()
                && scope.covers(trade.account, Some(trade.asset));
            let is_new = !trade.fee.get().is_zero() && !assets.contains(&trade.asset);
            if is_counted && is_new {
                assets.push(trade.asset);
            }
        }
        assets
    }

    /// The transactions of the scope, by account and asset.
    fn holdings(&self, scope: Scope) -> Vec<Holding<'_>> {
        let trades = self.trades.iter();
        let of_scope = trades.filter(|((account, asset), _)| scope.covers(*account, Some(*asset)));
        let holding = |((_, asset), places): (&(AccountId, AssetId), &Vec<usize>)| {
            let transactions = places
                .iter()
                .filter_map(|&place| self.transactions.get(place));
            Some(Holding {
                data: self.assets.get(asset)?,
                transactions: transactions.collect(),
            })
        };
        of_scope.filter_map(holding).collect()
    }

    /// Like [`Store::units`](crate::Store::units) at the last end, without reading anything again.
    pub fn units(&self, account: AccountId, asset: AssetId) -> Result<Units> {
        let end = self.ends.last().copied().unwrap_or(self.start);
        let mut holdings = self.holdings(Scope::Holding(account, asset)).into_iter();
        // One without transactions, such as a dividend alone, has no units.
        holdings.next().map_or_else(
            || units_on([], &[], end),
            |holding| units_on(holding.transactions, &holding.data.splits, end),
        )
    }

    /// The price that values an asset with transactions at the end of the period.
    #[must_use]
    pub fn closing_price(&self, asset: AssetId) -> Option<PricePoint> {
        *self.assets.get(&asset)?.closing_prices.last()?
    }
}

/// The net worth at the last end, or the data it lacks.
fn last_worth(worths: NetWorths) -> Result<NetWorth> {
    let last = worths.days?.pop().flatten();
    last.ok_or_else(|| Error::MissingData(worths.missing.into_iter().collect()))
}

/// Last day on which this price is still recent.
#[must_use]
pub fn recent_until(price: Date) -> Date {
    price.saturating_add(1.week())
}

/// Whether a price is too far before the day to use it without a word.
#[must_use]
pub fn is_old_price(price: Date, day: Date) -> bool {
    recent_until(price) < day
}

/// Day of each price that a value uses although it is [old](is_old_price), by asset.
pub type OldPrices = BTreeMap<AssetId, Date>;

pub(crate) fn read_asset_data(
    db: &Connection,
    asset: AssetId,
    start: Date,
    ends: &[Date],
) -> Result<AssetData> {
    let opening_price = latest_prices(db, asset, &[opening_day(start)])?;
    Ok(AssetData {
        asset: select_id(db, &asset.to_string())?,
        splits: read_dated(db, asset)?,
        opening_price: opening_price.into_iter().next().flatten(),
        closing_prices: latest_prices(db, asset, ends)?,
    })
}

/// The latest price on or before each day.
pub(crate) fn latest_prices(
    db: &Connection,
    asset: AssetId,
    days: &[Date],
) -> Result<Vec<Option<PricePoint>>> {
    let condition = "asset_id = ?1 AND date <= ?2 ORDER BY date DESC LIMIT 1";
    let id = asset.to_string();
    let sets = days.iter().map(|day| [id.clone(), day.to_string()]);
    select_first_of_each(db, condition, sets)
}
