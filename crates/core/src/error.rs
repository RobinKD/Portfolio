//! Errors of the library.

use std::fmt::Write as _;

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
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    #[error("the tax withheld must not be above the gross amount")]
    TaxAboveGross,
    #[error("a time must be between 00:00 and 23:59")]
    InvalidTime,
    #[error("the period ends before it starts")]
    InvalidPeriod,
    #[error("a calculation is too large to represent")]
    Overflow,
    #[error("on {date}, account {account} would sell more units of asset {asset} than it holds")]
    Oversell {
        account: AccountId,
        asset: AssetId,
        /// Date of the first sale that is not covered.
        date: Date,
    },
    #[error(
        "on {date}, account {account} would buy back more units of asset {asset} than it sold short"
    )]
    OverBuyBack {
        account: AccountId,
        asset: AssetId,
        /// Date of the first purchase of more than what is owed.
        date: Date,
    },
    /// Units sold short must be bought back before any can be held.
    #[error("on {date}, account {account} would buy asset {asset} while it is sold short")]
    BuyWhileShort {
        account: AccountId,
        asset: AssetId,
        date: Date,
    },
    /// Units held must be sold before any can be sold short.
    #[error("on {date}, account {account} would sell asset {asset} short while it holds some")]
    ShortWhileHeld {
        account: AccountId,
        asset: AssetId,
        date: Date,
    },
    /// Prices or exchange rates needed by the calculation are not recorded.
    #[error("missing market data: {}", describe(.0))]
    MissingData(Vec<Missing>),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("the {0} still has transactions, dividends, interest or cash")]
    InUse(&'static str),
    /// Its prices come in the currency of its listing: unlink it first.
    #[error("the currency of an asset linked to a source cannot change")]
    CurrencyLinked,
    #[error("the asset already has another split on {0}")]
    DateTaken(Date),
    #[error("the account already has another known balance in this currency on {0}")]
    BalanceTaken(Date),
    /// Only a [merge](crate::Store::merge) leaves them.
    #[error("an account has two different known balances in one currency on {0}")]
    TwoBalances(Date),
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
    #[error("the file is not a backup of a portfolio")]
    NotAPortfolio,
    #[error("the file is larger than any portfolio")]
    TooLarge,
    #[error("the file is neither a text table nor an export of this application")]
    NotATable,
    #[error("the file was exported by a newer version of the application")]
    NewerExport,
    /// A quote that never ends, or a row or cell without end.
    #[error("the file cannot be read as a table from line {0}")]
    MalformedTable(u32),
    #[error("the name of a tag is too long or has a semicolon")]
    InvalidTag,
    #[error("another tag has this name")]
    TagNameTaken,
    #[error("there are too many tags")]
    TooManyTags,
    #[error("the note is too long")]
    NoteTooLong,
    /// What was shown to the user no longer is what would happen.
    #[error("the portfolio changed since the import was prepared")]
    Outdated,
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl Error {
    /// Whether the transactions of a holding cannot have happened, which only a
    /// [merge](crate::Store::merge) leaves. It concerns this holding and what includes it.
    #[must_use]
    pub const fn is_impossible_holding(&self) -> bool {
        self.exceeds_units()
            || matches!(
                self,
                Self::BuyWhileShort { .. } | Self::ShortWhileHeld { .. }
            )
    }

    /// Whether a value of the database is none that the application writes, and nothing else failed.
    pub(crate) const fn is_malformed(&self) -> bool {
        matches!(
            self,
            Self::Corrupt { .. }
                | Self::Sqlite(
                    rusqlite::Error::FromSqlConversionFailure(..)
                        | rusqlite::Error::InvalidColumnType(..)
                        | rusqlite::Error::Utf8Error(..)
                )
        )
    }

    /// Whether a sale or a purchase takes away more units than there are, so that a smaller quantity
    /// corrects it.
    pub(crate) const fn exceeds_units(&self) -> bool {
        matches!(self, Self::Oversell { .. } | Self::OverBuyBack { .. })
    }
}

/// Market data a calculation needed and did not find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Missing {
    /// No price of this asset on or before the date.
    Price { asset: AssetId, date: Date },
    /// No exchange rate on or before the date.
    ExchangeRate { date: Date },
}

fn describe(missing: &[Missing]) -> String {
    let mut text = String::new();
    for (index, item) in missing.iter().enumerate() {
        let separator = if index == 0 { "" } else { ", " };
        // Writing to a String cannot fail.
        let _ = match item {
            Missing::Price { asset, date } => {
                write!(text, "{separator}price of asset {asset} on {date}")
            }
            Missing::ExchangeRate { date } => {
                write!(text, "{separator}EUR/USD rate on {date}")
            }
        };
    }
    text
}
