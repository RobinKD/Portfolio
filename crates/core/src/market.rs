//! Prices and exchange rates fetched from a market data service: what to ask for, and how to record
//! the answer without touching what the user entered.
//!
//! No request is made here. The portfolio can change between a request and its answer, so an answer
//! is recorded only if the same question would still be asked.

use std::{collections::BTreeMap, num::NonZeroU32};

use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use rust_decimal::Decimal;

use crate::{
    Error, Result, Scope, Store,
    alert::is_watched,
    cash::first_foreign_cash,
    correction::keep_covered,
    dividend::{ReportedDividend, record_dividends},
    domain::{
        Amount, Asset, AssetId, Currency, ExchangeRate, Listing, Origin, PricePoint, Rate, Source,
        Split,
    },
    manual::{first_foreign_value, read_manual},
    math::{add, div, mul},
    position::{Position, timeline},
    record::{
        Record, release, require_change, select, tombstone, tombstone_fetched, upsert,
        upsert_fetched,
    },
    report::is_old_price,
    stamp::later,
    store::{read_cash, read_dated, read_incomes, read_transactions, require_scope},
};

/// Days before the first transaction, so that there is a price even after several holidays.
const MARGIN: i32 = 10;
/// The last days are fetched again: the value of today changes until the close, and a source can
/// correct a recent one.
const OVERLAP: i32 = 7;
/// Two sources, or a source and the user, may date the same split a few days apart.
const SAME_SPLIT: i32 = 7;
/// Prices of an asset the user follows: enough for a chart, and all that `CoinGecko` gives.
const WATCHED_YEARS: i64 = 1;
/// No source has an EUR/USD rate from before this day.
const FIRST_RATE: Date = Date::constant(2003, 12, 1);

/// Where the prices of an asset come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) asset: AssetId,
    pub(crate) listing: Listing,
    /// The fetched prices are complete from this day on, as far as the source has them. It is no
    /// change of the user, so it leaves the time of the row alone: otherwise an automatic download
    /// would win over the listing they chose on another device.
    pub(crate) since: Option<Date>,
    /// So are the dividends. Until version 4 of the schema, they were not asked for.
    pub(crate) with_dividends: bool,
}

/// A split the source reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReportedSplit {
    pub(crate) split: Split,
    /// The user does not want it applied.
    pub(crate) ignored: bool,
}

/// A reported split that the portfolio does not have. Fetched prices are adjusted for it, so the
/// results of its asset are wrong unless the recorded quantities are adjusted too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingSplit {
    pub split: Split,
    /// Units held in all accounts just before the split.
    pub held_before: Decimal,
    /// What applying the split makes of them.
    pub held_after: Decimal,
    /// Units owed in all accounts just before the split, sold short.
    pub owed_before: Decimal,
    /// Units owed in all accounts once the split is recorded.
    pub owed_after: Decimal,
}

/// Prices of an asset to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceRequest {
    pub asset: AssetId,
    /// Currency the prices must have.
    pub currency: Currency,
    pub listing: Listing,
    pub today: Date,
    needed: Date,
    since: Option<Date>,
    latest: Option<Date>,
    whole: bool,
    /// Whether the portfolio is compared with this asset, which takes a longer history.
    is_index: bool,
}

impl PriceRequest {
    /// First day to fetch.
    #[must_use]
    pub fn from(&self) -> Date {
        match self.latest {
            Some(latest) if !self.whole => days_before(latest.min(self.today), OVERLAP),
            _ => self.needed,
        }
    }

    /// Whether the price of this day is all that can be new, because it was fetched before.
    #[must_use]
    pub fn needs_only(&self, day: Date) -> bool {
        !self.whole && self.latest == Some(day)
    }

    /// The same request for everything since the first day that is needed.
    #[must_use]
    pub fn whole(self) -> Self {
        Self {
            whole: true,
            ..self
        }
    }
}

/// Answer to a [`PriceRequest`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PriceHistory {
    /// Closing prices, adjusted for every split so far.
    pub closes: BTreeMap<Date, Amount>,
    pub splits: Vec<Split>,
    /// Dividends of one unit, adjusted like the prices, by ex-dividend date.
    pub dividends: BTreeMap<Date, Amount>,
    /// What the source calls the listing, if it only ever gives its current price.
    pub only_current: Option<String>,
}

/// The source of an asset knows no price around its first purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateHistory {
    /// Day of the first transaction.
    pub needed: Date,
    /// Day of the first price, from the source or from the user.
    pub first: Date,
}

