//! Alerts: what the user asked to be told, whether it is reached, and what this device already told.
//!
//! [`Store::check_alerts`] is the only thing that makes an alert fire. It needs no page, so that a
//! check in the background is the same as one while the application is open.

mod check;
mod state;

use jiff::civil::Date;
use rusqlite::{Connection, TransactionBehavior};
use rust_decimal::Decimal;

use crate::{
    Result, Scope, Store,
    domain::{Alert, AlertId, AlertRule, AssetId, Sum},
    record::{insert, require_change, select, select_id, tombstone, update, upsert},
    store::require_scope,
};
use check::Market;
use state::{State, read_state};
pub(crate) use state::{read_states, write_state};

/// Mark of an asset the user follows, held or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watched(pub(crate) AssetId);

/// What an alert looks at, now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// A price, a percentage with its sign or a value, like the threshold.
    pub value: Decimal,
    /// Whether the threshold is reached.
    pub reached: bool,
    /// Day of the price. `None` for the portfolio, whose prices can be of several days.
    pub price_day: Option<Date>,
}

/// Why an alert cannot be checked: it then neither fires nor is armed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unchecked {
    /// No unit of the asset is held or sold short, or nothing at all.
    NothingHeld,
    /// The units held cost nothing, or those sold short brought nothing, so that a gain has no percentage.
    NoCost,
    NoPrice(AssetId),
    /// There is no price in the week before the latest one to compare it with.
    NoEarlierPrice,
    /// The latest price is [old](crate::is_old_price).
    OldPrice(AssetId, Date),
    NoRate,
    /// A reported split waits for the user.
    PendingSplit(AssetId),
    /// The price is from before the split of this day, or this split is between both days compared:
    /// nothing tells whether the prices already count it.
    Split(AssetId, Date),
    /// The threshold is in the currency the asset had before.
    OtherCurrency,
    /// More units are sold than were held, or the transactions are
    /// [impossible](crate::Error::is_impossible_holding) for another reason.
    Oversold(AssetId),
    TooLarge,
}

/// The last time an alert fired on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fired {
    /// Local day.
    pub on: Date,
    /// What the alert looked at then.
    pub value: Decimal,
}

/// An alert that just fired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiredAlert {
    pub alert: Alert,
    pub fired: Fired,
}

/// An alert as this device sees it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertStatus {
    pub alert: Alert,
    /// The threshold in the units of today, if splits changed those of the price since it was
    /// entered. Rounded to show it.
    pub adjusted: Option<Decimal>,
    pub reading: std::result::Result<Reading, Unchecked>,
    /// Local day since which each check found it reached.
    pub reached_on: Option<Date>,
    /// What it told, until the user [dismisses](Store::dismiss_alert) it.
    pub unseen: Option<Fired>,
}

impl Store {
    /// Records an alert. If it is already reached, it only fires after a check found that it no
    /// longer was.
    pub fn add_alert(&mut self, alert: &Alert) -> Result<()> {
        self.write(|db, now| {
            require_asset(db, &alert.rule)?;
            insert(db, alert, now)
        })
    }

    /// Replaces the alert with the same id. With another rule, or once it is no longer paused, it
    /// starts again like a new one.
    ///
    /// A price threshold is as of the day it names. If it is still the one that was entered before,
    /// as splits [adjusted](AlertStatus::adjusted) it, nothing about it changes.
    pub fn update_alert(&mut self, alert: &Alert) -> Result<()> {
        self.write(|db, now| {
            require_asset(db, &alert.rule)?;
            let old: Alert = select_id(db, &alert.id.to_string())?;
            let mut alert = alert.clone();
            keep_threshold(db, &old.rule, &mut alert.rule)?;
            update(db, &alert, now)
        })
    }

    pub fn delete_alert(&mut self, alert: AlertId) -> Result<()> {
        self.write(|db, now| {
            let deleted = tombstone::<Alert>(db, "id = ?2", &[now, &alert.to_string()])?;
            require_change::<Alert>(deleted)
        })
    }

    pub fn alert(&self, alert: AlertId) -> Result<Alert> {
        select_id(&self.connection, &alert.to_string())
    }

    /// All alerts, by time of the last change: they have no name.
    pub fn alerts(&self) -> Result<Vec<Alert>> {
        read_alerts(&self.connection)
    }

    /// Checks every alert that is not paused, and returns those that fire. What this device knows of
    /// them is recorded in the same step: of two checks at once, only one finds an alert to fire.
    ///
    /// An alert fires once when its rule becomes true, and is armed again by a check that finds it
    /// false. It fires at most once each local day: if it becomes true again on the same day, it
    /// fires on the next one if it still is. The change of a day is about the day of its price: it
    /// fires at most once for each, and a new day starts from nothing.
    pub fn check_alerts(&mut self, today: Date) -> Result<Vec<FiredAlert>> {
        // Not `write`: a check is no change by the user, who does not go on with what a merge
        // brought back.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let fired = check(&transaction, today)?;
        transaction.commit()?;
        Ok(fired)
    }

