//! Tests of the application as one program, so that they share one set of helpers.
#![cfg(test)]

mod alerts;
mod allocation;
mod android;
mod background;
mod backup;
mod benchmark;
mod commands;
mod common;
mod exchange;
#[path = "../../../market/tests/market/fake.rs"]
mod fake;
mod fire;
#[cfg(target_os = "linux")]
mod linux;
mod manual;
mod merge;
mod mood;
mod notice;
#[cfg(target_os = "linux")]
mod open;
mod overview;
mod ranking;
mod risks;
mod store_file;
mod streak;
mod sync;
mod sync_peer;
mod tags;
mod update;
