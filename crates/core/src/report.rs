//! What the performances of one period and currency need, read once.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rusqlite::Connection;

use crate::{
    Error, Performance, Result, Scope,
    domain::{AssetId, Currency, Income, PricePoint, Transaction},
    performance::{AssetData, Computed, Holding, compute, opening_day},
    rates::Rates,
    record::{select_first_of_each, select_id},
    store::{read_dated, read_incomes, read_transactions},
};

/// The portfolio as it was at one moment, to compute the performance of many scopes over the same
/// period without reading the market data again for each.
#[derive(Debug)]
pub struct Report {
    transactions: Vec<Transaction>,
    incomes: Vec<Income>,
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
        let asset_ids: BTreeSet<_> = transactions.iter().map(|t| t.asset).collect();
        let mut assets = BTreeMap::new();
        for asset in asset_ids {
            assets.insert(asset, read_asset_data(db, asset, start, &ends)?);
        }
        let rates = if transactions.iter().any(|t| t.needs_rate(currency))
            || assets.values().any(|data| data.asset.currency != currency)
            || incomes.iter().any(|income| income.currency != currency)
        {
            Rates::read(db)?
        } else {
            Rates::default()
        };
        Ok(Self {
            transactions,
            incomes,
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
        let mut computed = self.compute(scope)?;
        let last = computed.performances.pop().flatten();
        last.ok_or_else(|| Error::MissingData(computed.missing.into_iter().collect()))
    }

    /// The performance from the start to each end.
    pub(crate) fn compute(&self, scope: Scope) -> Result<Computed> {
        let mut holdings = BTreeMap::new();
        for transaction in &self.transactions {
            if scope.covers(transaction.account, Some(transaction.asset))
                && let Some(data) = self.assets.get(&transaction.asset)
            {
                holdings
                    .entry((transaction.account, transaction.asset))
                    .or_insert_with(|| Holding {
                        data,
                        transactions: Vec::new(),
                    })
                    .transactions
                    .push(transaction);
            }
        }
        let holdings: Vec<_> = holdings.into_values().collect();
        let incomes = self.incomes.iter();
        let incomes: Vec<_> = incomes
            .filter(|income| scope.covers(income.account, income.kind.asset()))
            .collect();
        compute(
            &holdings,
            &incomes,
            &self.rates,
            self.start,
            &self.ends,
            self.currency,
            scope.asset().is_some(),
        )
    }

    /// The price that values an asset with transactions at the end of the period.
    #[must_use]
    pub fn closing_price(&self, asset: AssetId) -> Option<PricePoint> {
        *self.assets.get(&asset)?.closing_prices.last()?
    }
}

fn read_asset_data(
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
