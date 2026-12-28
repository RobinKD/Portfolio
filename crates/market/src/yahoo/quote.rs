//! The price at one moment, as precise as Yahoo still has it.

use std::collections::BTreeMap;

use jiff::{
    SignedDuration, Timestamp, ToSpan,
    civil::{Date, DateTime, Time},
    tz::TimeZone,
};
use portfolio_core::domain::{Amount, Currency};
use rust_decimal::Decimal;

use super::{ChartResult, Meta, chart, closes, day, history, splits, zone};
use crate::{
    Error, Result,
    http::Server,
    number::price,
    quote::{At, Moment, Quote, QuoteTime, Step},
};

/// Prices during the day that Yahoo keeps for a limited time.
struct Intraday {
    step: Step,
    interval: &'static str,
    length: SignedDuration,
    /// Age of the oldest ones (checked on 2026-12-27).
    kept: SignedDuration,
    /// How far back to look for the last price, over nights, weekends and holidays.
    look_back: SignedDuration,
}

const fn days(days: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * days)
}

/// From the most precise. A longer look back would only make the answers larger: the next one
/// covers what is not found.
const INTRADAY: [Intraday; 3] = [
    Intraday {
        step: Step::Minute,
        interval: "1m",
        length: SignedDuration::from_mins(1),
        kept: days(30),
        look_back: days(4),
    },
    Intraday {
        step: Step::FiveMinutes,
        interval: "5m",
        length: SignedDuration::from_mins(5),
        kept: days(60),
        look_back: days(7),
    },
    Intraday {
        step: Step::Hour,
        interval: "1h",
        length: SignedDuration::from_hours(1),
        kept: days(730),
        look_back: days(10),
    },
];
/// The limit moves on while the request travels.
const MARGIN: SignedDuration = SignedDuration::from_mins(10);
/// Days before the date, so that there is a close even after a long holiday.
const LAST_CLOSES: i32 = 14;
/// The closing auction ends a few minutes after the regular session.
const AUCTION: SignedDuration = SignedDuration::from_mins(15);
/// No exchange is open for less on a normal day.
const NORMAL_SESSION: SignedDuration = SignedDuration::from_hours(6);

/// The last price at the moment. The daily prices come first: they tell the time zone, the splits
/// since then, and the answer if there is nothing more precise.
pub(crate) fn quote(
    server: &Server,
    symbol: &str,
    currency: Currency,
    moment: &Moment,
) -> Result<Quote> {
    let from = moment.date.saturating_sub(LAST_CLOSES.days());
    let today = TimeZone::UTC.to_datetime(moment.now).date();
    let daily = history(server, symbol, currency, (from, today), "split")?;
    let zone = zone(&daily.meta)?;
    let limit = moment.limit();

    let latest = latest(&daily.meta)?;
    let latest = latest.filter(|(time, _)| moment.at == At::Now || *time <= limit);
    let latest = latest.map(|(time, price)| (QuoteTime::At(time, Step::Latest), price));
    let closes = closes(&daily, &zone, from, today)?;
    let closing_time = closing_time(&daily.meta, &zone)?;
    let is_known = |date| is_closed(date, zone.to_datetime(limit), closing_time);
    let close = |until| last_close(&closes, until, is_known);
    let found = match moment.at {
        At::Now => latest.or_else(|| close(today)),
        // Its day is not over at the exchange: the last price until now is the best answer.
        At::Close if !is_known(moment.date) => match latest {
            Some((QuoteTime::At(time, _), _)) if day(time.as_second(), &zone)? == moment.date => {
                latest
            }
            _ => close(moment.date),
        },
        At::Close => close(moment.date),
        At::Time(_) if latest.is_some() => latest,
        At::Time(time) => {
            let close = close(day(time.as_second(), &zone)?);
            let precise = intraday(server, symbol, currency, time, moment.now);
            match (precise, close) {
                // A day without a single bar can still have a close.
                (Some((QuoteTime::At(time, _), _)), Some((QuoteTime::Close(date), _)))
                    if day(time.as_second(), &zone)? < date =>
                {
                    close
                }
                (precise, close) => precise.or(close),
            }
        }
    };
    let (time, price) = found.ok_or(Error::NoPrices)?;
    let newest = day(moment.now.as_second(), &zone)?;
    let (price, before_split) = undo_splits(price.get(), &daily, &zone, moment.date, newest)?;
    Ok(Quote {
        price,
        time,
        before_split,
    })
}

/// The newest price of all and its time.
fn latest(meta: &Meta) -> Result<Option<(Timestamp, Amount)>> {
    let (Some(time), Some(last)) = (meta.regular_market_time, meta.regular_market_price) else {
        return Ok(None);
    };
    let time = Timestamp::from_second(time).map_err(|_| Error::Unexpected)?;
    Ok(price(last)?.map(|price| (time, price)))
}

