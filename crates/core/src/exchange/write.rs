//! Prepares an import, then records exactly what was shown to the user.

use jiff::{ToSpan, tz::TimeZone};
use rusqlite::{Connection, TransactionBehavior};

use super::{
    choices::Choices,
    entry::Field,
    event::Event,
    known::Known,
    plan::{Plan, Status},
    source::ImportFile,
    tags::TagImporter,
};
use crate::{
    AutomaticBackups, Error, Reason, Result, Scope, Store,
    correction::keep_covered,
    fault::checkpoint,
    record::{Upsert, stamp, upsert},
    tag::bring_back_note,
};

impl Store {
    /// What importing the file with these choices would do. Changes nothing.
    pub fn plan_import(&self, file: &ImportFile, choices: &Choices) -> Result<Plan> {
        // Tomorrow: the day has already changed somewhere east of here.
        let last_day = self.now().to_zoned_datetime(TimeZone::UTC).date();
        let last_day = last_day.saturating_add(1.day());
        let db = self.connection.unchecked_transaction()?;
        Plan::of(file, choices, &db, last_day)
    }

    /// Records what the plan adds, all of it or nothing. Refused with [`Error::Outdated`] if the
    /// portfolio is not the one the plan was made for any more.
    ///
    /// For a portfolio in a file, it first makes an [automatic backup](AutomaticBackups), and does
    /// nothing without.
    pub fn import(&mut self, plan: &Plan) -> Result<()> {
        let now = self.now();
        let path = self.path.clone();
        // Immediate: the backup must be of the state that changes.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if Known::read(&transaction)? != plan.known {
            return Err(Error::Outdated);
        }
        let backups = path.as_deref().map(AutomaticBackups::of);
        let made = match path.as_deref().zip(backups.as_ref()) {
            Some((path, backups)) => Some((backups, backups.make(path, Reason::Import, now)?)),
            None => None,
        };
        checkpoint("import backed up")
            .and_then(|()| {
                keep_covered(&transaction, vec![Scope::Portfolio], || {
                    plan.write(&transaction, &stamp(now))
                })
            })
            .and_then(|()| checkpoint("import written"))
            .inspect_err(|_| {
                if let Some((backups, backup)) = made {
                    backups.discard(backup);
                }
            })?;
        transaction.commit()?;
        if let Some((backups, backup)) = made {
            backups.prune(backup);
        }
        Ok(())
    }
}

impl Plan {
    /// What was deleted in the portfolio and is in the file comes back.
    fn write(&self, db: &Connection, now: &str) -> Result<()> {
        let mut tags = TagImporter::new(db, now)?;
        for account in &self.new_accounts {
            upsert(db, account, now)?;
            bring_back_note(db, account.id)?;
        }
        for asset in &self.new_assets {
            upsert(db, asset, now)?;
            bring_back_note(db, asset.id)?;
            tags.add(asset.id, self.asset_tags.get(&asset.id).map(String::as_str))?;
        }
        for item in &self.new_items {
            upsert(db, item, now)?;
        }
        let (mut trades, mut incomes) = (Upsert::new(db)?, Upsert::new(db)?);
        for row in self.rows.iter().filter(|row| row.status == Status::Add) {
            match &row.event {
                Some(Event::Trade(trade)) => {
                    trades.run(trade, now)?;
                    tags.add(trade.id, row.entry.get(Field::Tags))?;
                }
                Some(Event::Income(income)) => {
                    incomes.run(income, now)?;
                    tags.add(income.id, row.entry.get(Field::Tags))?;
                }
                Some(Event::Cash(entry)) => upsert(db, entry, now)?,
                Some(Event::Value(value)) => upsert(db, value, now)?,
                Some(Event::Split(split)) => upsert(db, split, now)?,
                None => {}
            }
        }
        Ok(())
    }
}
