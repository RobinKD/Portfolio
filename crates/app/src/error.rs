//! Errors as the interface receives them.

use std::io::ErrorKind;

use portfolio_core::{Error, Missing};
use portfolio_sync::CodeError;
use rusqlite::{ErrorCode, ffi::SQLITE_CONSTRAINT_PRIMARYKEY};
use serde::Serialize;

/// A stable `code` with the data its translation needs. It never holds SQL or a file path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ApiError {
    EmptyName,
    /// Text that is not a number, date or code the field accepts, or a number with too many digits.
    Invalid {
        field: &'static str,
    },
    NotPositive {
        field: &'static str,
    },
    Negative {
        field: &'static str,
    },
    /// A loss of more than 100 percent.
    AboveHundred,
    /// More tax withheld than the gross amount.
    TaxAboveGross,
    InvalidPeriod,
    /// The name of a tag is too long or has a semicolon.
    InvalidTag,
    /// Another tag has this name, perhaps with other capitals.
    TagNameTaken,
    TooManyTags,
    NoteTooLong,
    Overflow,
    Oversell {
        account: String,
        asset: String,
        date: String,
    },
    /// More units bought back than were sold short.
    OverBuyBack {
        account: String,
        asset: String,
        date: String,
    },
    BuyWhileShort {
        account: String,
        asset: String,
        date: String,
    },
    ShortWhileHeld {
        account: String,
        asset: String,
        date: String,
    },
    MissingData {
        missing: Vec<MissingData>,
    },
    NotFound {
        entity: &'static str,
    },
    InUse {
        entity: &'static str,
    },
    DateTaken {
        date: String,
    },
    /// The account has another known balance of this day and currency.
    BalanceTaken {
        date: String,
    },
    /// Two different balances are known for one day, account and currency.
    TwoBalances {
        date: String,
    },
    /// No source can be reached, for example without a network.
    Offline,
    Throttled,
    SourceUnavailable,
    /// The source answers in another way than it used to.
    SourceChanged,
    ListingNotFound,
    NoPrices,
    NoBrowser,
    /// An update got the current price, and the source has no other for this listing, which it calls
    /// so. No failure: asking again changes nothing.
    OnlyCurrentPrice {
        name: String,
    },
    /// The source no longer gives prices of this day, but only later ones.
    PriceTooOld,
    /// The time of a price to propose is still to come.
    InFuture,
    /// No exchange rate to convert a proposed price.
    NoRate,
    /// The prices of the listing are not in the currency of the asset.
    ListingCurrency {
        currency: String,
    },
    /// The new currency would change the meaning of recorded amounts: ask, then save as confirmed.
    CurrencyInUse,
    /// The prices of a linked asset come in the currency of its listing: unlink it first.
    CurrencyLinked,
    NewerSchema,
    Corrupt,
    StoreUnavailable,
    Database,
    /// Backups are made of the data on this device, which the demo does not touch.
    Demo,
    NotABackup,
    BackupNewer,
    BackupDamaged,
    BackupTooLarge,
    /// Its password would take too much memory to check.
    BackupTooCostly,
    /// The chosen file is encrypted: ask for its password, then unlock it.
    PasswordNeeded,
    WrongPassword,
    /// Another entry already has the identifier of the new one.
    IdTaken,
    FileUnreadable,
    /// Neither a table nor an export of this application.
    NotATable,
    /// The file has a quote, a row or a cell without end.
    MalformedTable {
        line: u32,
    },
    TableTooLarge,
    ExportNewer,
    /// What was shown is not what would happen any more: show it again.
    Outdated,
    /// The other installation was killed during a change. Only it may repair its file.
    OtherInterrupted,
    FileNotWritten,
    /// The system did not accept or remove what starts the checks of the alerts.
    ChecksNotScheduled,

    // Pairing and synchronising.
    /// Not on a wifi or wired network with IPv4.
    NoNetwork,
    PortsTaken,
    /// The other device does not answer.
    DeviceNotFound,
    CodeRefused,
    CodeIncomplete,
    CodeMistyped,
    NotACode,
    CodeOtherVersion,
    /// The code comes from this device.
    SameDevice,
    PairingExpired,
    PairingAttempts,
    PairingInterrupted,
    /// Only one of both devices still knows the other.
    DeviceForgotten,
    SyncBusy,
    PeerBusy,
    PeerStopped,
    SyncCancelled,
    SyncInterrupted,
    /// The data of this device has an older format than the one of the other.
    UpdateThisDevice,
    UpdateOtherDevice,
    UpdateBothDevices,
    /// What the other device sent is too large or no portfolio.
    PeerData,
    /// The clock of the other device is ahead by so many minutes, or behind if negative.
    ClocksDiffer {
        minutes: i64,
    },
    /// A backup was restored during the synchronisation.
    ReplacedMeanwhile,
    SyncFailed,
}