/// What became of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Recorded {
    Saved,
    /// The portfolio changed since the request. Nothing was saved: ask again what to fetch.
    Outdated,
    /// The source adjusted its prices, for example for a new split, so the ones recorded before no
    /// longer match. Nothing was saved: fetch the [whole](PriceRequest::whole) history.
    WholeNeeded,
}

/// EUR/USD rates to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateRequest {
    pub from: Date,
    pub today: Date,
    /// Currency of the results.
    displayed: Currency,
    /// The asset the portfolio is compared with, if there is one.
    index: Option<AssetId>,
}

impl Store {
    /// Links an asset to the listing its prices come from. The caller has checked that the listing
    /// has the currency of the asset. Prices fetched and dividends reported for another listing are
    /// deleted; what the user entered or answered stays.
    pub fn link_asset(&mut self, asset: AssetId, listing: &Listing) -> Result<()> {
        self.write(|db, now| {
            require_scope(db, Scope::Asset(asset))?;
            let id = asset.to_string();
            let same = "SELECT count(*) FROM market_link
                        WHERE asset_id = ?1 AND source = ?2 AND symbol = ?3";
            let values = [&id, listing.source.code(), listing.symbol.as_str()];
            if db.query_row(same, values, |row| row.get::<_, i64>(0))? == 1 {
                let stamp = later("?1", "updated_at");
                let revive = format!(
                    "UPDATE market_link SET deleted_at = NULL, updated_at = {stamp}
                     WHERE asset_id = ?2 AND deleted_at IS NOT NULL"
                );
                db.execute(&revive, [now, &id])?;
                return Ok(());
            }
            let values = [now, &id];
            tombstone_fetched::<PricePoint>(db, "asset_id = ?2", &values)?;
            tombstone::<ReportedSplit>(db, "asset_id = ?2 AND ignored = 0", &values)?;
            tombstone::<ReportedDividend>(db, "asset_id = ?2", &values)?;
            let link = Link {
                asset,
                listing: listing.clone(),
                since: None,
                with_dividends: false,
            };
            upsert(db, &link, now)
        })
    }

    /// Stops fetching the prices of an asset. Those already fetched stay.
    pub fn unlink_asset(&mut self, asset: AssetId) -> Result<()> {
        self.write(|db, now| {
            tombstone::<Link>(db, "asset_id = ?2", &[now, &asset.to_string()])?;
            Ok(())
        })
    }

