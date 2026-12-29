//! Dividends that a source reports, and what the user decided about them. They only count once the
//! user has confirmed them, which records an income like one they enter.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::{Decimal, RoundingStrategy::MidpointAwayFromZero};

use crate::{
    Error, Result, Scope, Store,
    domain::{
        AccountId, Amount, Asset, AssetId, Currency, Income, IncomeId, IncomeKind, Payment, Split,
        Transaction,
    },
    market::{ReportedSplit, is_same, pending_splits},
    math::{div, mul},
    position::{Position, check, timeline},
    record::{Record, select, select_id, tombstone, upsert},
    store::{read_dated, read_incomes, read_transactions},
    tag::bring_back_links,
};

/// Brokers pay whole cents.
const CENTS: u32 = 2;
/// Two listings of an asset, or a source that corrects itself, may date a dividend a few days
/// apart. Those of a fund that pays every week are further apart.
const SAME_DIVIDEND: i32 = 3;
/// Most dividends are paid within this number of days.
pub(crate) const PAID_WITHIN: i32 = 60;

/// A dividend the source reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReportedDividend {
    pub(crate) asset: AssetId,
    pub(crate) ex_date: Date,
    /// For one unit of today, in the currency of the asset.
    pub(crate) amount: Amount,
}

/// What the user decided about a reported dividend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DividendAnswer {
    pub(crate) dividend: DividendKey,
    /// `None` if they ignored it.
    pub(crate) income: Option<IncomeId>,
}

/// Names a reported dividend of one account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DividendKey {
    pub account: AccountId,
    pub asset: AssetId,
    /// First day on which a buyer no longer gets it.
    pub ex_date: Date,
}

/// A reported dividend that waits for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProposedDividend {
    pub key: DividendKey,
    /// Units held at the close before the ex-dividend date, or sold short and still owed then,
    /// counted in the units of today.
    pub quantity: Decimal,
    /// Whether the user owes it to the lender of these units, instead of receiving it.
    pub owed: bool,
    /// Whether a later split changed this number.
    pub adjusted: bool,
    /// For one of these units.
    pub amount: Amount,
    /// Before tax, rounded to cents.
    pub gross: Decimal,
    pub currency: Currency,
    /// At the rate of the last dividend recorded for this holding, if it had any tax.
    pub usual_tax: Option<Decimal>,
    /// Date of a dividend entered by hand for this holding that may be the same.
    pub entered: Option<Date>,
}

/// A reported dividend as it was received, or paid to the lender of units sold short, checked or
/// corrected by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedDividend {
    pub key: DividendKey,
    /// As it was [proposed](ProposedDividend::owed).
    pub owed: bool,
    pub date: Date,
    pub payment: Payment,
    pub currency: Currency,
    pub note: Option<String>,
}

impl DividendKey {
    /// The income it becomes once confirmed.
    #[must_use]
    pub fn income(&self) -> IncomeId {
        IncomeId::of_dividend(self.account, self.asset, self.ex_date)
    }
}

impl ReceivedDividend {
    fn income(&self) -> Income {
        let DividendKey { account, asset, .. } = self.key;
        Income {
            id: self.key.income(),
            account,
            kind: if self.owed {
                IncomeKind::OwedDividend(asset)
            } else {
                IncomeKind::Dividend(asset)
            },
            date: self.date,
            payment: self.payment,
            currency: self.currency,
            note: self.note.clone(),
        }
    }
}

impl Store {
    /// Reported dividends of what was held or sold short, by date, which the user has neither confirmed nor
    /// ignored. They follow every change of the transactions, of the splits and of what the source
    /// reports.
    ///
    /// None is proposed for an asset with a [pending split](Self::pending_splits): the number of
    /// units is uncertain until the user has decided about it. It is the same for a holding whose
    /// transactions [cannot have happened](Error::is_impossible_holding).
    pub fn proposed_dividends(&self) -> Result<Vec<ProposedDividend>> {
        // One read transaction, so that all queries see the same state.
        let db = self.connection.unchecked_transaction()?;
        proposed_dividends(&db)
    }

