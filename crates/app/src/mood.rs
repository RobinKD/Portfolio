//! Commands for the mood of the markets. What they know is forgotten when the application closes, and
//! never reaches the portfolio, its backups or another device.

use std::{
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
};

use jiff::{SignedDuration, Timestamp, ToSpan, civil::Date};
use portfolio_core::{MarketMood, domain::Amount};
use portfolio_market::Error;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, command};

use crate::{ApiError, Portfolio, data::decimal_text, update::in_background};

type Result<T> = std::result::Result<T, ApiError>;

/// Opening the page again within this time does not ask the source again, even after a failure.
const PAUSE: SignedDuration = SignedDuration::from_hours(6);

/// What the user allows to ask the source for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Automatic updates are off.
    Never,
    WhenDue,
    Now,
}

/// Of this session, for each source.
#[derive(Debug, Default)]
pub struct Memory {
    stocks: Mutex<Known<StockMood>>,
    coins: Mutex<Known<CoinMood>>,
}

#[derive(Debug)]
struct Known<T> {
    /// Time of the last request, whatever its outcome.
    asked: Option<Timestamp>,
    answer: MoodAnswer<T>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MoodAnswer<T> {
    mood: Option<T>,
    /// Why the last request gave nothing.
    failure: Option<ApiError>,
}

/// The last close of the VIX.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMood {
    date: String,
    close: String,
    others: usize,
    /// Whole percentage of the others that are lower.
    higher_than: Option<String>,
}

/// The index of CoinGecko.
#[derive(Debug, Clone, Serialize)]
pub struct CoinMood {
    time: String,
    value: u8,
    sentiment: Option<&'static str>,
}

/// The last known VIX, after asking for it if that is allowed. A failure is told next to it.
#[command]
pub async fn stock_mood<R: Runtime>(app: AppHandle<R>, ask: Ask) -> Result<MoodAnswer<StockMood>> {
    let portfolio = app.state::<Portfolio>();
    if portfolio.is_demo() {
        return stocks(&example(portfolio.today())).map(MoodAnswer::known);
    }
    in_background(app.clone(), move |portfolio, client| {
        let fetch = || stocks(&client.volatility(portfolio.today()).map_err(from_source)?);
        let known = &app.state::<Memory>().stocks;
        Ok(read(known, ask, || portfolio.now().timestamp(), fetch))
    })
    .await
}

/// The same for the Fear & Greed index of cryptocurrencies.
#[command]
pub async fn coin_mood<R: Runtime>(app: AppHandle<R>, ask: Ask) -> Result<MoodAnswer<CoinMood>> {
    let portfolio = app.state::<Portfolio>();
    if portfolio.is_demo() {
        return Ok(MoodAnswer::known(CoinMood {
            time: portfolio.now().timestamp().to_string(),
            value: 62,
            sentiment: Some("greed"),
        }));
    }
    in_background(app.clone(), move |portfolio, client| {
        let fetch = || {
            let found = client
                .fear_and_greed(portfolio.now().timestamp())
                .map_err(from_source)?;
            Ok(CoinMood {
                time: found.time.to_string(),
                value: found.value,
                sentiment: found.sentiment,
            })
        };
        let known = &app.state::<Memory>().coins;
        Ok(read(known, ask, || portfolio.now().timestamp(), fetch))
    })
    .await
}

/// Locked during the request, so that a second opening waits for its answer. The time is read after
/// that, or it could be before the one of the request, like after a clock was set back.
fn read<T: Clone>(
    known: &Mutex<Known<T>>,
    ask: Ask,
    now: impl FnOnce() -> Timestamp,
    fetch: impl FnOnce() -> Result<T>,
) -> MoodAnswer<T> {
    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
    let now = now();
    if ask == Ask::Now || (ask == Ask::WhenDue && known.is_due(now)) {
        known.asked = Some(now);
        match fetch() {
            Ok(mood) => known.answer = MoodAnswer::known(mood),
            Err(error) => known.answer.failure = Some(error),
        }
    }
    known.answer.clone()
}

impl<T> MoodAnswer<T> {
    const fn known(mood: T) -> Self {
        Self {
            mood: Some(mood),
            failure: None,
        }
    }
}

/// Written by hand, because a derived one would ask the same of `T`.
impl<T> Default for Known<T> {
    fn default() -> Self {
        Self {
            asked: None,
            answer: MoodAnswer {
                mood: None,
                failure: None,
            },
        }
    }
}

impl<T> Known<T> {
    /// Also if the clock was set back.
    fn is_due(&self, now: Timestamp) -> bool {
        self.asked.is_none_or(|asked| {
            let elapsed = now.duration_since(asked);
            elapsed.is_negative() || elapsed >= PAUSE
        })
    }
}

/// The texts of these errors are about an asset of the user.
fn from_source(error: Error) -> ApiError {
    match error {
        Error::NotFound | Error::NoPrices | Error::Currency(_) => ApiError::SourceChanged,
        error => error.into(),
    }
}

fn stocks(closes: &BTreeMap<Date, Amount>) -> Result<StockMood> {
    let mood = MarketMood::new(closes)?.ok_or(ApiError::SourceChanged)?;
    Ok(StockMood {
        date: mood.date.to_string(),
        close: decimal_text(mood.close.get()),
        others: mood.others,
        higher_than: mood.higher_than.map(decimal_text),
    })
}

/// Invented closes for the demo, which asks no source.
fn example(today: Date) -> BTreeMap<Date, Amount> {
    let closes = (1..=250_i64).filter_map(|age| {
        let cents = 1550 + (age * 37) % 900 - (age * 53) % 400;
        let close = Amount::new(Decimal::new(cents, 2)).ok()?;
        Some((today.checked_sub(age.days()).ok()?, close))
    });
    closes.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_due_after_six_hours() {
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let mut known = Known::<()>::default();
        assert!(known.is_due(at("2025-03-31T20:00:00Z")));
        known.asked = Some(at("2025-03-31T20:00:00Z"));
        assert!(!known.is_due(at("2025-03-31T20:00:00Z")));
        assert!(!known.is_due(at("2025-04-01T01:59:59Z")));
        assert!(known.is_due(at("2025-04-01T02:00:00Z")));
        assert!(known.is_due(at("2025-03-31T19:59:59Z")));
    }

    #[test]
    fn only_what_is_allowed_is_asked_and_a_failure_waits_too() {
        let known = Mutex::new(Known::<()>::default());
        let now = Timestamp::UNIX_EPOCH;
        let mut asked = 0;
        let mut ask = |ask| {
            let answer = read(
                &known,
                ask,
                || now,
                || {
                    asked += 1;
                    Err(ApiError::Offline)
                },
            );
            assert!(answer.mood.is_none());
            (asked, answer.failure.is_some())
        };
        assert_eq!(ask(Ask::Never), (0, false));
        assert_eq!(ask(Ask::WhenDue), (1, true));
        assert_eq!(ask(Ask::WhenDue), (1, true));
        assert_eq!(ask(Ask::Never), (1, true));
        assert_eq!(ask(Ask::Now), (2, true));
    }

    #[test]
    fn an_opening_that_waited_does_not_ask_with_an_older_time() {
        let known = Mutex::new(Known::<()>::default());
        let now = || {
            assert!(known.try_lock().is_err());
            Timestamp::UNIX_EPOCH
        };
        read(&known, Ask::WhenDue, now, || Ok(()));
    }
}
