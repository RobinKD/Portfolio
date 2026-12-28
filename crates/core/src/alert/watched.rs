//! The assets the user follows, held or not. They count in no result of the portfolio.

use jiff::civil::Date;
use rusqlite::Connection;
use rust_decimal::Decimal;

use super::{Unchecked, check::Market};
use crate::{
    Result, Scope, Store,
    domain::{Asset, AssetId, Listing, PricePoint},
    market::Link,
    record::{insert, select, select_id, tombstone, upsert},
    report::latest_prices,
    store::require_scope,
};

/// Mark of an asset the user follows, held or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watched(pub(crate) AssetId);

/// An asset the user follows, as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchedAsset {
    pub asset: AssetId,
    /// The latest one, even if it is [old](crate::is_old_price).
    pub price: Option<PricePoint>,
    /// In percent, as an alert on the change of the day reads it, or why it could not.
    pub day_change: std::result::Result<Decimal, Unchecked>,
}

impl Store {
    /// Marks an asset as followed by the user, or not any more.
    pub fn watch_asset(&mut self, asset: AssetId, watched: bool) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, Scope::Asset(asset))?;
            if watched {
                return mark(db, asset, now);
            }
            tombstone::<Watched>(db, "asset_id = ?2", &[now, &asset.to_string()])?;
            Ok(())
        })
    }

    /// Follows a listing in one step: adds the asset, its link and its mark. If an asset in this
    /// currency already has the listing, it is the one followed. The caller has checked that the
    /// listing has the currency of the asset. Returns the asset followed.
    pub fn watch_listing(&mut self, asset: &Asset, listing: &Listing) -> Result<AssetId> {
        self.write(|db, now| {
            let same = "source = ?1 AND symbol = ?2 ORDER BY asset_id";
            let values = [listing.source.code(), listing.symbol.as_str()];
            for Link { asset: known, .. } in select(db, same, &values)? {
                if select_id::<Asset>(db, &known.to_string())?.currency == asset.currency {
                    mark(db, known, now)?;
                    return Ok(known);
                }
            }
            insert(db, asset, now)?;
            let link = Link {
                asset: asset.id,
                listing: listing.clone(),
                since: None,
                with_dividends: false,
            };
            upsert(db, &link, now)?;
            mark(db, asset.id, now)?;
            Ok(asset.id)
        })
    }

    /// Assets the user follows.
    pub fn watched_assets(&self) -> Result<Vec<AssetId>> {
        read_watched(&self.connection)
    }

    /// The price of each asset the user follows.
    pub fn watched_prices(&self, today: Date) -> Result<Vec<WatchedAsset>> {
        let db = self.connection.unchecked_transaction()?;
        let mut market = Market::new(&db, today);
        let prices = read_watched(&db)?.into_iter().map(|asset| {
            Ok(WatchedAsset {
                asset,
                price: latest_prices(&db, asset, &[today])?.pop().flatten(),
                day_change: market.change_of_day(asset)?,
            })
        });
        prices.collect()
    }
}

/// Leaves the time of a mark that is already there.
fn mark(db: &Connection, asset: AssetId, now: &str) -> Result<()> {
    if is_watched(db, asset)? {
        return Ok(());
    }
    upsert(db, &Watched(asset), now)
}

pub(crate) fn is_watched(db: &Connection, asset: AssetId) -> Result<bool> {
    let marks: Vec<Watched> = select(db, "asset_id = ?1", &[&asset.to_string()])?;
    Ok(!marks.is_empty())
}

fn read_watched(db: &Connection) -> Result<Vec<AssetId>> {
    let watched: Vec<Watched> = select(db, "TRUE ORDER BY asset_id", &[])?;
    Ok(watched.into_iter().map(|watched| watched.0).collect())
}