    /// Records proposed dividends as income, all of them or none. They can be edited and deleted
    /// like any other, and nothing the source reports later changes them. The same dividend is not
    /// proposed again, even once its income is deleted.
    ///
    /// Refused with [`Error::NotFound`] if one is not proposed any more, unless it was already
    /// confirmed exactly like this.
    pub fn confirm_dividends(&mut self, dividends: &[ReceivedDividend]) -> Result<()> {
        self.write(|db, now| {
            let proposed = proposed_dividends(db)?;
            for dividend in dividends {
                let income = dividend.income();
                let is_proposed = |proposed: &ProposedDividend| {
                    (proposed.key, proposed.owed) == (dividend.key, dividend.owed)
                };
                if proposed.iter().any(is_proposed) {
                    // It can be there as deleted, if it was imported.
                    upsert(db, &income, now)?;
                    bring_back_links(db, income.id)?;
                    let answer = DividendAnswer {
                        dividend: dividend.key,
                        income: Some(income.id),
                    };
                    upsert(db, &answer, now)?;
                } else if select_id::<Income>(db, &income.id.to_string()).ok() != Some(income) {
                    return Err(Error::NotFound(ReportedDividend::TABLE));
                }
            }
            Ok(())
        })
    }

    /// Remembers that these proposed dividends are not wanted, all of them or none. Refused with
    /// [`Error::NotFound`] if one is not proposed any more, unless it was already ignored.
    pub fn ignore_dividends(&mut self, dividends: &[DividendKey]) -> Result<()> {
        self.write(|db, now| {
            let proposed = proposed_dividends(db)?;
            for &dividend in dividends {
                let answer = DividendAnswer {
                    dividend,
                    income: None,
                };
                if proposed.iter().any(|proposed| proposed.key == dividend) {
                    upsert(db, &answer, now)?;
                } else if !read_dated(db, dividend.asset)?.contains(&answer) {
                    return Err(Error::NotFound(ReportedDividend::TABLE));
                }
            }
            Ok(())
        })
    }
}

/// Records what the source reports. The answer is complete between both days, so what is missing
/// there is not reported any more; `whole` answers also leave nothing from before.
pub(crate) fn record_dividends(
    db: &Connection,
    asset: AssetId,
    (from, today): (Date, Date),
    whole: bool,
    dividends: &BTreeMap<Date, Amount>,
    now: &str,
) -> Result<()> {
    let known: Vec<ReportedDividend> = read_dated(db, asset)?;
    let known: BTreeMap<_, _> = known.iter().map(|d| (d.ex_date, d.amount)).collect();
    for date in known.keys().filter(|&&date| whole || date >= from) {
        if !dividends.contains_key(date) {
            let values = [now, &asset.to_string(), &date.to_string()];
            tombstone::<ReportedDividend>(db, "asset_id = ?2 AND date = ?3", &values)?;
        }
    }
    // The units held before a day still to come can change.
    for (&ex_date, &amount) in dividends.range(..=today) {
        if known.get(&ex_date) != Some(&amount) {
            let dividend = ReportedDividend {
                asset,
                ex_date,
                amount,
            };
            upsert(db, &dividend, now)?;
        }
    }
    Ok(())
}

fn proposed_dividends(db: &Connection) -> Result<Vec<ProposedDividend>> {
    let reported: Vec<ReportedDividend> = select(db, "TRUE ORDER BY asset_id, date", &[])?;
    if reported.is_empty() {
        return Ok(Vec::new());
    }
    let uncertain = pending_splits(db)?.into_iter();
    let uncertain: BTreeSet<_> = uncertain.map(|pending| pending.split.asset).collect();
    let mut proposed = Vec::new();
    for reported in reported.chunk_by(|a, b| a.asset == b.asset) {
        if let Some(first) = reported.first()
            && !uncertain.contains(&first.asset)
        {
            propose(db, first.asset, reported, &mut proposed)?;
        }
    }
    // Stable, so that those of one day keep their order.
    proposed.sort_by_key(|proposed| proposed.key.ex_date);
    Ok(proposed)
}

