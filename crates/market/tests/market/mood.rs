//! The mood of the markets. The answers are those of 2026-12-29 before the American market opened,
//! with fewer days and fewer currencies.

use std::time::Duration;

use jiff::Timestamp;
use portfolio_core::domain::Source;
use portfolio_market::{Client, Error};

use crate::{
    answering, date,
    fake::{ok, status},
};

const GLOBAL: &str = include_str!("answers/coingecko-global.json");
const MOOD: &str = include_str!("answers/yahoo-mood.json");

/// Some minutes after the answers.
fn now() -> Timestamp {
    "2026-12-29T07:10:00Z".parse().unwrap()
}

fn closes_of(answer: String) -> Result<Vec<String>, Error> {
    let (client, _fake) = answering(move |_| ok(answer.clone()));
    let closes = client.volatility(date("2026-12-29"))?;
    let closes = closes
        .iter()
        .map(|(day, close)| format!("{day} {}", close.get()));
    Ok(closes.collect())
}

#[test]
fn reads_a_year_without_the_empty_days() {
    let (client, fake) = answering(|_| ok(MOOD));
    client.volatility(date("2026-12-29")).unwrap();
    let requests = fake.requests();
    assert_eq!(requests.len(), 1);
    let line = requests[0].lines().next().unwrap();
    let expected = "GET /v8/finance/chart/%5EVIX?range=1y&interval=1d HTTP/1.1";
    assert_eq!(line, expected);

    // 2026-12-25 is empty.
    let expected = [
        "2025-12-29 14.2",
        "2025-12-30 14.33",
        "2025-12-31 14.95",
        "2026-12-21 17",
        "2026-12-22 17.35",
        "2026-12-23 15.68",
        "2026-12-24 14.82",
        "2026-12-28 15.43",
    ];
    assert_eq!(closes_of(MOOD.to_owned()).unwrap(), expected);
}

#[test]
fn the_day_in_progress_has_no_close_yet() {
    // The session of 2026-12-28, at noon and once it is over.
    let during = |time: &str| {
        let session = MOOD.replace("1798531200", "1798444800");
        let session = session.replace("1798578900", "1798492500");
        closes_of(session.replace("1798492501", time)).unwrap()
    };
    let last = |closes: Vec<String>| closes.last().unwrap().clone();
    assert_eq!(last(during("1798480800")), "2026-12-24 14.82");
    assert_eq!(last(during("1798492501")), "2026-12-28 15.43");
}

#[test]
fn other_answers_are_refused() {
    for (part, bad, error) in [
        ("\"USD\"", "\"EUR\"", Error::Currency("EUR".to_owned())),
        ("\"^VIX\"", "\"^VXN\"", Error::Unexpected),
        ("17.0", "-17.0", Error::Unexpected),
        ("[1766995200,", "[", Error::Unexpected),
        ("{\"chart\"", "<html>", Error::Unexpected),
        ("\"regularMarketTime\"", "\"time\"", Error::Unexpected),
        ("\"currentTradingPeriod\"", "\"period\"", Error::Unexpected),
    ] {
        assert!(MOOD.contains(part), "{part}");
        assert_eq!(closes_of(MOOD.replace(part, bad)), Err(error), "{bad}");
    }
    let (client, _fake) = answering(|_| ok(MOOD));
    // Nothing that recent.
    let later = client.volatility(date("2028-12-29"));
    assert_eq!(later, Err(Error::NoPrices));
}

#[test]
fn failures_are_told_apart() {
    let (client, _fake) = answering(|_| status(429));
    let today = date("2026-12-29");
    assert_eq!(client.volatility(today), Err(Error::Throttled));
    assert_eq!(client.fear_and_greed(now()), Err(Error::Throttled));
    let nowhere = "http://127.0.0.1:9";
    let client = Client::with_servers(nowhere, nowhere, Duration::from_secs(5));
    assert_eq!(client.volatility(today), Err(Error::Offline));
    assert_eq!(client.fear_and_greed(now()), Err(Error::Offline));
}

#[test]
fn the_prices_go_on_when_the_mood_is_told_to_wait() {
    let is_mood = |path: &str| path.contains("VIX") || path.contains("/global");
    let (client, fake) = answering(move |path| status(if is_mood(path) { 429 } else { 503 }));
    let today = date("2026-12-29");
    for _ in 0..2 {
        assert_eq!(client.volatility(today), Err(Error::Throttled));
        assert_eq!(client.fear_and_greed(now()), Err(Error::Throttled));
    }
    assert_eq!(fake.requests().len(), 2);
    for source in [Source::Yahoo, Source::CoinGecko] {
        assert_eq!(client.search(source, "coin"), Err(Error::Unavailable));
    }
    assert_eq!(fake.requests().len(), 4);

    // The other way round, the mood waits too.
    let (client, fake) = answering(|_| status(429));
    for source in [Source::Yahoo, Source::CoinGecko] {
        assert_eq!(client.search(source, "coin"), Err(Error::Throttled));
    }
    assert_eq!(client.volatility(today), Err(Error::Throttled));
    assert_eq!(client.fear_and_greed(now()), Err(Error::Throttled));
    assert_eq!(fake.requests().len(), 2);
}

#[test]
fn reads_the_index_of_cryptocurrencies() {
    let (client, fake) = answering(|_| ok(GLOBAL));
    let found = client.fear_and_greed(now()).unwrap();
    assert_eq!((found.value, found.sentiment), (18, Some("extreme_fear")));
    assert_eq!(found.time.to_string(), "2026-12-29T07:04:59Z");
    let line = fake.requests()[0].lines().next().unwrap().to_owned();
    assert_eq!(line, "GET /api/v3/global HTTP/1.1");

    for (part, other, expected) in [
        (":18", ":0", Ok((0, Some("extreme_fear")))),
        (":18", ":100", Ok((100, Some("extreme_fear")))),
        ("\"extreme_fear\"", "\"<b>panic\"", Ok((18, None))),
        ("\"extreme_fear\"", "null", Ok((18, None))),
        (":18", ":101", Err(Error::Unexpected)),
        (":18", ":-1", Err(Error::Unexpected)),
        (":18", ":null", Err(Error::Unexpected)),
        ("fear_and_greed_index", "other", Err(Error::Unexpected)),
        (":1798527899", ":99999999999999", Err(Error::Unexpected)),
        // One day late is a wrong clock, and a year is a wrong answer.
        (":1798527899", ":1798614299", Ok((18, Some("extreme_fear")))),
        (":1798527899", ":1830063899", Err(Error::Unexpected)),
        ("{\"data\"", "<html>", Err(Error::Unexpected)),
    ] {
        assert!(GLOBAL.contains(part), "{part}");
        let (client, _fake) = answering(move |_| ok(GLOBAL.replace(part, other)));
        let found = client.fear_and_greed(now());
        assert_eq!(
            found.map(|it| (it.value, it.sentiment)),
            expected,
            "{other}"
        );
    }
}
