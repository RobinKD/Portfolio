//! Core of the portfolio tracker: domain types, performance calculations and SQLite storage.
//!
//! No interface or network code lives here. Start with [`Store`], which records the entities of
//! [`domain`] and computes a [`Performance`]. A [`Backup`] is a checked copy of it to restore.

mod automatic;
mod backup;
mod dividend;
pub mod domain;
mod error;
mod fault;
mod file;
mod market;
mod math;
mod migration;
mod performance;
mod position;
mod rates;
mod record;
mod report;
mod series;
mod store;

pub use automatic::{AutomaticBackup, AutomaticBackups, Reason};
pub use backup::{Backup, Summary};
pub use dividend::{DividendKey, ProposedDividend, ReceivedDividend};
pub use error::{Error, Missing, Result};
pub use file::replace_file;
pub use market::{PendingSplit, PriceHistory, PriceRequest, RateRequest, Recorded};
pub use performance::{Performance, Period};
pub use report::Report;
pub use series::{Series, SeriesInput, Trade};
pub use store::{Clock, Scope, Store};
