//! Two devices on the loopback, through the public interface only, and an attacker between or beside
//! them that sees and changes bytes.
#![cfg(test)]

mod common;
mod pairing;
mod session;
