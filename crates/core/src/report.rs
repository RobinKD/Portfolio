//! What the performances of one period and currency need, read once.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rusqlite::Connection;

use crate::{
    Performance, Period, Result, Scope,
    domain::{AssetId, Currency, PricePoint, Rate, Transaction},
    performance::{AssetData, Holding, compute},
    record::{select, select_id},
    store::{read_dated, read_rates, read_transactions},
};

/// The portfolio as it was at one moment, to compute the performance of many scopes over the same
/// period without reading the market data again for each.
#[derive(Debug)]
pub struct Report {
    transactions: Vec<Transaction>,
    assets: BTreeMap<AssetId, AssetData>,
    rates: BTreeMap<Date, Rate>,
    period: Period,
    currency: Currency,
}

impl Report {
    /// Reads what the scope needs. `db` is in a transaction, so that all queries see the same state.
    pub(crate) fn read(
        db: &Connection,
        scope: Scope,
        period: Period,
        currency: Currency,
    ) -> Result<Self> {
        let transactions = read_transactions(db, scope)?;
        let asset_ids: BTreeSet<_> = transactions.iter().map(|t| t.asset).collect();
        let mut assets = BTreeMap::new();
        for asset in asset_ids {
            assets.insert(asset, read_asset_data(db, asset, period)?);
        }
        let rates = if assets.values().any(|data| data.asset.currency != currency) {
            read_rates(db)?
                .into_iter()
                .map(|rate| (rate.date, rate.usd_per_eur))
                .collect()
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            transactions,
            assets,
            rates,
            period,
            currency,
        })
    }

    /// Like [`Store::performance`](crate::Store::performance). Nothing is held in an account or
    /// asset without transactions, even one that does not exist.
    pub fn performance(&self, scope: Scope) -> Result<Performance> {
        let mut holdings = BTreeMap::new();
        for transaction in &self.transactions {
            if scope.covers(transaction)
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
        let (period, currency) = (self.period, self.currency);
        let single_asset = scope.asset().is_some();
        compute(&holdings, &self.rates, period, currency, single_asset)
    }

    /// The price that values an asset with transactions at the end of the period.
    #[must_use]
    pub fn closing_price(&self, asset: AssetId) -> Option<PricePoint> {
        self.assets.get(&asset)?.closing_price
    }
}

fn read_asset_data(db: &Connection, asset: AssetId, period: Period) -> Result<AssetData> {
    let id = asset.to_string();
    let latest_price = |date: Date| -> Result<Option<PricePoint>> {
        let condition = "asset_id = ?1 AND date <= ?2 ORDER BY date DESC LIMIT 1";
        let prices = select(db, condition, &[&id, &date.to_string()])?;
        Ok(prices.into_iter().next())
    };
    Ok(AssetData {
        asset: select_id(db, &id)?,
        splits: read_dated(db, asset)?,
        opening_price: latest_price(period.opening_day())?,
        closing_price: latest_price(period.end())?,
    })
}
