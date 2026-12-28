//! Tests of the application as one program, so that they share one set of helpers.
#![cfg(test)]

mod android;
mod backup;
mod commands;
mod common;
#[path = "../../../market/tests/market/fake.rs"]
mod fake;
mod manual;
mod merge;
mod overview;
mod store_file;
mod update;