impl ApiError {
    /// Error of reading a file to import.
    pub(crate) fn from_table(error: Error) -> Self {
        match error {
            Error::NotATable => Self::NotATable,
            Error::MalformedTable(line) => Self::MalformedTable { line },
            Error::TooLarge => Self::TableTooLarge,
            Error::NewerExport => Self::ExportNewer,
            _ => Self::FileUnreadable,
        }
    }

    /// Error of reading a backup, which says nothing about the open portfolio.
    pub(crate) fn from_backup(error: Error) -> Self {
        match error {
            Error::NotFound(entity) => Self::NotFound { entity },
            Error::NotAPortfolio => Self::NotABackup,
            Error::NewerSchema { .. } => Self::BackupNewer,
            Error::TooLarge => Self::BackupTooLarge,
            // An encrypted file that was cut short or changed.
            Error::Io(error)
                if matches!(
                    error.kind(),
                    ErrorKind::InvalidData | ErrorKind::UnexpectedEof
                ) =>
            {
                Self::BackupDamaged
            }
            Error::Io(_) => Self::FileUnreadable,
            Error::Sqlite(error) => match error.sqlite_error_code() {
                // SQLite may not finish or undo the change in a file it only reads.
                Some(ErrorCode::ReadOnly) => Self::OtherInterrupted,
                Some(
                    ErrorCode::DiskFull
                    | ErrorCode::SystemIoFailure
                    | ErrorCode::CannotOpen
                    | ErrorCode::DatabaseBusy,
                ) => Self::FileUnreadable,
                _ => Self::BackupDamaged,
            },
            _ => Self::BackupDamaged,
        }
    }
}

/// Market data to enter before a result can be computed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MissingData {
    Price { asset: String, date: String },
    ExchangeRate { date: String },
}

impl From<&Missing> for MissingData {
    fn from(missing: &Missing) -> Self {
        match missing {
            Missing::Price { asset, date } => Self::Price {
                asset: asset.to_string(),
                date: date.to_string(),
            },
            Missing::ExchangeRate { date } => Self::ExchangeRate {
                date: date.to_string(),
            },
        }
    }
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        match error {
            Error::EmptyName => Self::EmptyName,
            Error::InvalidTag => Self::InvalidTag,
            Error::TagNameTaken => Self::TagNameTaken,
            Error::TooManyTags => Self::TooManyTags,
            Error::NoteTooLong => Self::NoteTooLong,
            // `data` names the field itself; these only cover values it does not build.
            Error::NotPositive(_) => Self::NotPositive { field: "amount" },
            Error::Negative(_) => Self::Negative { field: "amount" },
            Error::TaxAboveGross => Self::TaxAboveGross,
            Error::InvalidPeriod => Self::InvalidPeriod,
            Error::Overflow => Self::Overflow,
            Error::Oversell {
                account,
                asset,
                date,
            } => Self::Oversell {
                account: account.to_string(),
                asset: asset.to_string(),
                date: date.to_string(),
            },
            Error::OverBuyBack {
                account,
                asset,
                date,
            } => Self::OverBuyBack {
                account: account.to_string(),
                asset: asset.to_string(),
                date: date.to_string(),
            },
            Error::BuyWhileShort {
                account,
                asset,
                date,
            } => Self::BuyWhileShort {
                account: account.to_string(),
                asset: asset.to_string(),
                date: date.to_string(),
            },
            Error::ShortWhileHeld {
                account,
                asset,
                date,
            } => Self::ShortWhileHeld {
                account: account.to_string(),
                asset: asset.to_string(),
                date: date.to_string(),
            },
            Error::MissingData(missing) => Self::MissingData {
                missing: missing.iter().map(MissingData::from).collect(),
            },
            Error::NotFound(entity) => Self::NotFound { entity },
            Error::InUse(entity) => Self::InUse { entity },
            Error::DateTaken(date) => Self::DateTaken {
                date: date.to_string(),
            },
            Error::BalanceTaken(date) => Self::BalanceTaken {
                date: date.to_string(),
            },
            Error::TwoBalances(date) => Self::TwoBalances {
                date: date.to_string(),
            },
            Error::Outdated => Self::Outdated,
            Error::CurrencyLinked => Self::CurrencyLinked,
            Error::NewerSchema { .. } => Self::NewerSchema,
            Error::Corrupt { .. } => Self::Corrupt,
            Error::Io(_) => Self::StoreUnavailable,
            Error::Sqlite(error) => from_sqlite(&error),
            _ => Self::Database,
        }
    }
}

