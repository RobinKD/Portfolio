//! Files to exchange events with a spreadsheet or another application: a CSV table or JSON.
//!
//! They hold what the user entered. A [`Backup`](crate::Backup) also holds prices, rates, links,
//! deletions and dates of change, and is what a portfolio is restored from.

mod entry;
mod export;
mod text;

pub use entry::{EventKind, Field};
pub use export::Format;