    /// Gives up the price the user entered on a day, or the deletion of the one of that day: the
    /// next update brings back the one of the source, if it has one. Until then the day has no price
    /// of its own. Refused with [`Error::NotFound`] if the asset is not linked, because nothing
    /// would come back, or if nothing was done by hand on that day.
    ///
    /// The whole history is fetched again: an update usually only asks for the last days. The link
    /// remembers it, so that it also happens after a failure or a restart.
    pub fn restore_fetched_price(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| {
            let (id, date) = (asset.to_string(), date.to_string());
            release::<PricePoint>(db, "asset_id = ?2 AND date = ?3", &[now, &id, &date])?;
            let incomplete = "UPDATE market_link SET fetched_since = NULL
                              WHERE asset_id = ?1 AND deleted_at IS NULL";
            require_change::<Link>(db.execute(incomplete, [&id])?)
        })
    }

    /// Listing of each linked asset.
    pub fn links(&self) -> Result<BTreeMap<AssetId, Listing>> {
        let links: Vec<Link> = select(&self.connection, "TRUE", &[])?;
        let links = links.into_iter().map(|link| (link.asset, link.listing));
        Ok(links.collect())
    }

    /// Whether the first price of a linked asset comes too late for its first transaction, although
    /// everything the source has was fetched.
    pub fn late_history(&self, asset: AssetId) -> Result<Option<LateHistory>> {
        let db = self.connection.unchecked_transaction()?;
        let links: Vec<Link> = select(&db, "asset_id = ?1", &[&asset.to_string()])?;
        let transactions = read_transactions(&db, Scope::Asset(asset))?;
        let (Some(since), Some(transaction)) = (
            links.first().and_then(|link| link.since),
            transactions.first(),
        ) else {
            return Ok(None);
        };
        let first = "asset_id = ?1 ORDER BY date LIMIT 1";
        let first: Vec<PricePoint> = select(&db, first, &[&asset.to_string()])?;
        let needed = transaction.date;
        let first = first.first().map(|point| point.date);
        let late = first.filter(|&first| since <= needed && is_old_price(needed, first));
        Ok(late.map(|first| LateHistory { needed, first }))
    }

    /// Prices to fetch to be up to date, or `None` if the asset is not linked.
    pub fn price_request(&self, asset: AssetId, today: Date) -> Result<Option<PriceRequest>> {
        self.price_request_with(asset, today, None)
    }

    /// Like [`price_request`](Self::price_request) while the portfolio is compared with `index`: this
    /// asset needs its prices since the first purchase of any other.
    pub fn price_request_with(
        &self,
        asset: AssetId,
        today: Date,
        index: Option<AssetId>,
    ) -> Result<Option<PriceRequest>> {
        let db = self.connection.unchecked_transaction()?;
        price_request(&db, asset, today, index == Some(asset))
    }

    /// Records the answer to a request in one step. A price the user entered or deleted stays.
    pub fn record_prices(
        &mut self,
        request: &PriceRequest,
        history: &PriceHistory,
    ) -> Result<Recorded> {
        self.write(|db, now| record_prices(db, request, history, now))
    }

    /// Exchange rates to fetch to be up to date. `None` if every amount is in the displayed currency.
    pub fn rate_request(&self, displayed: Currency, today: Date) -> Result<Option<RateRequest>> {
        self.rate_request_with(displayed, today, None)
    }

    /// Like [`rate_request`](Self::rate_request) while the portfolio is compared with `index`, which
    /// may be the only thing in another currency.
    pub fn rate_request_with(
        &self,
        displayed: Currency,
        today: Date,
        index: Option<AssetId>,
    ) -> Result<Option<RateRequest>> {
        let db = self.connection.unchecked_transaction()?;
        rate_request(&db, displayed, today, index)
    }

    /// Records the answer to a request in one step. A rate the user entered or deleted stays.
    pub fn record_rates(
        &mut self,
        request: RateRequest,
        rates: &BTreeMap<Date, Rate>,
    ) -> Result<Recorded> {
        self.write(|db, now| {
            if !is_current(db, request)? {
                return Ok(Recorded::Outdated);
            }
            record_rates(db, rates, now)?;
            Ok(Recorded::Saved)
        })
    }

    /// Reported splits that wait for the user: until they are applied or ignored, the results of
    /// their assets are uncertain. Only a split after a transaction matters.
    pub fn pending_splits(&self) -> Result<Vec<PendingSplit>> {
        // One read transaction, so that all queries see the same state.
        let db = self.connection.unchecked_transaction()?;
        pending_splits(&db)
    }

    /// Records a reported split like one the user enters. Refused with [`Error::DateTaken`] if the
    /// asset has another split on that day.
    pub fn apply_reported_split(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| {
            let split = reported_split(db, asset, date)?.split;
            let others: Vec<Split> = read_dated(db, asset)?;
            if others.iter().any(|other| other.date == date) {
                return Err(Error::DateTaken(date));
            }
            keep_covered(db, vec![Scope::Asset(asset)], || upsert(db, &split, now))
        })
    }

    /// Remembers that the recorded quantities already count this split.
    pub fn ignore_reported_split(&mut self, asset: AssetId, date: Date) -> Result<()> {
        self.write(|db, now| {
            let split = reported_split(db, asset, date)?.split;
            let ignored = true;
            upsert(db, &ReportedSplit { split, ignored }, now)
        })
    }
}

pub(crate) fn pending_splits(db: &Connection) -> Result<Vec<PendingSplit>> {
    let reported: Vec<ReportedSplit> = select(db, "ignored = 0 ORDER BY asset_id, date", &[])?;
    let mut pending = Vec::new();
    for ReportedSplit { split, .. } in reported {
        let recorded: Vec<Split> = read_dated(db, split.asset)?;
        if recorded.iter().any(|other| is_same(other, &split)) {
            continue;
        }
        let mut holdings: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for transaction in read_transactions(db, Scope::Asset(split.asset))? {
            if transaction.date < split.date {
                let holding = holdings.entry(transaction.account).or_default();
                holding.push(transaction);
            }
        }
        if holdings.is_empty() {
            continue;
        }
        let earlier: Vec<_> = recorded
            .into_iter()
            .filter(|other| other.date < split.date)
            .collect();
        let (mut held, mut owed) = (Decimal::ZERO, Decimal::ZERO);
        for transactions in holdings.values() {
            let mut position = Position::EMPTY;
            for event in timeline(transactions, &earlier) {
                // After a merge, a sale can exceed the units held, and this split may be what it
                // lacks. No unit is left then.
                position = position.after(event)?;
            }
            let units = if position.is_short() {
                &mut owed
            } else {
                &mut held
            };
            *units = add(*units, position.quantity()?)?;
        }
        let (numerator, denominator) = (split.numerator.get(), split.denominator.get());
        let after = |units| div(mul(units, numerator.into())?, denominator.into());
        pending.push(PendingSplit {
            split,
            held_before: held,
            held_after: after(held)?,
            owed_before: owed,
            owed_after: after(owed)?,
        });
    }
    Ok(pending)
}