impl From<portfolio_market::Error> for ApiError {
    fn from(error: portfolio_market::Error) -> Self {
        use portfolio_market::Error;
        match error {
            Error::Offline => Self::Offline,
            Error::Throttled => Self::Throttled,
            Error::Unavailable => Self::SourceUnavailable,
            Error::NotFound => Self::ListingNotFound,
            Error::NoPrices => Self::NoPrices,
            Error::TooOld => Self::PriceTooOld,
            Error::Future => Self::InFuture,
            Error::Currency(currency) => Self::ListingCurrency { currency },
            _ => Self::SourceChanged,
        }
    }
}

impl From<portfolio_sync::Error> for ApiError {
    fn from(error: portfolio_sync::Error) -> Self {
        use portfolio_sync::Error;
        match error {
            Error::NoNetwork => Self::NoNetwork,
            Error::PortsTaken => Self::PortsTaken,
            Error::Cancelled => Self::SyncCancelled,
            Error::StoppedByPeer => Self::PeerStopped,
            Error::NotFound => Self::DeviceNotFound,
            Error::Refused => Self::CodeRefused,
            Error::Forgotten => Self::DeviceForgotten,
            Error::Busy => Self::SyncBusy,
            Error::PeerBusy => Self::PeerBusy,
            Error::SameDevice => Self::SameDevice,
            Error::OtherVersion { ours, theirs } if ours < theirs => Self::UpdateThisDevice,
            Error::OtherVersion { .. } => Self::UpdateOtherDevice,
            Error::OtherPurpose => Self::UpdateBothDevices,
            Error::TooLarge => Self::PeerData,
            Error::TimedOut | Error::Closed | Error::Damaged => Self::SyncInterrupted,
            _ => Self::SyncFailed,
        }
    }
}

impl From<CodeError> for ApiError {
    fn from(error: CodeError) -> Self {
        match error {
            CodeError::Incomplete => Self::CodeIncomplete,
            CodeError::Mistyped => Self::CodeMistyped,
            CodeError::OtherVersion => Self::CodeOtherVersion,
            _ => Self::NotACode,
        }
    }
}

fn from_sqlite(error: &rusqlite::Error) -> ApiError {
    // A deleted entry keeps its identifier.
    if error
        .sqlite_error()
        .is_some_and(|error| error.extended_code.get() == SQLITE_CONSTRAINT_PRIMARYKEY)
    {
        return ApiError::IdTaken;
    }
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => ApiError::Corrupt,
        Some(ErrorCode::CannotOpen | ErrorCode::PermissionDenied | ErrorCode::ReadOnly) => {
            ApiError::StoreUnavailable
        }
        _ => ApiError::Database,
    }
}
