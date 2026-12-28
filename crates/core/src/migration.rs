//! Versions of the database schema.

use rusqlite::{Connection, ErrorCode, TransactionBehavior};

use crate::{Error, Result};

/// Migration `n` (from 0) brings a file from schema version `n` to `n + 1`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Migrations(&'static [&'static str]);

/// Type, name, table and definition of everything in a schema, without the parts of the definition
/// that have no meaning.
type Schema = Vec<(String, String, String, Option<String>)>;

impl Migrations {
    pub(crate) const fn new(migrations: &'static [&'static str]) -> Self {
        Self(migrations)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "a constant cannot use try_from, and there are a few migrations"
    )]
    pub(crate) const fn newest(self) -> u32 {
        self.0.len() as u32
    }

    /// Schema version of the file, between 0 for an empty one and the newest one.
    pub(crate) fn version_of(self, db: &Connection) -> Result<usize> {
        let found: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let supported = version_number(self.0.len());
        if found > supported {
            return Err(Error::NewerSchema { found, supported });
        }
        usize::try_from(found).map_err(|_| Error::Corrupt {
            table: "pragma",
            column: "user_version",
        })
    }

    /// Whether the file has the schema of this version, and nothing more or less.
    pub(crate) fn matches(self, version: usize, db: &Connection) -> Result<bool> {
        let applied = Self(self.0.get(..version).unwrap_or(self.0));
        let mut expected = Connection::open_in_memory()?;
        applied.apply(&mut expected, |_| Ok(()))?;
        Ok(schema(&expected)? == schema(db)?)
    }

    /// Upgrades the file in one step. `before` runs if there is something to do, with the current
    /// version, while no other process can change the file; its failure stops the upgrade.
    pub(crate) fn apply(
        self,
        connection: &mut Connection,
        before: impl FnOnce(usize) -> Result<()>,
    ) -> Result<()> {
        if self.version_of(connection)? == self.0.len() {
            return Ok(());
        }
        // Look again under the write lock: another process may just have upgraded the file.
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version = self.version_of(&transaction)?;
        let pending = self.0.get(version..).unwrap_or_default();
        if pending.is_empty() {
            return Ok(());
        }
        before(version)?;
        for migration in pending {
            transaction
                .execute_batch(migration)
                .map_err(migration_error)?;
        }
        transaction.pragma_update(None, "user_version", version_number(self.0.len()))?;
        transaction.commit()?;
        Ok(())
    }
}

/// A constraint can only refuse rows the application never wrote: the file is damaged, which lets a
/// backup replace it.
fn migration_error(error: rusqlite::Error) -> Error {
    if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) {
        Error::Corrupt {
            table: "any",
            column: "any",
        }
    } else {
        error.into()
    }
}

fn version_number(migrations: usize) -> i64 {
    // A handful of migrations always fits.
    i64::try_from(migrations).unwrap_or(i64::MAX)
}

fn schema(db: &Connection) -> Result<Schema> {
    let sql = "SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name";
    let mut statement = db.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        let definition: Option<String> = row.get(3)?;
        let definition = definition.map(|sql| significant(&sql));
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, definition))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// SQLite rewrites the definitions that an `ALTER TABLE` of a migration changes, and its versions
/// may differ in spaces and in the quotes around names. A backup must not be refused for that.
/// Nothing can hide there: our definitions hold no text values, so any other difference counts.
fn significant(sql: &str) -> String {
    sql.chars()
        .filter(|&c| c != '"' && !c.is_ascii_whitespace())
        .collect()
}