fn price_request(
    db: &Connection,
    id: AssetId,
    today: Date,
    is_index: bool,
) -> Result<Option<PriceRequest>> {
    let key = id.to_string();
    let link: Vec<Link> = select(db, "asset_id = ?1", &[&key])?;
    let Some(link) = link.into_iter().next() else {
        return Ok(None);
    };
    let assets: Vec<Asset> = select(db, "id = ?1", &[&key])?;
    let Some(asset) = assets.into_iter().next() else {
        return Ok(None);
    };
    let mut first = read_transactions(db, Scope::Asset(id))?
        .first()
        .map_or(today, |transaction| transaction.date.min(today));
    if is_watched(db, id)? {
        first = first.min(today.saturating_sub(WATCHED_YEARS.years()));
    }
    if is_index && let Some(purchase) = read_transactions(db, Scope::Portfolio)?.first() {
        first = first.min(purchase.date);
    }
    let mut needed = days_before(first, MARGIN);
    if link.since.is_none() {
        // At least what was fetched before, for a price given back to the source.
        let oldest = "SELECT min(date) FROM price WHERE asset_id = ?1 AND fetched = 1";
        let oldest: Option<String> = db.query_row(oldest, [&key], |row| row.get(0))?;
        if let Some(oldest) = oldest {
            let corrupt = Error::Corrupt {
                table: PricePoint::TABLE,
                column: "date",
            };
            needed = needed.min(oldest.parse().map_err(|_| corrupt)?);
        }
    }
    // CoinGecko reports none, and accepts few requests.
    let lacks_dividends = !link.with_dividends && link.listing.source == Source::Yahoo;
    let newest = "asset_id = ?1 AND fetched = 1 ORDER BY date DESC LIMIT 1";
    let newest: Vec<PricePoint> = select(db, newest, &[&key])?;
    Ok(Some(PriceRequest {
        asset: id,
        currency: asset.currency,
        listing: link.listing,
        today,
        needed,
        since: link.since,
        latest: newest.first().map(|point| point.date),
        whole: link.since.is_none_or(|since| needed < since) || lacks_dividends,
        is_index,
    }))
}

/// What [`record_prices`] does with an answer. Nothing is recorded.
pub(crate) fn judge_prices(
    db: &Connection,
    request: &PriceRequest,
    history: &PriceHistory,
) -> Result<Recorded> {
    let asset = request.asset;
    let current = price_request(db, asset, request.today, request.is_index)?;
    if current.map(PriceRequest::whole) != Some(request.clone().whole()) {
        return Ok(Recorded::Outdated);
    }
    if request.whole {
        return Ok(Recorded::Saved);
    }
    let reported = read_dated(db, asset)?;
    let has_new_split = new_splits(request, history, &reported).next().is_some();
    let (_, adjusted) = compare(&read_fetched(db, asset)?, history, request.latest);
    Ok(if adjusted > 0 || has_new_split {
        Recorded::WholeNeeded
    } else {
        Recorded::Saved
    })
}

