//! Commands to find a listing, link an asset to it, and decide about the splits it reports.

use std::collections::BTreeMap;

use portfolio_core::domain::{AssetId, Listing, Name, Source};
use portfolio_market::Found;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    data::{date as parse_date, parse},
    update::in_background,
};

type Result<T> = std::result::Result<T, ApiError>;

/// Longer than any name, symbol or ISIN.
const MAX_SEARCH: usize = 100;

/// What a source calls an asset.
#[derive(Debug, Serialize, Deserialize)]
pub struct ListingData {
    source: String,
    symbol: String,
}

impl TryFrom<ListingData> for Listing {
    type Error = ApiError;

    fn try_from(data: ListingData) -> Result<Self> {
        Ok(Self {
            source: parse_source(&data.source)?,
            symbol: Name::new(&data.symbol)?,
        })
    }
}

impl From<&Listing> for ListingData {
    fn from(listing: &Listing) -> Self {
        Self {
            source: listing.source.code().to_owned(),
            symbol: listing.symbol.as_str().to_owned(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundData {
    listing: ListingData,
    ticker: String,
    name: String,
    kind: &'static str,
    exchange: Option<String>,
    currency: Option<String>,
    only_current: bool,
}

impl From<Found> for FoundData {
    fn from(found: Found) -> Self {
        Self {
            listing: (&found.listing).into(),
            ticker: found.ticker,
            name: found.name,
            kind: found.kind.code(),
            exchange: found.exchange,
            currency: found.currency,
            only_current: found.only_current,
        }
    }
}

/// Finds listings by name, symbol or ISIN.
#[command]
pub async fn search_listings<R: Runtime>(
    app: AppHandle<R>,
    source: String,
    text: String,
) -> Result<Vec<FoundData>> {
    in_background(app, move |_, client| {
        let source = parse_source(&source)?;
        let text: String = text.trim().chars().take(MAX_SEARCH).collect();
        let found = client.search(source, &text)?;
        Ok(found.into_iter().map(Into::into).collect())
    })
    .await
}

#[command(async)]
pub fn links(portfolio: State<'_, Portfolio>) -> Result<BTreeMap<String, ListingData>> {
    let links = portfolio.with(|store| Ok(store.links()?))?;
    let links = links
        .iter()
        .map(|(asset, listing)| (asset.to_string(), listing.into()));
    Ok(links.collect())
}

/// Links an asset to a listing with prices in its currency, and refuses any other.
#[command]
pub async fn link_asset<R: Runtime>(
    app: AppHandle<R>,
    asset: String,
    listing: ListingData,
) -> Result<()> {
    in_background(app, move |portfolio, client| {
        let id: AssetId = parse(&asset, "asset")?;
        let listing = listing.try_into()?;
        let currency = portfolio.with(|store| Ok(store.asset(id)?.currency))?;
        client.check(&listing, currency)?;
        portfolio.with(|store| Ok(store.link_asset(id, &listing)?))
    })
    .await
}

#[command(async)]
pub fn unlink_asset(portfolio: State<'_, Portfolio>, asset: &str) -> Result<()> {
    let asset = parse(asset, "asset")?;
    portfolio.with(|store| Ok(store.unlink_asset(asset)?))
}

/// Records a split the source reported, or remembers that the quantities already count it.
#[command(async)]
pub fn answer_reported_split(
    portfolio: State<'_, Portfolio>,
    asset: &str,
    date: &str,
    apply: bool,
) -> Result<()> {
    let (asset, date) = (parse(asset, "asset")?, parse_date(date)?);
    portfolio.with(|store| {
        Ok(if apply {
            store.apply_reported_split(asset, date)
        } else {
            store.ignore_reported_split(asset, date)
        }?)
    })
}

fn parse_source(code: &str) -> Result<Source> {
    Source::from_code(code).ok_or(ApiError::Invalid { field: "source" })
}