fn last_close(
    closes: &BTreeMap<Date, Amount>,
    until: Date,
    is_known: impl Fn(Date) -> bool,
) -> Option<(QuoteTime, Amount)> {
    let mut newest = closes.range(..=until).rev();
    let known = newest.find(|(date, _)| is_known(**date));
    known.map(|(&date, &price)| (QuoteTime::Close(date), price))
}

/// Whether the close of a day was known at this moment, both on the calendar of the exchange.
fn is_closed(date: Date, at: DateTime, closing_time: Option<Time>) -> bool {
    let after_close = closing_time.is_some_and(|close| at.time() >= close);
    date < at.date() || (date == at.date() && after_close)
}

/// Time from which the close of a day is known. The answer only has the session of the current day,
/// and a day that ends early says nothing about the others: `None` means at midnight.
fn closing_time(meta: &Meta, zone: &TimeZone) -> Result<Option<Time>> {
    let Some(periods) = &meta.current_trading_period else {
        return Ok(None);
    };
    let (start, end) = periods.regular.bounds()?;
    if start.duration_until(end) < NORMAL_SESSION {
        return Ok(None);
    }
    let known = end.checked_add(AUCTION).map_err(|_| Error::Unexpected)?;
    let known = zone.to_datetime(known);
    Ok((known.date() == zone.to_datetime(start).date()).then_some(known.time()))
}

/// The most precise price before this time that Yahoo still has. Whatever goes wrong, the daily
/// prices remain.
fn intraday(
    server: &Server,
    symbol: &str,
    currency: Currency,
    time: Timestamp,
    now: Timestamp,
) -> Option<(QuoteTime, Amount)> {
    for kind in &INTRADAY {
        let oldest = now.checked_sub(kind.kept).ok()?.checked_add(MARGIN).ok()?;
        if time <= oldest {
            continue;
        }
        let start = time.checked_sub(kind.look_back).ok()?.max(oldest);
        let (start, end) = (start.as_second().to_string(), time.as_second().to_string());
        let query = [
            ("period1", &*start),
            ("period2", &*end),
            ("interval", kind.interval),
            ("includePrePost", "false"),
        ];
        let answer = chart(server, symbol, currency, &query);
        match answer.and_then(|answer| last_bar(&answer, kind.length, time)) {
            Ok(Some((time, price))) => return Some((QuoteTime::At(time, kind.step), price)),
            // The other steps would not get an answer either.
            Err(Error::Offline | Error::Throttled | Error::Unavailable) => return None,
            // Yahoo refuses what is too old for it with an error of its own.
            Ok(None) | Err(_) => {}
        }
    }
    None
}

/// The last bar that was complete at this time, with the time it ends.
///
/// The time of a bar is its *start*, and its close is the last price *until its end*: a bar that
/// still runs at the moment holds a price from after it. The last bar of a session ends with it.
///
/// Yahoo adds the newest price of all after the bars, at times under the end of an earlier session:
/// only what starts within a session is a bar.
fn last_bar(
    result: &ChartResult,
    length: SignedDuration,
    limit: Timestamp,
) -> Result<Option<(Timestamp, Amount)>> {
    let (quote,) = &result.indicators.quote;
    if quote.close.len() != result.timestamp.len() {
        return Err(Error::Unexpected);
    }
    let sessions = result.meta.trading_periods.iter().flatten();
    let sessions = sessions.map(super::Session::bounds);
    let sessions: Vec<_> = sessions.collect::<Result<_>>()?;
    for (&start, &close) in result.timestamp.iter().zip(&quote.close).rev() {
        let start = Timestamp::from_second(start).map_err(|_| Error::Unexpected)?;
        let mut sessions = sessions.iter();
        let Some((_, closing)) = sessions.find(|(open, end)| (*open..*end).contains(&start)) else {
            continue;
        };
        let end = start.checked_add(length).map_err(|_| Error::Unexpected)?;
        let end = end.min(*closing);
        if end <= limit
            && let Some(close) = close
            && let Some(price) = price(close)?
        {
            return Ok(Some((end, price)));
        }
    }
    Ok(None)
}

/// The price in the units of `date`, and whether they are not those of today. Every price of Yahoo
/// is adjusted for the splits until today.
///
/// Days are compared, as in the calculations of the portfolio: the quantity of a transaction already
/// counts a split of the same day.
fn undo_splits(
    price: Decimal,
    daily: &ChartResult,
    zone: &TimeZone,
    date: Date,
    today: Date,
) -> Result<(Decimal, bool)> {
    let (mut after, mut before) = (Decimal::ONE, Decimal::ONE);
    let mut found = false;
    for split in splits(daily, zone)? {
        if split.date > date && split.date <= today {
            let (numerator, denominator) = (split.numerator.get(), split.denominator.get());
            after = after
                .checked_mul(numerator.into())
                .ok_or(Error::Unexpected)?;
            before = before
                .checked_mul(denominator.into())
                .ok_or(Error::Unexpected)?;
            found = true;
        }
    }
    // Divided last, to stay exact as long as possible.
    let price = price.checked_mul(after).and_then(|p| p.checked_div(before));
    Ok((price.ok_or(Error::Unexpected)?, found))
}