/// Adds what to propose for one asset, whose reported dividends are sorted.
fn propose(
    db: &Connection,
    asset: AssetId,
    reported: &[ReportedDividend],
    proposed: &mut Vec<ProposedDividend>,
) -> Result<()> {
    let currency = select_id::<Asset>(db, &asset.to_string())?.currency;
    let splits: Vec<Split> = read_dated(db, asset)?;
    // The source knows no other, so its amounts are not adjusted for them: one entered before the
    // source reports it must not multiply only the units.
    let known: Vec<ReportedSplit> = read_dated(db, asset)?;
    let is_reported = |split: &&Split| known.iter().any(|known| is_same(&known.split, split));
    let adjusting: Vec<_> = splits.iter().filter(is_reported).collect();
    let answers: Vec<DividendAnswer> = read_dated(db, asset)?;
    let incomes = read_incomes(db, Scope::Asset(asset))?;
    let mut holdings: BTreeMap<_, Vec<Transaction>> = BTreeMap::new();
    for transaction in read_transactions(db, Scope::Asset(asset))? {
        let holding = holdings.entry(transaction.account).or_default();
        holding.push(transaction);
    }
    for (account, transactions) in holdings {
        let answers = answers.iter().filter(|a| a.dividend.account == account);
        let answers: Vec<_> = answers.collect();
        let of_kind = |kind: IncomeKind| -> Vec<_> {
            let incomes = incomes.iter();
            let incomes = incomes.filter(|income| (income.account, income.kind) == (account, kind));
            incomes.collect()
        };
        let received = of_kind(IncomeKind::Dividend(asset));
        let paid_to_lender = of_kind(IncomeKind::OwedDividend(asset));
        let events = timeline(&transactions, &splits);
        // The units are uncertain until the user corrects what a merge left. This holding shows why.
        if check(&events).is_err() {
            continue;
        }
        let mut events = events.into_iter().peekable();
        let mut position = Position::EMPTY;
        for dividend in reported {
            let ex_date = dividend.ex_date;
            while let Some(event) = events.next_if(|event| event.date() < ex_date) {
                position.apply(event, Decimal::ZERO)?;
            }
            // A file can bring a confirmed dividend, but not the answer.
            let confirmed = IncomeId::of_dividend(account, asset, ex_date);
            let mut known = received.iter().chain(&paid_to_lender);
            let is_known = known.any(|income| income.id == confirmed);
            if position.is_empty() || is_known || is_answered(ex_date, &answers, reported) {
                continue;
            }
            let owed = position.is_short();
            let dividends = if owed { &paid_to_lender } else { &received };
            let paid = match paid(position, dividend, &adjusting, dividends) {
                // An absurd amount of the source must not hide all results.
                Err(Error::Overflow) => continue,
                paid => paid?,
            };
            // Less than half a cent is not paid.
            if paid.gross.is_zero() {
                continue;
            }
            proposed.push(ProposedDividend {
                key: DividendKey {
                    account,
                    asset,
                    ex_date,
                },
                quantity: paid.quantity,
                owed,
                adjusted: paid.adjusted,
                amount: dividend.amount,
                gross: paid.gross,
                currency,
                // Nothing is withheld from what the user pays.
                usual_tax: paid.usual_tax.filter(|_| !owed),
                entered: entered_by_hand(ex_date, dividends, &answers),
            });
        }
    }
    Ok(())
}

/// What a reported dividend gives.
struct Paid {
    quantity: Decimal,
    adjusted: bool,
    gross: Decimal,
    usual_tax: Option<Decimal>,
}

/// For the units held or owed before the ex-dividend date.
fn paid(
    mut units: Position,
    dividend: &ReportedDividend,
    splits: &[&Split],
    before: &[&Income],
) -> Result<Paid> {
    let mut adjusted = false;
    for split in splits.iter().filter(|split| split.date >= dividend.ex_date) {
        units.split(split)?;
        adjusted = true;
    }
    let gross = units.value(dividend.amount)?;
    let gross = gross.round_dp_with_strategy(CENTS, MidpointAwayFromZero);
    Ok(Paid {
        quantity: units.quantity()?,
        adjusted,
        gross,
        usual_tax: usual_tax(gross, before)?,
    })
}

/// Whether the user decided about this dividend, perhaps when it was reported a few days apart.
fn is_answered(ex_date: Date, answers: &[&DividendAnswer], reported: &[ReportedDividend]) -> bool {
    answers.iter().any(|answer| {
        let date = answer.dividend.ex_date;
        let is_close = days_after(date, -SAME_DIVIDEND) <= ex_date
            && ex_date <= days_after(date, SAME_DIVIDEND);
        // An answer about another dividend that is still reported is not about this one.
        date == ex_date || (is_close && !reported.iter().any(|other| other.ex_date == date))
    })
}

fn usual_tax(gross: Decimal, dividends: &[&Income]) -> Result<Option<Decimal>> {
    let Some(last) = dividends.last().map(|income| income.payment) else {
        return Ok(None);
    };
    let tax = div(mul(gross, last.tax().get())?, last.gross().get())?;
    let tax = tax.round_dp_with_strategy(CENTS, MidpointAwayFromZero);
    Ok((!tax.is_zero()).then_some(tax))
}

/// Date of the first dividend entered by hand that can be this one.
fn entered_by_hand(
    ex_date: Date,
    dividends: &[&Income],
    answers: &[&DividendAnswer],
) -> Option<Date> {
    let days = days_after(ex_date, -SAME_DIVIDEND)..=days_after(ex_date, PAID_WITHIN);
    let mut by_hand = dividends.iter().filter(|income| {
        let confirmed = answers.iter().any(|a| a.income == Some(income.id));
        !confirmed && days.contains(&income.date)
    });
    by_hand.next().map(|income| income.date)
}

fn days_after(date: Date, days: i32) -> Date {
    date.saturating_add(days.days())
}
