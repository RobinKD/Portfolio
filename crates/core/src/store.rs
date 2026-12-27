//! SQLite storage of the portfolio.

use std::{collections::BTreeMap, fmt, path::Path};

use jiff::{Timestamp, civil::Date};
use rusqlite::{Connection, TransactionBehavior};

use crate::{
    Error, Result,
    domain::{
        Account, AccountId, Asset, AssetId, ExchangeRate, PricePoint, Split, Transaction,
        TransactionId,
    },
    position::{check, timeline},
    record::{Record, insert, require_change, select, select_id, tombstone, update, upsert},
};

/// Migration `n` (from 0) brings a file from schema version `n` to `n + 1`.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];

/// Source of the current time, used to stamp changes.
pub type Clock = Box<dyn Fn() -> Timestamp + Send>;

/// Holdings a query covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Portfolio,
    /// All assets of one account.
    Account(AccountId),
    /// One asset over all accounts.
    Asset(AssetId),
    /// One asset in one account.
    Holding(AccountId, AssetId),
}

impl Scope {
    fn account(self) -> Option<AccountId> {
        match self {
            Self::Account(account) | Self::Holding(account, _) => Some(account),
            Self::Portfolio | Self::Asset(_) => None,
        }
    }

    fn asset(self) -> Option<AssetId> {
        match self {
            Self::Asset(asset) | Self::Holding(_, asset) => Some(asset),
            Self::Portfolio | Self::Account(_) => None,
        }
    }
}

/// The portfolio, stored in one SQLite file.
///
/// `add_*` records an entity with a new id, `update_*` replaces the one with the same id, and `set_*`
/// replaces the one with the same date (and asset). Lists are sorted by name or date.
///
/// Every change is atomic: a refused change leaves the file as it was. A change that would make any
/// sale exceed the units held at that moment, in its account, is refused with
/// [`Error::Oversell`].
pub struct Store {
    connection: Connection,
    clock: Clock,
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

impl Store {
    /// Opens the file, creating it or upgrading its schema if needed. A file written by a newer
    /// version of the application is refused with [`Error::NewerSchema`] and left unchanged.
    pub fn open(path: impl AsRef<Path>, clock: Clock) -> Result<Self> {
        Self::initialise(Connection::open(path)?, clock)
    }

    /// Creates an empty store that disappears when dropped.
    pub fn open_in_memory(clock: Clock) -> Result<Self> {
        Self::initialise(Connection::open_in_memory()?, clock)
    }

    fn initialise(mut connection: Connection, clock: Clock) -> Result<Self> {
        migrate(&mut connection)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self { connection, clock })
    }

    /// Runs a change in one database transaction, giving it the timestamp to store.
    fn write(&mut self, change: impl FnOnce(&Connection, &str) -> Result<()>) -> Result<()> {
        // Fixed width, so that timestamps sort as text.
        let now = format!("{:.6}", (self.clock)());
        // Immediate: the checks must see the state the change applies to.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        change(&transaction, &now)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn add_account(&mut self, account: &Account) -> Result<()> {
        self.write(|db, now| insert(db, account, now))
    }

    pub fn update_account(&mut self, account: &Account) -> Result<()> {
        self.write(|db, now| update(db, account, now))
    }

    /// Deletes an account; refused with [`Error::InUse`] while it has transactions.
    pub fn delete_account(&mut self, account: AccountId) -> Result<()> {
        self.write(|db, now| {
            if !read_transactions(db, Scope::Account(account))?.is_empty() {
                return Err(Error::InUse("account"));
            }
            let deleted = tombstone::<Account>(db, "id = ?2", &[now, &account.to_string()])?;
            require_change::<Account>(deleted)
        })
    }

    pub fn account(&self, account: AccountId) -> Result<Account> {
        select_id(&self.connection, &account.to_string())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        select(&self.connection, "TRUE ORDER BY name, id", &[])
    }

