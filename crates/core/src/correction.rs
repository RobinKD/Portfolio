//! A change together with the sales that block it: a purchase of 200 units that becomes one of 20
//! needs the later sale of 200 units to become one of 20 too. It is the same for a short sale and the
//! purchases that buy its units back: all that is said here of sales holds for them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, Transaction as DbTransaction, TransactionBehavior};
use rust_decimal::Decimal;

use crate::{
    Error, Result, Scope, Store,
    domain::{AccountId, AssetId, Quantity, Split, Transaction, TransactionId},
    position::{Event, Position, timeline},
    record::{insert, require_change, select_id, stamp, tombstone, update, upsert},
    store::{holding_errors, read_dated, read_transactions, require_scope},
    tag::delete_links,
};

/// A change of the units held.
#[derive(Debug, Clone, Copy)]
pub enum Edit<'a> {
    Add(&'a Transaction),
    /// Replaces the transaction with the same id.
    Update(&'a Transaction),
    Delete(TransactionId),
    /// Replaces the split of the same asset and date, if there is one.
    SetSplit(&'a Split),
    /// Replaces the split of the same asset on this date.
    UpdateSplit(Date, &'a Split),
    DeleteSplit(AssetId, Date),
    /// Changes nothing but the sales of this holding, to correct what a [merge](Store::merge) left.
    Correct(AccountId, AssetId),
}

/// What keeps an [`Edit`] from being made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blockers {
    /// The edited transaction is itself a sale of more than this, which is held at that moment. The
    /// other sales are then left out: they depend on its quantity.
    pub own: Option<Decimal>,
    /// The other sales, by date.
    pub sales: Vec<BlockedSale>,
}

/// A sale of more than what is held at that moment, or a purchase that buys back more than what is
/// owed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedSale {
    pub sale: Transaction,
    /// The most it can sell, in units of its day, once the blocked sales before it sell no more than
    /// they can. Zero if nothing is left for it.
    pub held: Decimal,
}

/// A new quantity for a sale; `None` deletes it.
pub type NewQuantity = (TransactionId, Option<Quantity>);

impl Store {
    /// The sales that block the change once others have these new quantities. Changes nothing. If
    /// something else than a quantity makes the change impossible, that is the error.
    pub fn blockers(&self, edit: Edit<'_>, quantities: &[NewQuantity]) -> Result<Blockers> {
        // Made and never committed: exactly what the change would do, in one place.
        let db = DbTransaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        let now = stamp(self.now());
        let coverage = edit.coverage(&db)?;
        edit.write(&db, &now)?;
        write_quantities(&db, quantities, &now)?;
        coverage.blockers(&db, edit.own())
    }

    /// Makes a change and gives new quantities to the sales that blocked it, all of it or nothing.
    ///
    /// `shown` is what the user saw of [`blockers`](Self::blockers) without new quantities. Refused
    /// with [`Error::Outdated`] if other sales block the change by now, or the same ones differ, and
    /// with [`Error::Oversell`] if one still sells more than what is held.
    pub fn edit_with_sales(
        &mut self,
        edit: Edit<'_>,
        shown: &[BlockedSale],
        quantities: &[NewQuantity],
    ) -> Result<()> {
        self.write(|db, now| {
            let coverage = edit.coverage(db)?;
            edit.write(db, now)?;
            let is_shown =
                |(id, _): &NewQuantity| shown.iter().any(|blocked| blocked.sale.id == *id);
            if coverage.blockers(db, edit.own())?.sales != shown || !quantities.iter().all(is_shown)
            {
                return Err(Error::Outdated);
            }
            write_quantities(db, quantities, now)?;
            coverage.require(db)
        })
    }

    /// Makes a change, unless a sale blocks it.
    pub(crate) fn edit(&mut self, edit: Edit<'_>) -> Result<()> {
        self.write(|db, now| {
            let coverage = edit.coverage(db)?;
            edit.write(db, now)?;
            coverage.require(db)
        })
    }
}

impl Edit<'_> {
    /// To call before the change.
    fn coverage(self, db: &Connection) -> Result<Coverage> {
        let of = |transaction: &Transaction| {
            let holding = Scope::Holding(transaction.account, transaction.asset);
            require_scope(db, holding).map(|()| holding)
        };
        let saved = |id: TransactionId| -> Result<Scope> {
            let old: Transaction = select_id(db, &id.to_string())?;
            Ok(Scope::Holding(old.account, old.asset))
        };
        let scopes = match self {
            Self::Add(transaction) => vec![of(transaction)?],
            // It can move to another account or asset.
            Self::Update(transaction) => vec![saved(transaction.id)?, of(transaction)?],
            Self::Delete(id) => vec![saved(id)?],
            Self::SetSplit(split) => {
                let asset = Scope::Asset(split.asset);
                require_scope(db, asset)?;
                vec![asset]
            }
            Self::UpdateSplit(_, split) => vec![Scope::Asset(split.asset)],
            Self::DeleteSplit(asset, _) => vec![Scope::Asset(asset)],
            Self::Correct(account, asset) => {
                let scopes = vec![Scope::Holding(account, asset)];
                // What is wrong already is what this corrects.
                return Ok(Coverage {
                    scopes,
                    before: BTreeMap::new(),
                });
            }
        };
        Coverage::before(db, scopes)
    }

    fn write(self, db: &Connection, now: &str) -> Result<()> {
        match self {
            Self::Add(transaction) => insert(db, transaction, now),
            Self::Update(transaction) => update(db, transaction, now),
            Self::Delete(id) => delete_transaction(db, id, now),
            Self::SetSplit(split) => upsert(db, split, now),
            Self::UpdateSplit(old_date, split) => {
                delete_split(db, split.asset, old_date, now)?;
                let others: Vec<Split> = read_dated(db, split.asset)?;
                if others.iter().any(|other| other.date == split.date) {
                    return Err(Error::DateTaken(split.date));
                }
                upsert(db, split, now)
            }
            Self::DeleteSplit(asset, date) => delete_split(db, asset, date, now),
            Self::Correct(..) => Ok(()),
        }
    }

    /// The transaction the user is entering.
    fn own(self) -> Option<TransactionId> {
        match self {
            Self::Add(transaction) | Self::Update(transaction) => Some(transaction.id),
            _ => None,
        }
    }
}

