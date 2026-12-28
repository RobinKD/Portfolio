//! Alerts: what the user asked to be told, and the assets they follow.

use rusqlite::Connection;

use crate::{
    Result, Scope, Store,
    domain::{Alert, AlertId, AlertRule, AssetId},
    record::{insert, require_change, select, select_id, tombstone, update, upsert},
    store::require_scope,
};

/// Mark of an asset the user follows, held or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watched(pub(crate) AssetId);

impl Store {
    pub fn add_alert(&mut self, alert: &Alert) -> Result<()> {
        self.write(|db, now| {
            require_asset(db, &alert.rule)?;
            insert(db, alert, now)
        })
    }

    pub fn update_alert(&mut self, alert: &Alert) -> Result<()> {
        self.write(|db, now| {
            require_asset(db, &alert.rule)?;
            update(db, alert, now)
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

fn is_watched(db: &Connection, asset: &str) -> Result<bool> {
    Ok(!select::<Watched>(db, "asset_id = ?1", &[asset])?.is_empty())
}

fn read_alerts(db: &Connection) -> Result<Vec<Alert>> {
    select(db, "TRUE ORDER BY updated_at, id", &[])
}

fn require_asset(db: &Connection, rule: &AlertRule) -> Result<()> {
    match rule.asset() {
        Some(asset) => require_scope(db, Scope::Asset(asset)),
        None => Ok(()),
    }
}
