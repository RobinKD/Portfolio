//! SQLite storage of the portfolio.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use jiff::{Timestamp, civil::Date};
use rusqlite::{Connection, ErrorCode, TransactionBehavior};
use rust_decimal::Decimal;

use crate::{
    AutomaticBackups, Backup, Error, NetWorth, Performance, Period, Reason, Report, Result, Series,
    Summary, Trade,
    alert::Watched,
    backup::{replace_content, write_copy},
    cash::{CashBalance, CashGap, Ledger},
    dividend::{DividendAnswer, ReportedDividend},
    domain::{
        Account, AccountId, Alert, Amount, Asset, AssetId, CashEntry, CashEntryId, CashKind,
        Currency, ExchangeRate, Income, IncomeId, ManualItem, Origin, PricePoint, Split,
        Transaction, TransactionId,
    },
    fault::checkpoint,
    file::{folder_of, remove_partials},
    market::{Link, ReportedSplit},
    migration::Migrations,
    position::{Position, check, timeline},
    rates::Rates,
    record::{
        Record, delete_by_hand, insert, require_change, select, select_id, stamp, tombstone,
        tombstone_fetched, tombstone_with_parent, update, upsert,
    },
    report::latest_prices,
    series::{self, SeriesInput},
    stamp::{BROUGHT_BACK, later},
};

/// Migration `n` (from 0) brings a file from schema version `n` to `n + 1`.
pub(crate) const MIGRATIONS: Migrations = Migrations::new(&[
    include_str!("schema.sql"),
    include_str!("schema_2.sql"),
    include_str!("schema_3.sql"),
    include_str!("schema_4.sql"),
    include_str!("schema_5.sql"),
    include_str!("schema_6.sql"),
]);

/// Source of the current time, used to stamp changes.
pub type Clock = Box<dyn Fn() -> Timestamp + Send>;