fn delete_transaction(db: &Connection, id: TransactionId, now: &str) -> Result<()> {
    let deleted = tombstone::<Transaction>(db, "id = ?2", &[now, &id.to_string()])?;
    require_change::<Transaction>(deleted)?;
    delete_links(db, id)
}

fn delete_split(db: &Connection, asset: AssetId, date: Date, now: &str) -> Result<()> {
    let values = [now, &asset.to_string(), &date.to_string()];
    let deleted = tombstone::<Split>(db, "asset_id = ?2 AND date = ?3", &values)?;
    require_change::<Split>(deleted)
}

fn write_quantities(db: &Connection, quantities: &[NewQuantity], now: &str) -> Result<()> {
    for &(id, quantity) in quantities {
        let sale = match select_id::<Transaction>(db, &id.to_string()) {
            Ok(sale) if !sale.kind.opens() => sale,
            Ok(_) | Err(Error::NotFound(_)) => return Err(Error::Outdated),
            Err(error) => return Err(error),
        };
        match quantity {
            None => delete_transaction(db, id, now)?,
            Some(quantity) if quantity == sale.quantity => {}
            Some(quantity) => update(db, &Transaction { quantity, ..sale }, now)?,
        }
    }
    Ok(())
}

/// Makes a change, and refuses it if a holding of the scopes then sells more than it has.
pub(crate) fn keep_covered(
    db: &Connection,
    scopes: Vec<Scope>,
    change: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let coverage = Coverage::before(db, scopes)?;
    change()?;
    coverage.require(db)
}