    pub fn add_asset(&mut self, asset: &Asset) -> Result<()> {
        self.write(|db, now| insert(db, asset, now))
    }

    /// Replaces the asset with the same id. A new currency changes the meaning of the recorded
    /// prices and fees; it does not convert them.
    pub fn update_asset(&mut self, asset: &Asset) -> Result<()> {
        self.write(|db, now| update(db, asset, now))
    }

    /// Deletes an asset with its splits and prices; refused with [`Error::InUse`] while it has
    /// transactions.
    pub fn delete_asset(&mut self, asset: AssetId) -> Result<()> {
        self.write(|db, now| {
            if !read_transactions(db, Scope::Asset(asset))?.is_empty() {
                return Err(Error::InUse("asset"));
            }
            let values = [now, &asset.to_string()];
            tombstone::<Split>(db, "asset_id = ?2", &values)?;
            tombstone::<PricePoint>(db, "asset_id = ?2", &values)?;
            require_change::<Asset>(tombstone::<Asset>(db, "id = ?2", &values)?)
        })
    }

    pub fn asset(&self, asset: AssetId) -> Result<Asset> {
        select_id(&self.connection, &asset.to_string())
    }

    pub fn assets(&self) -> Result<Vec<Asset>> {
        select(&self.connection, "TRUE ORDER BY name, id", &[])
    }

    pub fn add_transaction(&mut self, transaction: &Transaction) -> Result<()> {
        let holding = Scope::Holding(transaction.account, transaction.asset);
        self.write(|db, now| {
            require_scope(db, holding)?;
            insert(db, transaction, now)?;
            check_holdings(db, holding)
        })
    }

    pub fn update_transaction(&mut self, transaction: &Transaction) -> Result<()> {
        let holding = Scope::Holding(transaction.account, transaction.asset);
        self.write(|db, now| {
            let old: Transaction = select_id(db, &transaction.id.to_string())?;
            require_scope(db, holding)?;
            update(db, transaction, now)?;
            check_holdings(db, Scope::Holding(old.account, old.asset))?;
            check_holdings(db, holding)
        })
    }

    pub fn delete_transaction(&mut self, transaction: TransactionId) -> Result<()> {
        let id = transaction.to_string();
        self.write(|db, now| {
            let old: Transaction = select_id(db, &id)?;
            tombstone::<Transaction>(db, "id = ?2", &[now, &id])?;
            check_holdings(db, Scope::Holding(old.account, old.asset))
        })
    }

    pub fn transaction(&self, transaction: TransactionId) -> Result<Transaction> {
        select_id(&self.connection, &transaction.to_string())
    }

    pub fn transactions(&self, scope: Scope) -> Result<Vec<Transaction>> {
        read_transactions(&self.connection, scope)
    }

    /// Records a split, replacing one of the same asset and date.
    pub fn set_split(&mut self, split: &Split) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, Scope::Asset(split.asset))?;
            upsert(db, split, now)?;
            check_holdings(db, Scope::Asset(split.asset))
        })
    }

    /// Replaces the split of the same asset on `old_date`, for example to correct its date.
    pub fn update_split(&mut self, old_date: Date, split: &Split) -> Result<()> {
        self.write(|db, now| {
            delete_dated::<Split>(db, split.asset, old_date, now)?;
            upsert(db, split, now)?;
            check_holdings(db, Scope::Asset(split.asset))
        })
    }

    pub fn delete_split(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| {
            delete_dated::<Split>(db, asset, date, now)?;
            check_holdings(db, Scope::Asset(asset))
        })
    }

    pub fn splits(&self, asset: AssetId) -> Result<Vec<Split>> {
        read_dated(&self.connection, asset)
    }

    /// Records a price, replacing one of the same asset and date.
    pub fn set_price(&mut self, price: &PricePoint) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, Scope::Asset(price.asset))?;
            upsert(db, price, now)
        })
    }

    pub fn delete_price(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| delete_dated::<PricePoint>(db, asset, date, now))
    }

    pub fn prices(&self, asset: AssetId) -> Result<Vec<PricePoint>> {
        read_dated(&self.connection, asset)
    }

    /// Records an exchange rate, replacing one of the same date.
    pub fn set_exchange_rate(&mut self, rate: &ExchangeRate) -> Result<()> {
        self.write(|db, now| upsert(db, rate, now))
    }

    pub fn delete_exchange_rate(&mut self, date: Date) -> Result<()> {
        self.write(|db, now| {
            let deleted = tombstone::<ExchangeRate>(db, "date = ?2", &[now, &date.to_string()])?;
            require_change::<ExchangeRate>(deleted)
        })
    }

    pub fn exchange_rates(&self) -> Result<Vec<ExchangeRate>> {
        read_rates(&self.connection)
    }
}

