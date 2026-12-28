//! Finds the rows that would sell more units than held, or cannot follow for another reason.

use std::collections::BTreeMap;

use rust_decimal::Decimal;

use super::{
    event::{Cause, Event, Refusal},
    known::Known,
    plan::{Row, Status},
};
use crate::{
    Error,
    domain::{AccountId, AssetId, Split, Transaction, TransactionId},
    position::{self, Position, timeline},
};

/// Rows refused one by one to save a sale of the portfolio. Beyond, all those that can be at fault
/// are refused at once: each one needs a new calculation.
const MAX_ATTEMPTS: usize = 100;

/// What a file adds to one asset, by row.
#[derive(Default)]
struct Added {
    trades: Vec<(usize, Transaction)>,
    splits: Vec<(usize, Split)>,
}

/// Refuses the sales that are not covered, and what would leave one of the portfolio uncovered.
pub(super) fn refuse_uncovered(rows: &mut [Row], known: &Known) {
    let mut assets = BTreeMap::<AssetId, Added>::new();
    for (index, row) in rows.iter().enumerate() {
        match &row.event {
            Some(Event::Trade(trade)) if row.status == Status::Add => {
                let added = assets.entry(trade.asset).or_default();
                added.trades.push((index, trade.clone()));
            }
            Some(Event::Split(split)) if row.status == Status::Add => {
                assets
                    .entry(split.asset)
                    .or_default()
                    .splits
                    .push((index, *split));
            }
            _ => {}
        }
    }
    let mut trades = BTreeMap::<AssetId, Vec<&Transaction>>::new();
    for trade in &known.transactions {
        trades.entry(trade.asset).or_default().push(trade);
    }
    for (asset, added) in assets {
        let trades = trades.remove(&asset).unwrap_or_default();
        let splits = known.splits.get(&asset).map_or(&[][..], Vec::as_slice);
        for (index, cause) in added.uncovered(&trades, splits) {
            if let Some(row) = rows.get_mut(index) {
                row.status = Status::Refused(Refusal::new(cause));
            }
        }
    }
}

impl Added {
    /// The rows to refuse, with the reason.
    fn uncovered(&self, trades: &[&Transaction], splits: &[Split]) -> BTreeMap<usize, Cause> {
        let mut refused = BTreeMap::new();
        for attempt in 0.. {
            let kept: Vec<_> = self
                .splits
                .iter()
                .filter(|(row, _)| !refused.contains_key(row))
                .collect();
            let mut all_splits = splits.to_vec();
            all_splits.extend(kept.iter().map(|(_, split)| *split));
            all_splits.sort_by_key(|split| split.date);
            let Some((at_fault, cause)) = self.fault(trades, &all_splits, &mut refused) else {
                break;
            };
            match at_fault.last() {
                Some(row) if attempt < MAX_ATTEMPTS => {
                    refused.insert(*row, cause);
                }
                None => break,
                Some(_) => refused.extend(at_fault.into_iter().map(|row| (row, cause))),
            }
        }
        refused
    }

    /// Goes through each account and refuses the rows that cannot follow those before. If a trade
    /// of the portfolio cannot, returns the rows that can be at fault, from the least likely, and why.
    fn fault(
        &self,
        trades: &[&Transaction],
        splits: &[Split],
        refused: &mut BTreeMap<usize, Cause>,
    ) -> Option<(Vec<usize>, Cause)> {
        let rows: BTreeMap<TransactionId, usize> = self
            .trades
            .iter()
            .map(|(row, trade)| (trade.id, *row))
            .collect();
        let mut accounts = BTreeMap::<AccountId, Vec<&Transaction>>::new();
        let kept = self
            .trades
            .iter()
            .filter(|(row, _)| !refused.contains_key(row));
        for trade in trades.iter().copied().chain(kept.map(|(_, trade)| trade)) {
            accounts.entry(trade.account).or_default().push(trade);
        }
        for mut trades in accounts.into_values() {
            // As the storage gives them.
            trades.sort_by_key(|trade| (trade.date, trade.id));
            let mut position = Position::EMPTY;
            let (mut sales, mut openings) = (Vec::new(), Vec::new());
            for event in timeline(trades, splits) {
                let trade = match event {
                    position::Event::Split(_) => None,
                    position::Event::Trade(trade) => Some(trade),
                };
                let row = trade.and_then(|trade| rows.get(&trade.id).copied());
                let before = position;
                let Err(error) = position.apply(event, Decimal::ZERO) else {
                    if let (Some(trade), Some(row)) = (trade, row) {
                        let rows = if trade.kind.opens() {
                            &mut openings
                        } else {
                            &mut sales
                        };
                        rows.push(row);
                    }
                    continue;
                };
                let cause = cause_of(&error);
                match row {
                    Some(row) => {
                        refused.insert(row, cause);
                    }
                    // Only units the file adds can be on the other side than those of the trade.
                    None if cause == Cause::HeldAndShort && !openings.is_empty() => {
                        return Some((openings, cause));
                    }
                    None => {
                        let date = event.date();
                        let splits = self.splits.iter().filter(|(row, split)| {
                            split.date <= date && !refused.contains_key(row)
                        });
                        let mut at_fault: Vec<_> = splits.map(|(row, _)| *row).collect();
                        at_fault.extend(&sales);
                        if !at_fault.is_empty() {
                            // The sale that lacks units is not in the file.
                            let cause = match cause {
                                Cause::OverBuyBack => cause,
                                _ => Cause::Oversell,
                            };
                            return Some((at_fault, cause));
                        }
                        // A merge can leave a sale that is not covered, which is not the fault of
                        // the file. What the file sells after it still needs units.
                        position = before.after(event).unwrap_or(Position::EMPTY);
                    }
                }
            }
        }
        None
    }
}

const fn cause_of(error: &Error) -> Cause {
    match error {
        Error::Oversell { .. } => Cause::Oversell,
        Error::OverBuyBack { .. } => Cause::OverBuyBack,
        Error::BuyWhileShort { .. } | Error::ShortWhileHeld { .. } => Cause::HeldAndShort,
        _ => Cause::TooLarge,
    }
}