/// Holdings a query or calculation covers.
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
    /// Whether something of this account and asset is part of it. What an account received without
    /// an asset is part of the account and the portfolio only.
    pub(crate) fn covers(self, account: AccountId, asset: Option<AssetId>) -> bool {
        self.account().is_none_or(|id| id == account)
            && self.asset().is_none_or(|id| asset == Some(id))
    }

    fn account(self) -> Option<AccountId> {
        match self {
            Self::Account(account) | Self::Holding(account, _) => Some(account),
            Self::Portfolio | Self::Asset(_) => None,
        }
    }

    pub(crate) fn asset(self) -> Option<AssetId> {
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
    pub(crate) connection: Connection,
    clock: Clock,
    /// `None` in memory.
    pub(crate) path: Option<PathBuf>,
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

impl Store {
    /// Number of the schema this version writes. Devices exchange data only if they have the same.
    pub const SCHEMA_VERSION: u32 = MIGRATIONS.newest();

    /// Opens the file, creating it or upgrading its schema if needed. A file written by a newer
    /// version of the application is refused with [`Error::NewerSchema`] and left unchanged.
    ///
    /// An upgrade first makes an [automatic backup](AutomaticBackups), and does not happen without.
    pub fn open(path: impl AsRef<Path>, clock: Clock) -> Result<Self> {
        let connection = open_upgraded(path.as_ref(), &clock, MIGRATIONS)?;
        let store = Self::ready(connection, clock)?;
        Ok(Self {
            path: Some(path.as_ref().to_owned()),
            ..store
        })
    }

    /// Creates an empty store that disappears when dropped.
    pub fn open_in_memory(clock: Clock) -> Result<Self> {
        let mut connection = Connection::open_in_memory()?;
        MIGRATIONS.apply(&mut connection, |_| Ok(()))?;
        Self::ready(connection, clock)
    }

    pub(crate) fn ready(connection: Connection, clock: Clock) -> Result<Self> {
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self {
            connection,
            clock,
            path: None,
        })
    }

    /// What the portfolio contains.
    pub fn summary(&self) -> Result<Summary> {
        Summary::of(&self.connection)
    }

    /// Writes everything, deleted entries included, to one file that [`Backup::read`] accepts. It
    /// replaces a file with this name, once the copy is complete.
    pub fn back_up(&self, target: &Path) -> Result<()> {
        write_copy(&self.connection, target)
    }

    /// Replaces the portfolio in the file at `path` by a backup, and opens it. Either everything
    /// is replaced or nothing is, whenever it fails or stops.
    ///
    /// It first makes an [automatic backup](AutomaticBackups), and does nothing without. A file that
    /// cannot be opened as a portfolio is copied as it is instead, and that copy is never deleted.
    pub fn restore(path: &Path, backup: &Backup, clock: Clock) -> Result<Self> {
        let now = clock();
        let replaced = open_upgraded(path, || now, MIGRATIONS)
            .and_then(|mut connection| replace_portfolio(&mut connection, path, backup, now));
        match replaced {
            Err(error) if is_unreadable(&error) => replace_unreadable(path, backup, now)?,
            replaced => replaced?,
        }
        Self::open(path, clock)
    }

    pub(crate) fn now(&self) -> Timestamp {
        (self.clock)()
    }

    /// Runs a change in one database transaction, giving it the timestamp to store.
    pub(crate) fn write<T>(
        &mut self,
        change: impl FnOnce(&Connection, &str) -> Result<T>,
    ) -> Result<T> {
        let now = stamp(self.now());
        // Immediate: the checks must see the state the change applies to.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = change(&transaction, &now)?;
        keep_brought_back(&transaction)?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn add_account(&mut self, account: &Account) -> Result<()> {
        self.write(|db, now| insert(db, account, now))
    }

    pub fn update_account(&mut self, account: &Account) -> Result<()> {
        self.write(|db, now| update(db, account, now))
    }

    /// Deletes an account; refused with [`Error::InUse`] while it has transactions, income or cash.
    pub fn delete_account(&mut self, account: AccountId) -> Result<()> {
        self.write(|db, now| {
            if is_used(db, Scope::Account(account))? {
                return Err(Error::InUse("account"));
            }
            let id = account.to_string();
            let values = [now, &id];
            tombstone_with_parent::<DividendAnswer>(db, "account_id = ?1", &id)?;
            let deleted = tombstone::<Account>(db, "id = ?2", &values)?;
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

    /// Replaces the asset with the same id. A new currency changes the meaning of the prices the
    /// user recorded; it does not convert them. Fetched prices and reported dividends are known to be
    /// in the old one: they are deleted. Transactions keep their amounts and their own currencies. Refused with
    /// [`Error::CurrencyLinked`] while the asset is linked to a source.
    pub fn update_asset(&mut self, asset: &Asset) -> Result<()> {
        self.write(|db, now| {
            let id = asset.id.to_string();
            if select_id::<Asset>(db, &id)?.currency != asset.currency {
                let links: Vec<Link> = select(db, "asset_id = ?1", &[&id])?;
                if !links.is_empty() {
                    return Err(Error::CurrencyLinked);
                }
                let values = [now, &id];
                tombstone_fetched::<PricePoint>(db, "asset_id = ?2", &values)?;
                tombstone::<ReportedDividend>(db, "asset_id = ?2", &values)?;
            }
            update(db, asset, now)
        })
    }

    /// Deletes an asset with its splits, prices, reported dividends, link and alerts; refused with [`Error::InUse`] while it has
    /// transactions or income.
    pub fn delete_asset(&mut self, asset: AssetId) -> Result<()> {
        self.write(|db, now| {
            if is_used(db, Scope::Asset(asset))? {
                return Err(Error::InUse("asset"));
            }
            let id = asset.to_string();
            let values = [now, &id];
            tombstone_with_parent::<Split>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<PricePoint>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<Link>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<ReportedSplit>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<ReportedDividend>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<DividendAnswer>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<Alert>(db, "asset_id = ?1", &id)?;
            tombstone_with_parent::<Watched>(db, "asset_id = ?1", &id)?;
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
            keep_covered(db, &[holding], || insert(db, transaction, now))
        })
    }

    pub fn update_transaction(&mut self, transaction: &Transaction) -> Result<()> {
        let holding = Scope::Holding(transaction.account, transaction.asset);
        self.write(|db, now| {
            let old: Transaction = select_id(db, &transaction.id.to_string())?;
            require_scope(db, holding)?;
            let old = Scope::Holding(old.account, old.asset);
            keep_covered(db, &[old, holding], || update(db, transaction, now))
        })
    }

    pub fn delete_transaction(&mut self, transaction: TransactionId) -> Result<()> {
        let id = transaction.to_string();
        self.write(|db, now| {
            let old: Transaction = select_id(db, &id)?;
            keep_covered(db, &[Scope::Holding(old.account, old.asset)], || {
                tombstone::<Transaction>(db, "id = ?2", &[now, &id])?;
                Ok(())
            })
        })
    }

    pub fn transaction(&self, transaction: TransactionId) -> Result<Transaction> {
        select_id(&self.connection, &transaction.to_string())
    }

    pub fn transactions(&self, scope: Scope) -> Result<Vec<Transaction>> {
        read_transactions(&self.connection, scope)
    }

    /// Records a dividend or interest. The asset need not be held on that day: a dividend is often
    /// paid after a sale.
    pub fn add_income(&mut self, income: &Income) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, scope_of(income))?;
            insert(db, income, now)
        })
    }

    pub fn update_income(&mut self, income: &Income) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, scope_of(income))?;
            update(db, income, now)
        })
    }

    pub fn delete_income(&mut self, income: IncomeId) -> Result<()> {
        self.write(|db, now| {
            let deleted = tombstone::<Income>(db, "id = ?2", &[now, &income.to_string()])?;
            require_change::<Income>(deleted)
        })
    }

    pub fn income(&self, income: IncomeId) -> Result<Income> {
        select_id(&self.connection, &income.to_string())
    }

    /// Dividends and interest of the scope. Those without an asset are of their account only.
    pub fn incomes(&self, scope: Scope) -> Result<Vec<Income>> {
        read_incomes(&self.connection, scope)
    }

    /// Records known balances, deposits and withdrawals, all of them or none: a transfer has two. An
    /// account has one known balance for each day and currency: another one is refused with
    /// [`Error::BalanceTaken`].
    pub fn add_cash(&mut self, entries: &[CashEntry]) -> Result<()> {
        self.write(|db, now| {
            for entry in entries {
                require_free_balance(db, entry)?;
                insert(db, entry, now)?;
            }
            Ok(())
        })
    }

    pub fn update_cash(&mut self, entry: &CashEntry) -> Result<()> {
        self.write(|db, now| {
            let old: CashEntry = select_id(db, &entry.id.to_string())?;
            // A merge can leave two for one day, and each can still be corrected.
            if !is_same_balance(&old, entry) {
                require_free_balance(db, entry)?;
            }
            update(db, entry, now)
        })
    }

    pub fn delete_cash(&mut self, entry: CashEntryId) -> Result<()> {
        self.write(|db, now| {
            let deleted = tombstone::<CashEntry>(db, "id = ?2", &[now, &entry.to_string()])?;
            require_change::<CashEntry>(deleted)
        })
    }

    pub fn cash_entry(&self, entry: CashEntryId) -> Result<CashEntry> {
        select_id(&self.connection, &entry.to_string())
    }

    /// Known balances, deposits and withdrawals of the portfolio or an account, by date.
    pub fn cash_entries(&self, scope: Scope) -> Result<Vec<CashEntry>> {
        read_cash(&self.connection, scope)
    }

    /// Cash of each account at the close of the day, in each currency with a known balance so far.
    ///
    /// It is the latest known balance, and everything that happened after its day: deposits, sales
    /// and income net of tax, minus withdrawals, purchases and fees. Each amount goes to the
    /// balance of its own currency. If only the other currency of the account has one, the amount
    /// goes there, converted with the rate of its day, and the balance is an estimate.
    pub fn cash_balances(&self, day: Date) -> Result<Vec<CashBalance>> {
        let db = self.connection.unchecked_transaction()?;
        balances_on(
            &db,
            Scope::Portfolio,
            &read_cash(&db, Scope::Portfolio)?,
            day,
        )
    }

    /// Compares a known balance, recorded or not, with the one computed without it. `None` for a
    /// deposit or a withdrawal, for the first known balance, or without an exchange rate.
    pub fn cash_gap(&self, entry: &CashEntry) -> Result<Option<CashGap>> {
        let CashKind::Balance(known) = entry.kind else {
            return Ok(None);
        };
        let db = self.connection.unchecked_transaction()?;
        let account = Scope::Account(entry.account);
        let mut others = read_cash(&db, account)?;
        others.retain(|other| other.id != entry.id && !is_same_balance(other, entry));
        let balances = balances_on(&db, account, &others, entry.date)?.into_iter();
        let mut balances = balances.filter(|balance| balance.currency == entry.currency);
        let gap = balances.next().and_then(|balance| {
            let computed = balance.amount.ok()?;
            Some(CashGap::new(known, computed, balance.estimated))
        });
        gap.transpose()
    }

    /// What the portfolio or an account is worth at the close of the day: its holdings and its cash,
    /// and for the portfolio the [manual items](crate::domain::ManualItem), minus the debts.
    /// `None` if it has nothing else than holdings, whose value the performance gives.
    pub fn net_worth(
        &self,
        scope: Scope,
        day: Date,
        currency: Currency,
    ) -> Result<Option<NetWorth>> {
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, scope)?;
        Report::read(&db, scope, day, vec![day], currency)?.net_worth(scope)
    }

    /// Units held at the end of the day, as counted on that day. A sale of this quantity on that
    /// day closes the position.
    pub fn held_quantity(&self, account: AccountId, asset: AssetId, date: Date) -> Result<Decimal> {
        // One read transaction, so that all queries see the same state.
        let db = self.connection.unchecked_transaction()?;
        let holding = Scope::Holding(account, asset);
        require_scope(&db, holding)?;
        let transactions = read_transactions(&db, holding)?;
        let splits = read_dated(&db, asset)?;
        let mut position = Position::EMPTY;
        for event in timeline(&transactions, &splits) {
            if event.date() <= date {
                position.apply(event, Decimal::ZERO)?;
            }
        }
        position.quantity()
    }

    /// Records a split, replacing one of the same asset and date.
    pub fn set_split(&mut self, split: &Split) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, Scope::Asset(split.asset))?;
            keep_covered(db, &[Scope::Asset(split.asset)], || upsert(db, split, now))
        })
    }

    /// Replaces the split of the same asset on `old_date`, for example to correct its date. Refused
    /// with [`Error::DateTaken`] if the asset has another split on the new date.
    pub fn update_split(&mut self, old_date: Date, split: &Split) -> Result<()> {
        self.write(|db, now| {
            keep_covered(db, &[Scope::Asset(split.asset)], || {
                delete_dated::<Split>(db, split.asset, old_date, now)?;
                let others: Vec<Split> = read_dated(db, split.asset)?;
                if others.iter().any(|other| other.date == split.date) {
                    return Err(Error::DateTaken(split.date));
                }
                upsert(db, split, now)
            })
        })
    }

    pub fn delete_split(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| {
            keep_covered(db, &[Scope::Asset(asset)], || {
                delete_dated::<Split>(db, asset, date, now)
            })
        })
    }

    pub fn splits(&self, asset: AssetId) -> Result<Vec<Split>> {
        read_dated(&self.connection, asset)
    }

    /// Records a price the user entered, replacing one of the same asset and date.
    pub fn set_price(&mut self, price: &PricePoint) -> Result<()> {
        let price = PricePoint {
            origin: Origin::Manual,
            ..*price
        };
        self.write(|db, now| {
            require_scope(db, Scope::Asset(price.asset))?;
            upsert(db, &price, now)
        })
    }

    /// Deletes a price. No fetched one will take its place.
    pub fn delete_price(&mut self, asset: AssetId, date: Date) -> Result<()> {
        let (asset, date) = (asset.to_string(), date.to_string());
        self.write(|db, now| {
            delete_by_hand::<PricePoint>(db, "asset_id = ?2 AND date = ?3", &[now, &asset, &date])
        })
    }

    pub fn prices(&self, asset: AssetId) -> Result<Vec<PricePoint>> {
        read_dated(&self.connection, asset)
    }

    /// Days whose price the user deleted, so that none is fetched.
    pub fn deleted_prices(&self, asset: AssetId) -> Result<Vec<Date>> {
        read_deleted_by_hand(&self.connection, asset)
    }

    /// Records an exchange rate the user entered, replacing one of the same date.
    pub fn set_exchange_rate(&mut self, rate: &ExchangeRate) -> Result<()> {
        let rate = ExchangeRate {
            origin: Origin::Manual,
            ..*rate
        };
        self.write(|db, now| upsert(db, &rate, now))
    }

    /// Deletes an exchange rate. No fetched one will take its place.
    pub fn delete_exchange_rate(&mut self, date: Date) -> Result<()> {
        let date = date.to_string();
        self.write(|db, now| delete_by_hand::<ExchangeRate>(db, "date = ?2", &[now, &date]))
    }

    pub fn exchange_rates(&self) -> Result<Vec<ExchangeRate>> {
        read_rates(&self.connection)
    }

    /// The latest price on or before the day, which is the one a result uses.
    pub fn price_on(&self, asset: AssetId, day: Date) -> Result<Option<PricePoint>> {
        Ok(latest_prices(&self.connection, asset, &[day])?
            .pop()
            .flatten())
    }

    /// Computes the performance of the scope over the period, in the given currency. Prices or
    /// rates it needs and does not find are listed in [`Error::MissingData`].
    pub fn performance(
        &self,
        scope: Scope,
        period: Period,
        currency: Currency,
    ) -> Result<Performance> {
        // One read transaction, so that all queries see the same state.
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, scope)?;
        Report::read(&db, scope, period.start(), vec![period.end()], currency)?.performance(scope)
    }

    /// How the performance of the scope evolves: each point is exactly what
    /// [`performance`](Self::performance) gives for the period from the same start to that day.
    pub fn series(
        &self,
        scope: Scope,
        period: Period,
        currency: Currency,
    ) -> Result<Series<Performance>> {
        self.series_input(scope, period, period, currency)?
            .compute()
    }

    /// Reads what a [`series`](Self::series) needs, to compute it while others use the store. Its
    /// days are those of the window, but its performances still start with the period.
    pub fn series_input(
        &self,
        scope: Scope,
        period: Period,
        window: Period,
        currency: Currency,
    ) -> Result<SeriesInput> {
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, scope)?;
        SeriesInput::read(&db, scope, period, window, currency)
    }

    /// How the price of an asset evolves in its currency on the days of the window, and all the
    /// purchases and sales of the period
    /// on the same scale: converted if they are in the other currency.
    pub fn price_series(
        &self,
        asset: AssetId,
        period: Period,
        window: Period,
    ) -> Result<(Series<Amount>, Vec<Trade>)> {
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, Scope::Asset(asset))?;
        let prices = series::prices(&db, asset, period, window)?;
        Ok((prices, series::trades(&db, asset, period)?))
    }

    /// Reads what the performances of the whole portfolio need, to compute several of them.
    pub fn report(&self, period: Period, currency: Currency) -> Result<Report> {
        let db = self.connection.unchecked_transaction()?;
        let end = vec![period.end()];
        Report::read(&db, Scope::Portfolio, period.start(), end, currency)
    }
}

