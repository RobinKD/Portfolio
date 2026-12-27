//! Core of the portfolio tracker: domain types and SQLite storage.
//!
//! No interface or network code lives here. Start with [`Store`], which records the entities of
//! [`domain`].

pub mod domain;
mod error;
mod math;
mod position;
mod record;
mod store;

pub use error::{Error, Result};
pub use store::{Clock, Scope, Store};
