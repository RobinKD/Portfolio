//! Checking the alerts without the application, which may be open at the same time.
//!
//! The answers of the sources are kept aside, then recorded together with what the alerts find: the
//! application never sees a part of them, and nothing is left of a check that stops in the middle.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use jiff::civil::Date;
use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

use crate::{
    Clock, Error, FiredAlert, PriceHistory, PriceRequest, RateRequest, Recorded, Report, Result,
    Scope, Store,
    alert::{check, read_alerts},
    domain::{AlertRule, Asset, AssetId, Currency, Rate, Transaction, TransactionKind},
    market::{is_current, judge_prices, record_prices, record_rates},
    record::{select_id, stamp},
    store::{MIGRATIONS, read_transactions},
};

/// What the alerts that are not paused look at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlertNeeds {
    pub assets: BTreeSet<AssetId>,
    /// Those that amounts in the other currency are converted to.
    pub currencies: BTreeSet<Currency>,
}

/// What the sources answered, before it is recorded.
#[derive(Debug, Clone, Default)]
pub struct Answers {
    pub prices: Vec<(PriceRequest, PriceHistory)>,
    pub rates: Vec<(RateRequest, BTreeMap<Date, Rate>)>,
}

impl Store {
    /// Opens a file that has exactly the schema of this version. Unlike [`Self::open`], it neither
    /// creates nor upgrades one: `None` leaves it to the application.
    pub fn open_current(path: &Path, clock: Clock) -> Result<Option<Self>> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = match Connection::open_with_flags(path, flags) {
            Err(error) if error.sqlite_error_code() == Some(ErrorCode::CannotOpen) => {
                return Ok(None);
            }
            connection => connection?,
        };
        if !is_current_schema(&connection)? {
            return Ok(None);
        }
        let mut store = Self::ready(connection, clock)?;
        store.path = Some(path.to_owned());
        Ok(Some(store))
    }

    /// `None` without any alert to check.
    pub fn alert_needs(&self, today: Date) -> Result<Option<AlertNeeds>> {
        let db = self.connection.unchecked_transaction()?;
        let mut alerts = read_alerts(&db)?;
        alerts.retain(|alert| !alert.paused);
        if alerts.is_empty() {
            return Ok(None);
        }
        let mut needs = AlertNeeds::default();
        for alert in alerts {
            needs.assets.extend(alert.rule.asset());
            match alert.rule {
                AlertRule::Price { .. } | AlertRule::DayChange { .. } => {}
                AlertRule::Gain { asset, .. } => {
                    let currency = select_id::<Asset>(&db, &asset.to_string())?.currency;
                    let transactions = read_transactions(&db, Scope::Asset(asset))?;
                    if transactions.iter().any(|t| t.needs_rate(currency)) {
                        needs.currencies.insert(currency);
                    }
                }
                AlertRule::Value { currency, .. } => {
                    let held = held_assets(&db, today, currency)?;
                    // The gain of what is sold short needs the amount it was sold for.
                    let is_sold = |t: &Transaction| {
                        t.kind == TransactionKind::ShortSell
                            && t.needs_rate(currency)
                            && held.iter().any(|asset| asset.id == t.asset)
                    };
                    if held.iter().any(|asset| asset.currency != currency)
                        || read_transactions(&db, Scope::Portfolio)?
                            .iter()
                            .any(is_sold)
                    {
                        needs.currencies.insert(currency);
                    }
                    needs.assets.extend(held.iter().map(|asset| asset.id));
                }
            }
        }
        Ok(Some(needs))
    }

    /// What [`Self::record_prices`] would do with this answer now. Nothing is recorded.
    pub fn judge_prices(&self, request: &PriceRequest, history: &PriceHistory) -> Result<Recorded> {
        let db = self.connection.unchecked_transaction()?;
        judge_prices(&db, request, history)
    }

    /// Records the answers and [checks the alerts](Self::check_alerts) in one step. An answer about
    /// something that changed since the request is left out. If another version of the application
    /// has upgraded the file since it was opened, nothing happens.
    pub fn record_and_check(&mut self, answers: &Answers, today: Date) -> Result<Vec<FiredAlert>> {
        let now = stamp(self.now());
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !is_current_schema(&transaction)? {
            return Ok(Vec::new());
        }
        // Before any is recorded, which changes what would be asked.
        let mut rates = Vec::new();
        for (request, answer) in &answers.rates {
            if is_current(&transaction, *request)? {
                rates.push(answer);
            }
        }
        for rates in rates {
            record_rates(&transaction, rates, &now)?;
        }
        for (request, history) in &answers.prices {
            // The other outcomes leave the prices as they are, for the next check.
            let _ = record_prices(&transaction, request, history, &now)?;
        }
        let fired = check(&transaction, today)?;
        transaction.commit()?;
        Ok(fired)
    }
}

/// Whether the file has the schema of this version, and not one to upgrade or a newer one.
fn is_current_schema(db: &Connection) -> Result<bool> {
    match MIGRATIONS.version_of(db) {
        Ok(version) => Ok(u32::try_from(version) == Ok(MIGRATIONS.newest())),
        Err(Error::NewerSchema { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Nothing if the units cannot be counted: the value of the portfolio cannot be checked either.
fn held_assets(db: &Connection, today: Date, currency: Currency) -> Result<Vec<Asset>> {
    let report = Report::read(db, Scope::Portfolio, today, vec![today], currency)?;
    let held = match report.held_assets() {
        Err(Error::Overflow) => return Ok(Vec::new()),
        Err(error) if error.is_impossible_holding() => return Ok(Vec::new()),
        held => held?,
    };
    let held = held.iter().map(|asset| select_id(db, &asset.to_string()));
    held.collect()
}