/// Once the user goes on with what a merge brought back, it stays even if the reason for it goes:
/// an account does not vanish with the last of its transactions. Its time is just after the deletion:
/// the user did not change it now, and this must not win over what they changed on another device.
fn keep_brought_back(db: &Connection) -> Result<()> {
    for table in [Account::TABLE, Asset::TABLE, ManualItem::TABLE] {
        let stamp = later("updated_at", "updated_at");
        let sql = format!("UPDATE {table} SET updated_at = {stamp} WHERE {BROUGHT_BACK}");
        db.execute(&sql, [])?;
    }
    Ok(())
}

fn open_upgraded(
    path: &Path,
    now: impl FnOnce() -> Timestamp,
    migrations: Migrations,
) -> Result<Connection> {
    let mut connection = Connection::open(path)?;
    let backups = AutomaticBackups::of(path);
    let mut made = None;
    let upgraded = migrations.apply(&mut connection, |version| {
        if version > 0 {
            made = Some((version, backups.make(path, Reason::Update, now())?));
        }
        checkpoint("upgrade backed up")
    });
    match (upgraded, made) {
        (Ok(()), Some((_, backup))) => backups.prune(backup),
        (Err(error), Some((version, backup))) => {
            // Otherwise a failure at every start would fill the disk.
            if migrations.version_of(&connection).ok() == Some(version) {
                backups.discard(backup);
            }
            return Err(error);
        }
        (upgraded, None) => upgraded?,
    }
    Ok(connection)
}

