//! Commands for the assets the user follows, held or not.

use portfolio_core::{WatchedAsset, domain::Asset};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    alert_commands::UncheckedData,
    data::{AssetData, PriceData, decimal_text, parse},
    market_commands::ListingData,
    update::in_background,
};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DayChangeData {
    /// With its sign.
    Percent(String),
    Unchecked(UncheckedData),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedData {
    asset: String,
    /// The latest one, even if it is old.
    price: Option<PriceData>,
    day_change: DayChangeData,
}

impl From<WatchedAsset> for WatchedData {
    fn from(watched: WatchedAsset) -> Self {
        Self {
            asset: watched.asset.to_string(),
            price: watched.price.map(Into::into),
            day_change: match watched.day_change {
                Ok(percent) => DayChangeData::Percent(decimal_text(percent)),
                Err(reason) => DayChangeData::Unchecked(reason.into()),
            },
        }
    }
}

/// The assets the user follows, with their prices.
#[command(async)]
pub fn watched(portfolio: State<'_, Portfolio>) -> Result<Vec<WatchedData>> {
    let today = portfolio.today();
    let watched = portfolio.with(|store| Ok(store.watched_prices(today)?))?;
    Ok(watched.into_iter().map(Into::into).collect())
}

/// Follows an asset, or no longer. Nothing else about it changes.
#[command(async)]
pub fn watch_asset(portfolio: State<'_, Portfolio>, asset: &str, watched: bool) -> Result<()> {
    let asset = parse(asset, "asset")?;
    portfolio.with(|store| Ok(store.watch_asset(asset, watched)?))
}

/// Follows a listing that was found, with a new asset unless one already has it. Returns the
/// identifier of the asset followed.
#[command]
pub async fn watch_listing<R: Runtime>(
    app: AppHandle<R>,
    asset: AssetData,
    listing: ListingData,
) -> Result<String> {
    in_background(app, move |portfolio, client| {
        let (asset, listing) = (Asset::try_from(asset)?, listing.try_into()?);
        client.check(&listing, asset.currency)?;
        let followed = portfolio.with(|store| Ok(store.watch_listing(&asset, &listing)?))?;
        Ok(followed.to_string())
    })
    .await
}