/// Tells whether a change makes a holding sell more than it has. Only a [merge](Store::merge) leaves
/// such a holding: every change of it is accepted, because correcting it can take several.
struct Coverage {
    scopes: Vec<Scope>,
    /// Holdings that were wrong before.
    before: BTreeMap<(AssetId, AccountId), Error>,
}

impl Coverage {
    fn before(db: &Connection, scopes: Vec<Scope>) -> Result<Self> {
        let before = errors_of(db, &scopes)?;
        Ok(Self { scopes, before })
    }

    /// Refuses what was changed since if a holding then sells more than it has.
    fn require(&self, db: &Connection) -> Result<()> {
        match self.broken(db)?.into_values().next() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn broken(&self, db: &Connection) -> Result<BTreeMap<(AssetId, AccountId), Error>> {
        let mut errors = errors_of(db, &self.scopes)?;
        errors.retain(|holding, _| !self.before.contains_key(holding));
        Ok(errors)
    }

    fn blockers(&self, db: &Connection, own: Option<TransactionId>) -> Result<Blockers> {
        let mut blockers = Blockers::default();
        for ((asset, account), error) in self.broken(db)? {
            if !error.exceeds_units() {
                return Err(error);
            }
            let transactions = read_transactions(db, Scope::Holding(account, asset))?;
            let held = most_to_sell(&transactions, &read_dated(db, asset)?, own)?;
            for sale in transactions {
                match held.get(&sale.id) {
                    Some(&held) if own == Some(sale.id) => blockers.own = Some(held),
                    Some(&held) => blockers.sales.push(BlockedSale { sale, held }),
                    None => {}
                }
            }
        }
        if blockers.own.is_some() {
            blockers.sales.clear();
        }
        blockers.sales.sort_by_key(|blocked| blocked.sale.date);
        Ok(blockers)
    }
}

fn errors_of(db: &Connection, scopes: &[Scope]) -> Result<BTreeMap<(AssetId, AccountId), Error>> {
    let mut errors = BTreeMap::new();
    for &scope in scopes {
        errors.append(&mut holding_errors(db, scope)?);
    }
    Ok(errors)
}

/// Goes through the transactions of a holding, and gives what is held at each sale of more than
/// that. Each is then counted as a sale of what is held, so that the others stay as they are for as
/// long as possible.
fn most_to_sell(
    transactions: &[Transaction],
    splits: &[Split],
    own: Option<TransactionId>,
) -> Result<BTreeMap<TransactionId, Decimal>> {
    let mut transactions = transactions.to_vec();
    let mut all_held = BTreeMap::new();
    // On one day, the sales of the user come first, then the one being entered.
    transactions.sort_by_key(|sale| (own == Some(sale.id), sale.time, sale.id));
    reduce_sales(&mut transactions, splits, &mut all_held)?;
    // The check has its own order. After a split that leaves an endless fraction, such as 10/3, the
    // last decimal depends on it.
    transactions.sort_by_key(|sale| sale.id);
    reduce_sales(&mut transactions, splits, &mut all_held)?;
    Ok(all_held)
}

fn reduce_sales(
    transactions: &mut Vec<Transaction>,
    splits: &[Split],
    all_held: &mut BTreeMap<TransactionId, Decimal>,
) -> Result<()> {
    let mut position = Position::EMPTY;
    let mut reduced = BTreeMap::new();
    for event in timeline(transactions.iter(), splits) {
        match (event, position.apply(event, Decimal::ZERO)) {
            (Event::Trade(sale), Err(error)) if error.exceeds_units() => {
                let held = position.closable(sale)?;
                // Selling the number it reports sells everything.
                if !held.is_zero() {
                    position = Position::EMPTY;
                }
                reduced.insert(sale.id, held);
            }
            (_, applied) => {
                applied?;
            }
        }
    }
    transactions.retain_mut(|sale| match reduced.get(&sale.id) {
        None => true,
        Some(&held) => match Quantity::new(held) {
            Ok(quantity) => {
                sale.quantity = quantity;
                true
            }
            Err(_) => false,
        },
    });
    all_held.append(&mut reduced);
    Ok(())
}