/// Replaces the rows inside the file, so that a kill or another process using it does no harm.
fn replace_portfolio(
    connection: &mut Connection,
    path: &Path,
    backup: &Backup,
    now: Timestamp,
) -> Result<()> {
    let backups = AutomaticBackups::of(path);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let made = backups.make(path, Reason::Restore, now)?;
    checkpoint("backed up")
        .and_then(|()| replace_content(backup.connection(), &transaction))
        .and_then(|()| checkpoint("rows replaced"))
        .inspect_err(|_| backups.discard(made))?;
    transaction.commit()?;
    checkpoint("committed")?;
    backups.prune(made);
    Ok(())
}

/// Puts the backup in the place of a file that is no usable database.
fn replace_unreadable(path: &Path, backup: &Backup, now: Timestamp) -> Result<()> {
    // SQLite would apply what these hold to whatever file has the name they belong to.
    let companions = ["-journal", "-wal", "-shm"].map(|suffix| {
        let mut name = OsString::from(path);
        name.push(suffix);
        PathBuf::from(name)
    });
    let mut files = vec![path.to_owned()];
    files.extend_from_slice(&companions);
    AutomaticBackups::of(path).set_aside(&files, now)?;
    checkpoint("set aside")?;
    for companion in companions {
        match fs::remove_file(companion) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    checkpoint("journal removed")?;
    remove_partials(folder_of(path))?;
    write_copy(backup.connection(), path)?;
    checkpoint("file replaced")
}

/// Whether the file holds something this version cannot use as its database.
fn is_unreadable(error: &Error) -> bool {
    match error {
        Error::NewerSchema { .. } | Error::Corrupt { .. } => true,
        Error::Sqlite(error) => matches!(
            error.sqlite_error_code(),
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        ),
        _ => false,
    }
}

pub(crate) fn require_scope(db: &Connection, scope: Scope) -> Result<()> {
    if let Some(account) = scope.account() {
        select_id::<Account>(db, &account.to_string())?;
    }
    if let Some(asset) = scope.asset() {
        select_id::<Asset>(db, &asset.to_string())?;
    }
    Ok(())
}

/// Makes a change, and refuses it if a holding of the scopes then sells more than it has. Only a
/// [merge](Store::merge) leaves such a holding: every change of it is accepted, because correcting
/// it can take several.
pub(crate) fn keep_covered(
    db: &Connection,
    scopes: &[Scope],
    change: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let errors = || -> Result<BTreeMap<_, _>> {
        let errors = scopes.iter().map(|&scope| holding_errors(db, scope));
        Ok(errors
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect())
    };
    let before = errors()?;
    change()?;
    let mut after = errors()?.into_iter();
    match after.find(|(holding, _)| !before.contains_key(holding)) {
        Some((_, error)) => Err(error),
        None => Ok(()),
    }
}

/// Holdings of the scope whose units cannot be counted, usually because a sale exceeds the units
/// held at that moment in its account.
pub(crate) fn holding_errors(
    db: &Connection,
    scope: Scope,
) -> Result<BTreeMap<(AssetId, AccountId), Error>> {
    let transactions = read_transactions(db, scope)?;
    let mut holdings: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for transaction in &transactions {
        holdings
            .entry((transaction.asset, transaction.account))
            .or_default()
            .push(transaction);
    }
    let mut errors = BTreeMap::new();
    for (holding, transactions) in holdings {
        let splits = read_dated(db, holding.0)?;
        if let Err(error) = check(&timeline(transactions, &splits)) {
            errors.insert(holding, error);
        }
    }
    Ok(errors)
}

fn delete_dated<T: Record>(db: &Connection, asset: AssetId, date: Date, now: &str) -> Result<()> {
    let values = [now, &asset.to_string(), &date.to_string()];
    require_change::<T>(tombstone::<T>(db, "asset_id = ?2 AND date = ?3", &values)?)
}

/// What an asset has on some days, such as splits or prices, by date.
pub(crate) fn read_dated<T: Record>(db: &Connection, asset: AssetId) -> Result<Vec<T>> {
    select(db, "asset_id = ?1 ORDER BY date", &[&asset.to_string()])
}

fn read_deleted_by_hand(db: &Connection, asset: AssetId) -> Result<Vec<Date>> {
    let sql = "SELECT date FROM price
               WHERE asset_id = ?1 AND fetched = 0 AND deleted_at IS NOT NULL ORDER BY date";
    let mut statement = db.prepare(sql)?;
    let days = statement.query_map([asset.to_string()], |row| row.get::<_, String>(0))?;
    let read = |day: rusqlite::Result<String>| {
        day?.parse().map_err(|_| Error::Corrupt {
            table: PricePoint::TABLE,
            column: "date",
        })
    };
    days.map(read).collect()
}

/// The account of an income, and its asset if it has one.
fn scope_of(income: &Income) -> Scope {
    match income.kind.asset() {
        Some(asset) => Scope::Holding(income.account, asset),
        None => Scope::Account(income.account),
    }
}

/// Refuses an unknown account, and a second known balance of the same day and currency.
fn require_free_balance(db: &Connection, entry: &CashEntry) -> Result<()> {
    let account = Scope::Account(entry.account);
    require_scope(db, account)?;
    let others = read_cash(db, account)?;
    let mut others = others.iter().filter(|other| other.id != entry.id);
    if others.any(|other| is_same_balance(other, entry)) {
        return Err(Error::BalanceTaken(entry.date));
    }
    Ok(())
}

/// Whether both are the known balance of one account, day and currency.
fn is_same_balance(a: &CashEntry, b: &CashEntry) -> bool {
    a.is_balance()
        && b.is_balance()
        && (a.account, a.date, a.currency) == (b.account, b.date, b.currency)
}

fn balances_on(
    db: &Connection,
    scope: Scope,
    entries: &[CashEntry],
    day: Date,
) -> Result<Vec<CashBalance>> {
    if !entries.iter().any(CashEntry::is_balance) {
        return Ok(Vec::new());
    }
    let transactions = read_transactions(db, scope)?;
    let ledgers = Ledger::of_accounts(entries.iter(), &transactions, &read_incomes(db, scope)?)?;
    let rates = Rates::read(db)?;
    let balances = ledgers
        .iter()
        .map(|(&account, ledger)| ledger.balances(account, day, &rates));
    Ok(balances.collect::<Result<Vec<_>>>()?.concat())
}

/// Whether something the user entered refers to the account or asset.
fn is_used(db: &Connection, scope: Scope) -> Result<bool> {
    Ok(!read_transactions(db, scope)?.is_empty()
        || !read_incomes(db, scope)?.is_empty()
        || !read_cash(db, scope)?.is_empty())
}

pub(crate) fn read_transactions(db: &Connection, scope: Scope) -> Result<Vec<Transaction>> {
    read_scope(db, scope)
}

pub(crate) fn read_incomes(db: &Connection, scope: Scope) -> Result<Vec<Income>> {
    read_scope(db, scope)
}

/// Known balances, deposits and withdrawals, by date. An asset has none.
pub(crate) fn read_cash(db: &Connection, scope: Scope) -> Result<Vec<CashEntry>> {
    match scope {
        Scope::Portfolio | Scope::Account(_) => read_scope(db, scope),
        Scope::Asset(_) | Scope::Holding(..) => Ok(Vec::new()),
    }
}

/// What an account or asset did, by date.
fn read_scope<T: Record>(db: &Connection, scope: Scope) -> Result<Vec<T>> {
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

pub(crate) fn read_rates(db: &Connection) -> Result<Vec<ExchangeRate>> {
    select(db, "TRUE ORDER BY date", &[])
}

#[cfg(test)]
mod tests;
