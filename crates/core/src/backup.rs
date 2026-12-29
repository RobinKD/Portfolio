//! Reading a backup, which may come from anyone, and copying a portfolio from one file to another.
//!
//! A backup is a database file, but it never becomes the live one: its rows are read through the
//! domain types and written to a database this application creates.

use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File, Permissions},
    io::{self, Read, Write},
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::Path,
};

use jiff::Timestamp;
use rusqlite::{Connection, OpenFlags, config::DbConfig, types::ValueRef};
use tempfile::{NamedTempFile, TempDir};

use crate::{
    Error, Result,
    alert::{Watched, read_states, write_state},
    dividend::{DividendAnswer, ReportedDividend},
    domain::{
        Account, Alert, Asset, CashEntry, ExchangeRate, Income, ManualItem, ManualValue,
        PricePoint, Split, Transaction,
    },
    file::replace_file,
    market::{Link, ReportedSplit},
    merge::copy_labels,
    migration::Migrations,
    record::{Record, copy_rows, parse_stamp, select},
    store::{MIGRATIONS, Scope, holding_errors},
};

/// Start of every SQLite file.
const HEADER: &[u8; 16] = b"SQLite format 3\0";
/// Many times the size of a large portfolio, and small enough for a phone.
const MAX_SIZE: u64 = 256 << 20;

/// What a portfolio contains, to recognise it before replacing it. Deleted entries don't count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub accounts: i64,
    pub assets: i64,
    pub transactions: i64,
    /// Dividends and interest.
    pub incomes: i64,
    /// Known balances, deposits and withdrawals.
    pub cash_entries: i64,
    /// Things without a market price, and debts.
    pub manual_items: i64,
    pub alerts: i64,
    /// Assets the user follows.
    pub watched: i64,
    /// When the user last added, edited or deleted anything. Fetched values don't count.
    pub last_change: Option<Timestamp>,
}

impl Summary {
    pub(crate) fn of(db: &Connection) -> Result<Self> {
        let count = |table: &str| -> Result<i64> {
            let sql = format!("SELECT count(*) FROM \"{table}\" WHERE deleted_at IS NULL");
            Ok(db.query_row(&sql, [], |row| row.get(0))?)
        };
        let last_change: Option<String> = db.query_row(
            "SELECT max(updated_at) FROM (
                 SELECT updated_at FROM account
                 UNION ALL SELECT updated_at FROM asset
                 UNION ALL SELECT updated_at FROM \"transaction\"
                 UNION ALL SELECT updated_at FROM income
                 UNION ALL SELECT updated_at FROM cash_entry
                 UNION ALL SELECT updated_at FROM manual_item
                 UNION ALL SELECT updated_at FROM manual_value
                 UNION ALL SELECT updated_at FROM split
                 UNION ALL SELECT updated_at FROM price WHERE fetched = 0
                 UNION ALL SELECT updated_at FROM exchange_rate WHERE fetched = 0
                 UNION ALL SELECT updated_at FROM market_link
                 UNION ALL SELECT updated_at FROM reported_split WHERE ignored = 1
                 UNION ALL SELECT updated_at FROM dividend_answer
                 UNION ALL SELECT updated_at FROM alert
                 UNION ALL SELECT updated_at FROM watched_asset
                 UNION ALL SELECT updated_at FROM tag
                 UNION ALL SELECT updated_at FROM asset_tag
                 UNION ALL SELECT updated_at FROM transaction_tag
                 UNION ALL SELECT updated_at FROM income_tag
                 UNION ALL SELECT updated_at FROM account_note
                 UNION ALL SELECT updated_at FROM asset_note
             )",
            [],
            |row| row.get(0),
        )?;
        Ok(Self {
            accounts: count(Account::TABLE)?,
            assets: count(Asset::TABLE)?,
            transactions: count(Transaction::TABLE)?,
            incomes: count(Income::TABLE)?,
            cash_entries: count(CashEntry::TABLE)?,
            manual_items: count(ManualItem::TABLE)?,
            alerts: count(Alert::TABLE)?,
            watched: count(Watched::TABLE)?,
            last_change: last_change
                .map(|text| {
                    parse_stamp(&text).ok_or(Error::Corrupt {
                        table: "any",
                        column: "updated_at",
                    })
                })
                .transpose()?,
        })
    }
}