pub(crate) fn record_prices(
    db: &Connection,
    request: &PriceRequest,
    history: &PriceHistory,
    now: &str,
) -> Result<Recorded> {
    let judged = judge_prices(db, request, history)?;
    if judged != Recorded::Saved {
        return Ok(judged);
    }
    let asset = request.asset;
    let id = asset.to_string();
    let reported: Vec<ReportedSplit> = read_dated(db, asset)?;
    let fetched = read_fetched(db, asset)?;
    let (same, adjusted) = compare(&fetched, history, request.latest);
    let has_new_split = new_splits(request, history, &reported).next().is_some();
    if request.whole
        && let Some((&first, _)) = history.closes.first_key_value()
    {
        // Older prices than the source still gives are worth keeping, unless they are not adjusted
        // like the new ones. A single difference is only a correction.
        let keeps_older = adjusted <= same && !has_new_split;
        for old in fetched {
            let kept = history.closes.contains_key(&old.date) || (keeps_older && old.date < first);
            if !kept {
                let values = [now, &id, &old.date.to_string()];
                tombstone_fetched::<PricePoint>(db, "asset_id = ?2 AND date = ?3", &values)?;
            }
        }
        let since = "UPDATE market_link SET fetched_since = ?1, with_dividends = 1
                     WHERE asset_id = ?2";
        db.execute(since, [&request.needed.to_string(), &id])?;
    }
    let prices: Vec<_> = history
        .closes
        .iter()
        .map(|(&date, &price)| PricePoint {
            asset,
            date,
            price,
            origin: Origin::Fetched,
        })
        .collect();
    upsert_fetched(db, &prices, now)?;

    for old in reported.iter().filter(|_| request.whole) {
        let date = old.split.date;
        if date >= request.needed && !history.splits.iter().any(|split| split.date == date) {
            let values = [now, &id, &date.to_string()];
            tombstone::<ReportedSplit>(db, "asset_id = ?2 AND date = ?3", &values)?;
        }
    }
    for &split in new_splits(request, history, &reported) {
        // The answer of the user holds for another listing of the asset too.
        let mut answers = reported.iter().filter(|known| known.ignored);
        let ignored = answers.any(|known| is_same(&known.split, &split));
        upsert(db, &ReportedSplit { split, ignored }, now)?;
    }
    let days = (request.from(), request.today);
    record_dividends(db, asset, days, request.whole, &history.dividends, now)?;
    Ok(Recorded::Saved)
}

/// Splits of an answer that were not reported before. One that has not taken effect yet must not be
/// applied: it is reported again later.
fn new_splits<'a>(
    request: &PriceRequest,
    history: &'a PriceHistory,
    reported: &[ReportedSplit],
) -> impl Iterator<Item = &'a Split> {
    let today = request.today;
    let splits = history.splits.iter().filter(move |s| s.date <= today);
    splits.filter(|split| !reported.iter().any(|known| known.split == **split))
}

fn read_fetched(db: &Connection, asset: AssetId) -> Result<Vec<PricePoint>> {
    let mut fetched: Vec<PricePoint> = read_dated(db, asset)?;
    fetched.retain(|point| point.origin == Origin::Fetched);
    Ok(fetched)
}

/// Number of days whose recorded and new prices are about the same, and number of the others. The
/// newest recorded price is left out, because it may be from before the close.
fn compare(fetched: &[PricePoint], history: &PriceHistory, latest: Option<Date>) -> (usize, usize) {
    // Less than the effect of a 21-for-20 split. Smaller ones are found because they are reported.
    let tolerance = Decimal::new(4, 2);
    let (mut same, mut adjusted) = (0, 0);
    for old in fetched.iter().filter(|old| Some(old.date) != latest) {
        if let Some(new) = history.closes.get(&old.date) {
            let (old, new) = (old.price.get(), new.get());
            let allowed = new.checked_mul(tolerance).unwrap_or_default();
            let difference = old.checked_sub(new).unwrap_or(Decimal::MAX).abs();
            if difference <= allowed {
                same += 1;
            } else {
                adjusted += 1;
            }
        }
    }
    (same, adjusted)
}

/// Whether the same rates would still be asked for.
pub(crate) fn is_current(db: &Connection, request: RateRequest) -> Result<bool> {
    let current = rate_request(db, request.displayed, request.today, request.index)?;
    Ok(current == Some(request))
}

pub(crate) fn record_rates(db: &Connection, rates: &BTreeMap<Date, Rate>, now: &str) -> Result<()> {
    let rates: Vec<_> = rates
        .iter()
        .map(|(&date, &usd_per_eur)| ExchangeRate {
            date,
            usd_per_eur,
            origin: Origin::Fetched,
        })
        .collect();
    upsert_fetched(db, &rates, now)?;
    fill_rate_gaps(db, &rates)
}

