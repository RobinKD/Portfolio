//! Core of the portfolio tracker: domain types, performance calculations and SQLite storage.
//!
//! No interface or network code lives here. Start with [`Store`], which records the entities of
//! [`domain`] and computes a [`Performance`].

pub mod domain;
mod error;
mod math;
mod performance;
mod position;
mod record;
mod store;

pub use error::{Error, Missing, Result};
pub use performance::{Performance, Period};
pub use store::{Clock, Scope, Store};