    /// Every alert as it is now, without firing any.
    pub fn alert_statuses(&self, today: Date) -> Result<Vec<AlertStatus>> {
        let db = self.connection.unchecked_transaction()?;
        let mut market = Market::new(&db, today);
        let statuses = read_alerts(&db)?.into_iter().map(|alert| {
            let state = State::of(read_state(&db, alert.id)?.as_ref(), &alert);
            Ok(AlertStatus {
                adjusted: check::adjusted_threshold(&db, &alert.rule, today)?,
                reading: market.read(&alert.rule)?,
                reached_on: state.reached_on,
                unseen: state.unseen(),
                alert,
            })
        });
        statuses.collect()
    }

    /// Day to record with a price entered today: the one of the latest price, which the user goes by.
    /// A split since then that is not known yet adjusts both. It is today without such a price, or if
    /// a known split came since.
    pub fn threshold_day(&self, asset: AssetId, today: Date) -> Result<Date> {
        let db = self.connection.unchecked_transaction()?;
        Ok(Market::new(&db, today).price_day(asset)?.unwrap_or(today))
    }

    /// What an alert with this rule would look at now, to tell the user before it is recorded.
    pub fn read_alert(
        &self,
        rule: &AlertRule,
        today: Date,
    ) -> Result<std::result::Result<Reading, Unchecked>> {
        let db = self.connection.unchecked_transaction()?;
        require_asset(&db, rule)?;
        Market::new(&db, today).read(rule)
    }

    /// The user saw that an alert fired on this day. Nothing happens if it fired again since.
    pub fn dismiss_alert(&mut self, alert: AlertId, fired_on: Date) -> Result<()> {
        let sql = "UPDATE alert_state SET unseen = 0 WHERE alert_id = ?1 AND fired_on = ?2";
        self.connection
            .execute(sql, [alert.to_string(), fired_on.to_string()])?;
        Ok(())
    }

    /// Marks an asset as followed by the user, or not any more.
    pub fn watch_asset(&mut self, asset: AssetId, watched: bool) -> Result<()> {
        let id = asset.to_string();
        self.write(|db, now| {
            require_scope(db, Scope::Asset(asset))?;
            if watched == is_watched(db, &id)? {
                return Ok(());
            }
            if watched {
                return upsert(db, &Watched(asset), now);
            }
            tombstone::<Watched>(db, "asset_id = ?2", &[now, &id])?;
            Ok(())
        })
    }

    /// Assets the user follows.
    pub fn watched_assets(&self) -> Result<Vec<AssetId>> {
        let watched: Vec<Watched> = select(&self.connection, "TRUE ORDER BY asset_id", &[])?;
        Ok(watched.into_iter().map(|watched| watched.0).collect())
    }
}

/// See [`Store::check_alerts`]. `db` is in a transaction.
pub(crate) fn check(db: &Connection, today: Date) -> Result<Vec<FiredAlert>> {
    db.execute(
        "DELETE FROM alert_state
         WHERE alert_id IN (SELECT id FROM alert WHERE deleted_at IS NOT NULL)",
        [],
    )?;
    let mut market = Market::new(db, today);
    let mut fired = Vec::new();
    for alert in read_alerts(db)? {
        let before = read_state(db, alert.id)?;
        let mut state = State::of(before.as_ref(), &alert);
        if !alert.paused
            && let Ok(reading) = market.read(&alert.rule)?
            && let Some(told) = state.follow(&alert.rule, &reading, today)
        {
            fired.push(FiredAlert { alert, fired: told });
        }
        if before.as_ref() != Some(&state) {
            write_state(db, &state)?;
        }
    }
    Ok(fired)
}

fn is_watched(db: &Connection, asset: &str) -> Result<bool> {
    Ok(!select::<Watched>(db, "asset_id = ?1", &[asset])?.is_empty())
}

pub(crate) fn read_alerts(db: &Connection) -> Result<Vec<Alert>> {
    select(db, "TRUE ORDER BY updated_at, id", &[])
}

fn require_asset(db: &Connection, rule: &AlertRule) -> Result<()> {
    match rule.asset() {
        Some(asset) => require_scope(db, Scope::Asset(asset)),
        None => Ok(()),
    }
}

/// Keeps the price and the day that were entered if the new price is only what splits made of it.
/// Otherwise, a later correction of the note would lose the exact price, or count a split twice.
fn keep_threshold(db: &Connection, old: &AlertRule, new: &mut AlertRule) -> Result<()> {
    let entered = *old;
    if let (
        AlertRule::Price {
            asset: old_asset,
            threshold: old_threshold,
            ..
        },
        AlertRule::Price {
            asset, threshold, ..
        },
    ) = (entered, new)
        && old_asset == *asset
        && old_threshold.currency == threshold.currency
    {
        let adjusted = check::adjusted_threshold(db, old, threshold.entered_on)?;
        let shown = adjusted.map_or(Some(old_threshold.price), |price| Sum::new(price).ok());
        if shown == Some(threshold.price) {
            *threshold = old_threshold;
        }
    }
    Ok(())
}

/// The text of a rule, to notice that it changed.
fn text_of(alert: &Alert) -> String {
    let rule = &alert.rule;
    let asset = rule.asset().map(|asset| asset.to_string());
    let mut parts = vec![rule.code().to_owned(), rule.side().code().to_owned()];
    parts.extend(asset);
    parts.push(rule.threshold().normalize().to_string());
    parts.extend(rule.currency().map(|currency| currency.code().to_owned()));
    if let AlertRule::Price { threshold, .. } = rule {
        parts.push(threshold.entered_on.to_string());
    }
    parts.join(" ")
}
