//! Merging another portfolio into this one: for each record, the latest change wins.
//!
//! [`State::merge`] is a function of the rows of both sides only. It gives the same rows in whatever
//! order, and however often, any number of portfolios are merged, so that devices that exchanged
//! everything hold the same. This needs three steps:
//!
//! 1. Undo what an earlier merge derived from other rows, which the [stamps](Stamp) tell.
//! 2. For each key, keep the row that comes last in one total order: those that
//!    [outrank](state::Mergeable::outranks) others, then the latest change. At the same time, a row
//!    deleted with what it belongs to wins, then a live one, and the content decides the rest, which
//!    no user sees.
//! 3. Derive again what depends on other rows: a deleted account, asset or item that something the
//!    user entered still needs comes back, with all that was deleted with it, and what belongs to
//!    one that stays deleted is hidden.
//!
//! | Table | What wins | Beyond the latest change |
//! |---|---|---|
//! | `account`, `asset`, `manual_item` | latest | Brought back while a live transaction, income, cash entry, split, manual price or value needs it |
//! | `transaction`, `income`, `cash_entry` | latest | A dividend confirmed on two devices has one identifier, so it is one income |
//! | `split`, `manual_value` | latest for the day | Go and come back with their asset or item, with the last value entered for the day |
//! | `price`, `exchange_rate` | what the user entered, deleted or gave back, then what was fetched | Whatever the times. A value given back lets the later fetched one win over what was entered before |
//! | `market_link` | latest listing, whenever its prices were fetched | `fetched_since` is empty, which asks for the whole history, if it is on one side, or if the sides have another listing or know other splits. Otherwise the later day: only what both have is complete. `with_dividends` needs both |
//! | `reported_split` | the one the user ignored, then the latest | An applied one is a `split` |
//! | `reported_dividend` | latest | |
//! | `dividend_answer` | latest | An ignored dividend that was confirmed elsewhere is not proposed, but its income stays |

mod changes;
mod state;
#[cfg(test)]
mod tests;

use std::path::Path;

use rusqlite::TransactionBehavior;

pub use changes::{Change, Effect, Entity, Kind, Lookalike, Merge, Problem};
use state::State;

use crate::{
    AutomaticBackups, Backup, Error, Reason, Result, Store, fault::checkpoint, record::parse_stamp,
};

impl Store {
    /// What [`merge`](Self::merge) would change now.
    pub fn preview_merge(&self, other: &Backup) -> Result<Merge> {
        let theirs = read_other(other)?;
        let db = self.connection.unchecked_transaction()?;
        let ours = State::read(&db)?;
        Ok(Merge::of(&ours, &theirs, &ours.merge(&theirs), self.now()))
    }

    /// Merges a backup into the portfolio, which is in the file at `path`: the latest change of each
    /// record wins, deletions included. Either everything is merged or nothing is, whenever it fails
    /// or stops, and merging the same again changes nothing.
    ///
    /// It first makes an [automatic backup](AutomaticBackups), and does nothing without. The result
    /// can break rules that hold for changes the user makes, see [`Problem`]: nothing is dropped,
    /// and the figures concerned give an error until the user corrects it.
    pub fn merge(&mut self, path: &Path, other: &Backup) -> Result<Merge> {
        // Before the lock, to keep it short.
        let theirs = read_other(other)?;
        let now = self.now();
        let backups = AutomaticBackups::of(path);
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let ours = State::read(&transaction)?;
        let merged = ours.merge(&theirs);
        let result = Merge::of(&ours, &theirs, &merged, now);
        if merged == ours {
            return Ok(result);
        }
        let made = backups.make(path, Reason::Merge, now)?;
        checkpoint("merge backed up")
            .and_then(|()| merged.write(&ours, &transaction))
            .and_then(|()| checkpoint("rows merged"))
            .inspect_err(|_| backups.discard(made))?;
        transaction.commit()?;
        backups.prune(made);
        checkpoint("merge committed")?;
        Ok(result)
    }
}

/// Refuses times no clock gives: SQLite could not count beyond them.
fn read_other(other: &Backup) -> Result<State> {
    let theirs = State::read(other.connection())?;
    let limit = parse_stamp("9000-01-01T00:00:00.000000Z");
    if theirs.newest() > limit {
        return Err(Error::Corrupt {
            table: "any",
            column: "updated_at",
        });
    }
    Ok(theirs)
}