/// A backup that was read and checked completely, ready to replace the portfolio. It is a private
/// copy, deleted when dropped: what happens to the original file no longer matters.
pub struct Backup {
    // Closed before its folder is deleted.
    connection: Connection,
    _folder: TempDir,
    summary: Summary,
}

impl fmt::Debug for Backup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Backup").finish_non_exhaustive()
    }
}

impl Backup {
    /// Reads a backup, upgrading its schema if it comes from an older version. The temporary copies
    /// go to a new folder in `workspace`.
    ///
    /// Refuses what is not a portfolio ([`Error::NotAPortfolio`]), comes from a newer version
    /// ([`Error::NewerSchema`]) or is far too large ([`Error::TooLarge`]). Any other error but
    /// [`Error::Io`] means that the file is damaged, or that this application did not write it.
    pub fn read(source: impl Read, workspace: &Path) -> Result<Self> {
        Self::read_with(source, workspace, MIGRATIONS)
    }

    /// Reads the database of another installation, even while it is used. Nothing is written to that
    /// file or next to it.
    pub fn of_database(database: &Path, workspace: &Path) -> Result<Self> {
        if fs::metadata(database)?.len() > MAX_SIZE {
            return Err(Error::TooLarge);
        }
        let source = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        distrust(&source)?;
        let copy = NamedTempFile::new_in(workspace)?;
        write_copy(&source, copy.path())?;
        Self::read(File::open(copy.path())?, workspace)
    }

    pub(crate) fn read_with(
        source: impl Read,
        workspace: &Path,
        migrations: Migrations,
    ) -> Result<Self> {
        let folder = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(workspace)?;
        let received = folder.path().join("received.db");
        receive(source, &received)?;
        let mut received = Connection::open(received)?;
        distrust(&received)?;
        check_file(&received, migrations)?;
        migrations.apply(&mut received, |_| Ok(()))?;

        let mut connection = Connection::open(folder.path().join("checked.db"))?;
        migrations.apply(&mut connection, |_| Ok(()))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let transaction = connection.transaction()?;
        replace_content(&received, &transaction)?;
        transaction.commit()?;
        Ok(Self {
            summary: Summary::of(&connection)?,
            connection,
            _folder: folder,
        })
    }

    #[must_use]
    pub const fn summary(&self) -> Summary {
        self.summary
    }

    pub(crate) const fn connection(&self) -> &Connection {
        &self.connection
    }
}

/// Copies the file to a private one, as far as it can be a portfolio.
fn receive(mut source: impl Read, target: &Path) -> Result<()> {
    let mut header = Vec::new();
    source
        .by_ref()
        .take(HEADER.len() as u64)
        .read_to_end(&mut header)?;
    if header != HEADER {
        return Err(Error::NotAPortfolio);
    }
    let mut target = File::create_new(target)?;
    target.write_all(&header)?;
    // One byte more than allowed tells that there is too much.
    if io::copy(&mut source.take(MAX_SIZE), &mut target)? == MAX_SIZE {
        return Err(Error::TooLarge);
    }
    Ok(())
}

/// Settings SQLite recommends for a file that may have been made to harm: nothing in its schema
/// can run code or change SQLite's own tables.
fn distrust(db: &Connection) -> Result<()> {
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
    db.pragma_update(None, "cell_size_check", true)?;
    Ok(())
}

/// Checks that the file has exactly the schema of its version, then that it is intact.
fn check_file(db: &Connection, migrations: Migrations) -> Result<()> {
    let version = match migrations.version_of(db) {
        // Many applications use SQLite and number their schema.
        Err(Error::NewerSchema { .. }) if !has_our_tables(db)? => return Err(Error::NotAPortfolio),
        version => version?,
    };
    if version == 0 || !migrations.matches(version, db)? {
        return Err(Error::NotAPortfolio);
    }
    // Only now: this check runs the constraints of the schema.
    let damage: String = db.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    if damage == "ok" {
        Ok(())
    } else {
        Err(Error::Corrupt {
            table: "pragma",
            column: "integrity_check",
        })
    }
}

fn has_our_tables(db: &Connection) -> Result<bool> {
    let sql = "SELECT count(*) FROM sqlite_schema
               WHERE type = 'table' AND name IN ('account', 'asset', 'transaction')";
    Ok(db.query_row(sql, [], |row| row.get::<_, i64>(0))? == 3)
}