fn rate_request(
    db: &Connection,
    displayed: Currency,
    today: Date,
    index: Option<AssetId>,
) -> Result<Option<RateRequest>> {
    let assets: Vec<Asset> = select(db, "TRUE", &[])?;
    let currencies: BTreeMap<_, _> = assets.iter().map(|a| (a.id, a.currency)).collect();
    let transactions = read_transactions(db, Scope::Portfolio)?;
    let index_currency = index.and_then(|index| currencies.get(&index));
    let is_index_foreign = index_currency.is_some_and(|&currency| currency != displayed);
    // The value of what is held, and the amounts of the transactions.
    let needs_rate = is_index_foreign
        || transactions.iter().any(|t| {
            t.needs_rate(displayed) || currencies.get(&t.asset).is_some_and(|&c| c != displayed)
        });
    let first_trade = transactions.first().filter(|_| needs_rate).map(|t| t.date);
    let incomes = read_incomes(db, Scope::Portfolio)?;
    let mut incomes = incomes.iter().filter(|income| income.currency != displayed);
    let first_income = incomes.next().map(|income| income.date);
    let first_cash = first_foreign_cash(&read_cash(db, Scope::Portfolio)?, displayed);
    let first_item = first_foreign_value(&read_manual(db)?, displayed);
    let Some(first) = [first_trade, first_income, first_cash, first_item]
        .into_iter()
        .flatten()
        .min()
    else {
        return Ok(None);
    };
    let needed = days_before(first.min(today), MARGIN).max(FIRST_RATE);
    let newest = |order: &str| -> Result<Option<Date>> {
        let condition = format!("fetched = 1 ORDER BY date {order} LIMIT 1");
        let rates: Vec<ExchangeRate> = select(db, &condition, &[])?;
        Ok(rates.first().map(|rate| rate.date))
    };
    // The first rate can be a few days after the first one asked for.
    let from = match (newest("ASC")?, newest("DESC")?) {
        (Some(first), Some(latest)) if days_before(first, MARGIN) <= needed => {
            let latest = days_before(latest.min(today), OVERLAP);
            let gap = first_rate_gap(db, needed)?.map(|known| days_before(known, OVERLAP));
            gap.map_or(latest, |gap| gap.clamp(needed, latest.max(needed)))
        }
        _ => needed,
    };
    Ok(Some(RateRequest {
        from,
        today,
        displayed,
        index,
    }))
}

/// The last day with a rate before the first gap that no holidays explain, after the first needed
/// day. The rates of two devices, once merged, can leave one between them.
fn first_rate_gap(db: &Connection, needed: Date) -> Result<Option<Date>> {
    let sql = "SELECT min(previous) FROM (
                   SELECT date, lag(date) OVER (ORDER BY date) AS previous FROM exchange_rate
               ) WHERE julianday(date) - julianday(max(previous, ?1)) > ?2";
    let values = (needed.to_string(), MARGIN);
    let gap: Option<String> = db.query_row(sql, values, |row| row.get(0))?;
    let read = |day: String| {
        day.parse().map_err(|_| Error::Corrupt {
            table: ExchangeRate::TABLE,
            column: "date",
        })
    };
    gap.map(read).transpose()
}

/// Remembers the days for which the source has no rate, as deleted rows, so that
/// [`first_rate_gap`] does not find them again at every update. Their time is older than any other:
/// a rate that another device has wins.
fn fill_rate_gaps(db: &Connection, rates: &[ExchangeRate]) -> Result<()> {
    const OLDEST: &str = "1970-01-01T00:00:00.000000Z";
    let sql = "INSERT INTO exchange_rate (date, usd_per_eur, fetched, updated_at, deleted_at)
               VALUES (?1, ?2, 1, ?3, ?3) ON CONFLICT DO NOTHING";
    for pair in rates.windows(2) {
        let [before, after] = pair else { continue };
        let mut day = before.date.saturating_add(MARGIN.days());
        while day < after.date {
            let rate = before.usd_per_eur.get().to_string();
            db.execute(sql, [&day.to_string(), &rate, OLDEST])?;
            day = day.saturating_add(MARGIN.days());
        }
    }
    Ok(())
}

fn reported_split(db: &Connection, asset: AssetId, date: Date) -> Result<ReportedSplit> {
    let reported: Vec<ReportedSplit> = read_dated(db, asset)?;
    let mut reported = reported.into_iter();
    reported
        .find(|reported| reported.split.date == date)
        .ok_or(Error::NotFound(ReportedSplit::TABLE))
}

/// Whether both are the same event, which two sources may date differently.
pub(crate) fn is_same(a: &Split, b: &Split) -> bool {
    let product = |x: NonZeroU32, y: NonZeroU32| u64::from(x.get()) * u64::from(y.get());
    product(a.numerator, b.denominator) == product(b.numerator, a.denominator) && is_near(a, b)
}

/// Whether the days of both are as near as those of one event can be.
pub(crate) fn is_near(a: &Split, b: &Split) -> bool {
    days_before(a.date, SAME_SPLIT) <= b.date && days_before(b.date, SAME_SPLIT) <= a.date
}

fn days_before(date: Date, days: i32) -> Date {
    date.saturating_sub(days.days())
}