fn migrate(connection: &mut Connection) -> Result<()> {
    if pending_migrations(connection)?.is_empty() {
        return Ok(());
    }
    // Look again under the write lock: another process may just have upgraded the file.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for migration in pending_migrations(&transaction)? {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", supported_version())?;
    transaction.commit()?;
    Ok(())
}

fn pending_migrations(db: &Connection) -> Result<&'static [&'static str]> {
    let found: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = supported_version();
    if found > supported {
        return Err(Error::NewerSchema { found, supported });
    }
    usize::try_from(found)
        .ok()
        .and_then(|applied| MIGRATIONS.get(applied..))
        .ok_or(Error::Corrupt {
            table: "pragma",
            column: "user_version",
        })
}

fn supported_version() -> i64 {
    // A slice of a handful of migrations always fits.
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

fn require_scope(db: &Connection, scope: Scope) -> Result<()> {
    if let Some(account) = scope.account() {
        select_id::<Account>(db, &account.to_string())?;
    }
    if let Some(asset) = scope.asset() {
        select_id::<Asset>(db, &asset.to_string())?;
    }
    Ok(())
}

/// Checks that no sale of the scope exceeds the units held at that moment in its account.
fn check_holdings(db: &Connection, scope: Scope) -> Result<()> {
    let transactions = read_transactions(db, scope)?;
    let mut holdings: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for transaction in &transactions {
        holdings
            .entry((transaction.asset, transaction.account))
            .or_default()
            .push(transaction);
    }
    for ((asset, _), transactions) in holdings {
        check(&timeline(transactions, &read_dated(db, asset)?))?;
    }
    Ok(())
}

fn delete_dated<T: Record>(db: &Connection, asset: AssetId, date: Date, now: &str) -> Result<()> {
    let values = [now, &asset.to_string(), &date.to_string()];
    require_change::<T>(tombstone::<T>(db, "asset_id = ?2 AND date = ?3", &values)?)
}

/// Splits or prices of an asset, by date.
fn read_dated<T: Record>(db: &Connection, asset: AssetId) -> Result<Vec<T>> {
    select(db, "asset_id = ?1 ORDER BY date", &[&asset.to_string()])
}

fn read_transactions(db: &Connection, scope: Scope) -> Result<Vec<Transaction>> {
    let condition = match scope {
        Scope::Portfolio => "TRUE",
        Scope::Account(_) => "account_id = ?1",
        Scope::Asset(_) => "asset_id = ?1",
        Scope::Holding(..) => "account_id = ?1 AND asset_id = ?2",
    };
    let account = scope.account().map(|id| id.to_string());
    let asset = scope.asset().map(|id| id.to_string());
    let ids: Vec<_> = account
        .as_deref()
        .into_iter()
        .chain(asset.as_deref())
        .collect();
    select(db, &format!("{condition} ORDER BY date, id"), &ids)
}

fn read_rates(db: &Connection) -> Result<Vec<ExchangeRate>> {
    select(db, "TRUE ORDER BY date", &[])
}