/// Replaces every row of `to`, deleted ones included, by those of `from`, and checks the result.
/// What this device knows of its alerts stays, for those that are still there. The caller commits it.
pub(crate) fn replace_content(from: &Connection, to: &Connection) -> Result<()> {
    let states = read_states(to)?;
    // Rows go after those that refer to them, and come back in the opposite order.
    to.execute_batch(
        "DELETE FROM asset_tag; DELETE FROM transaction_tag; DELETE FROM income_tag; DELETE FROM tag;
         DELETE FROM account_note; DELETE FROM asset_note;
         DELETE FROM alert_state; DELETE FROM alert; DELETE FROM watched_asset;
         DELETE FROM dividend_answer; DELETE FROM reported_dividend; DELETE FROM reported_split; DELETE FROM market_link; DELETE FROM exchange_rate;
         DELETE FROM price; DELETE FROM split; DELETE FROM cash_entry; DELETE FROM income; DELETE FROM \"transaction\";
         DELETE FROM manual_value; DELETE FROM manual_item;
         DELETE FROM asset; DELETE FROM account;",
    )?;
    copy_rows::<Account>(from, to)?;
    copy_rows::<Asset>(from, to)?;
    copy_rows::<Transaction>(from, to)?;
    copy_rows::<Income>(from, to)?;
    copy_rows::<CashEntry>(from, to)?;
    copy_rows::<ManualItem>(from, to)?;
    copy_rows::<ManualValue>(from, to)?;
    copy_rows::<Split>(from, to)?;
    copy_rows::<PricePoint>(from, to)?;
    copy_rows::<ExchangeRate>(from, to)?;
    copy_rows::<Link>(from, to)?;
    copy_rows::<ReportedSplit>(from, to)?;
    copy_rows::<ReportedDividend>(from, to)?;
    copy_rows::<DividendAnswer>(from, to)?;
    copy_rows::<Alert>(from, to)?;
    copy_rows::<Watched>(from, to)?;
    copy_labels(from, to)?;
    let kept: Vec<Alert> = select(to, "TRUE", &[])?;
    let kept: BTreeSet<_> = kept.into_iter().map(|alert| alert.id).collect();
    for state in states.iter().filter(|state| kept.contains(&state.alert)) {
        write_state(to, state)?;
    }
    require_live_references(to)?;
    // A merged portfolio can sell more than it holds until the user corrects it, and its backups must
    // stay readable. Any other error is one no entry leaves: units too many to count.
    let errors = holding_errors(to, Scope::Portfolio)?.into_values();
    let mut errors = errors.filter(|error| !error.is_impossible_holding());
    errors.next().map_or(Ok(()), Err)
}

/// An account or asset in use can't be deleted, and an asset is deleted with all that describes it,
/// like a manual item with its values.
fn require_live_references(db: &Connection) -> Result<()> {
    for (table, column, target) in [
        (Transaction::TABLE, "account_id", Account::TABLE),
        (Transaction::TABLE, "asset_id", Asset::TABLE),
        (Income::TABLE, "account_id", Account::TABLE),
        (Income::TABLE, "asset_id", Asset::TABLE),
        (CashEntry::TABLE, "account_id", Account::TABLE),
        (ManualValue::TABLE, "item_id", ManualItem::TABLE),
        (Split::TABLE, "asset_id", Asset::TABLE),
        (PricePoint::TABLE, "asset_id", Asset::TABLE),
        (Link::TABLE, "asset_id", Asset::TABLE),
        (ReportedSplit::TABLE, "asset_id", Asset::TABLE),
        (ReportedDividend::TABLE, "asset_id", Asset::TABLE),
        (DividendAnswer::TABLE, "account_id", Account::TABLE),
        (DividendAnswer::TABLE, "asset_id", Asset::TABLE),
        (Alert::TABLE, "asset_id", Asset::TABLE),
        (Watched::TABLE, "asset_id", Asset::TABLE),
    ] {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM \"{table}\" source JOIN \"{target}\" target
                            ON target.id = source.{column}
                            WHERE source.deleted_at IS NULL AND target.deleted_at IS NOT NULL)"
        );
        if db.query_row(&sql, [], |row| row.get(0))? {
            return Err(Error::Corrupt { table, column });
        }
    }
    Ok(())
}

/// Writes a complete and consistent copy of the database, also while it is used.
pub(crate) fn write_copy(db: &Connection, target: &Path) -> Result<()> {
    replace_file(target, |copy| {
        // As bytes: a path is not always valid text.
        let path = copy.path().as_os_str().as_bytes();
        db.execute("VACUUM INTO ?1", [ValueRef::Text(path)])?;
        Ok(())
    })
}
