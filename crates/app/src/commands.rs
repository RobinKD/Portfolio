//! Commands the interface calls. They only convert values: the rules are in `portfolio-core`.
//!
//! They are marked `async` to run outside the main thread, which draws the window.

use std::{
    fmt,
    sync::{Mutex, PoisonError},
};

use portfolio_core::{
    Scope, Store,
    domain::{Account, Asset, Transaction},
};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError,
    data::{AccountData, AssetData, TransactionData, parse},
};

type Result<T> = std::result::Result<T, ApiError>;

/// The open portfolio, or the reason why it could not be opened, which every command then returns.
pub struct Portfolio(Mutex<Result<Store>>);

impl fmt::Debug for Portfolio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Portfolio").finish_non_exhaustive()
    }
}

impl Portfolio {
    #[must_use]
    pub fn new(store: Result<Store>) -> Self {
        Self(Mutex::new(store))
    }

    fn with<T>(&self, action: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        // A panic cannot leave a half-made change: the database rolls it back.
        let mut store = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut *store {
            Ok(store) => action(store),
            Err(error) => Err(error.clone()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    name: String,
}

#[command]
pub fn app_info<R: Runtime>(app: AppHandle<R>) -> AppInfo {
    AppInfo {
        name: app.package_info().name.clone(),
    }
}

#[command(async)]
pub fn accounts(portfolio: State<'_, Portfolio>) -> Result<Vec<AccountData>> {
    portfolio.with(|store| Ok(convert(store.accounts()?)))
}

#[command(async)]
pub fn save_account(portfolio: State<'_, Portfolio>, account: AccountData) -> Result<()> {
    let is_new = account.id.is_none();
    let account = Account::try_from(account)?;
    portfolio.with(|store| {
        if is_new {
            store.add_account(&account)?;
        } else {
            store.update_account(&account)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_account(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "account")?;
    portfolio.with(|store| Ok(store.delete_account(id)?))
}

#[command(async)]
pub fn assets(portfolio: State<'_, Portfolio>) -> Result<Vec<AssetData>> {
    portfolio.with(|store| Ok(convert(store.assets()?)))
}

/// Saves an asset. A new currency on an asset with amounts is refused with
/// [`ApiError::CurrencyInUse`] until the user has confirmed it.
#[command(async)]
pub fn save_asset(
    portfolio: State<'_, Portfolio>,
    asset: AssetData,
    currency_confirmed: bool,
) -> Result<()> {
    let is_new = asset.id.is_none();
    let asset = Asset::try_from(asset)?;
    portfolio.with(|store| {
        if is_new {
            return Ok(store.add_asset(&asset)?);
        }
        if !currency_confirmed
            && store.asset(asset.id)?.currency != asset.currency
            && has_amounts(store, &asset)?
        {
            return Err(ApiError::CurrencyInUse);
        }
        Ok(store.update_asset(&asset)?)
    })
}

#[command(async)]
pub fn delete_asset(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "asset")?;
    portfolio.with(|store| Ok(store.delete_asset(id)?))
}

/// All transactions, by date.
#[command(async)]
pub fn transactions(portfolio: State<'_, Portfolio>) -> Result<Vec<TransactionData>> {
    portfolio.with(|store| Ok(convert(store.transactions(Scope::Portfolio)?)))
}

#[command(async)]
pub fn save_transaction(
    portfolio: State<'_, Portfolio>,
    transaction: TransactionData,
) -> Result<()> {
    let is_new = transaction.id.is_none();
    let transaction = Transaction::try_from(transaction)?;
    portfolio.with(|store| {
        if is_new {
            store.add_transaction(&transaction)?;
        } else {
            store.update_transaction(&transaction)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_transaction(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "transaction")?;
    portfolio.with(|store| Ok(store.delete_transaction(id)?))
}

fn has_amounts(store: &Store, asset: &Asset) -> Result<bool> {
    Ok(!store.transactions(Scope::Asset(asset.id))?.is_empty()
        || !store.prices(asset.id)?.is_empty())
}

fn convert<T, U: From<T>>(entities: Vec<T>) -> Vec<U> {
    entities.into_iter().map(U::from).collect()
}
