//! Errors of the library.

use jiff::civil::Date;

use crate::domain::{AccountId, AssetId};

/// Result of the library's fallible functions.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong in the library.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("a name must not be empty")]
    EmptyName,
    #[error("{0} must be greater than zero")]
    NotPositive(&'static str),
    #[error("{0} must not be negative")]
    Negative(&'static str),
    #[error("a calculation is too large to represent")]
    Overflow,
    #[error("on {date}, account {account} would sell more units of asset {asset} than it holds")]
    Oversell {
        account: AccountId,
        asset: AssetId,
        /// Date of the first sale that is not covered.
        date: Date,
    },
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("the {0} still has transactions")]
    InUse(&'static str),
    #[error(
        "the file uses schema version {found}, but this version of the application only supports \
         up to {supported}; update the application to open it"
    )]
    NewerSchema { found: i64, supported: i64 },
    #[error("invalid value in the database: {table}.{column}")]
    Corrupt {
        table: &'static str,
        column: &'static str,
    },
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}
