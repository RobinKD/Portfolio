//! The price at one moment. The user is in Paris, and now is 2026-12-27 at 21:04, a Sunday.

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use portfolio_core::domain::{Currency, Listing, Name, Source};
use portfolio_market::{Client, Error, Moment, Quote, QuoteTime};

use crate::{
    answering, date,
    fake::{Answer, Fake, ok, status},
};

/// The end of the session of 2026-12-23, and the newest price, from the day after.
const MINUTES: &str = include_str!("answers/yahoo-minutes.json");
const ETF_DAYS: &str = include_str!("answers/yahoo-etf-days.json");
/// A share that was split 10 for 1 on 2025-11-17.
const HOURS: &str = include_str!("answers/yahoo-hours.json");
const DAYS: &str = include_str!("answers/yahoo-days.json");
/// A share that was split 10 for 1 on 2024-06-10.
const OLD_DAYS: &str = include_str!("answers/yahoo-split.json");
const COIN: &str = include_str!("answers/coingecko-hours.json");

fn now() -> ZonedDateTime {
    let now: Timestamp = "2026-12-27T20:04:00Z".parse().unwrap();
    now.to_zoned_datetime(TimeZone::get("Europe/Paris").unwrap())
}

/// Asks for the price at `2026-12-23 18:00`, or at `2026-12-23` without a time.
fn ask(client: &Client, source: Source, symbol: &str, moment: &str) -> Result<Quote, Error> {
    let (day, time) = moment.split_once(' ').unzip();
    let time = time.map(|time| time.parse().unwrap());
    let moment = Moment::new(date(day.unwrap_or(moment)), time, &now())?;
    let currency = match symbol {
        "NFLX" | "NVDA" => Currency::Usd,
        _ => Currency::Eur,
    };
    let symbol = Name::new(symbol).unwrap();
    client.quote(&Listing { source, symbol }, currency, &moment)
}

/// The price, its time in UTC, its step, and whether a split was undone.
fn text(quote: Quote) -> String {
    let time = match quote.time {
        QuoteTime::Close(date) => format!("{date} close"),
        QuoteTime::At(time, step) => format!("{time} {step:?}"),
    };
    let split = if quote.before_split { " split" } else { "" };
    format!("{} {time}{split}", quote.price.normalize())
}

/// Number of requests for each interval.
fn asked(fake: &Fake) -> [usize; 4] {
    ["1m", "5m", "1h", "1d"].map(|interval| {
        let interval = format!("interval={interval}&");
        let requests = fake.requests().into_iter();
        requests.filter(|r| r.contains(&interval)).count()
    })
}

/// Yahoo with these prices for each interval. It refuses the others like those that are too old.
fn yahoo(prices: &'static [(&'static str, &'static str)]) -> (Client, Fake) {
    answering(move |path| {
        let found = prices
            .iter()
            .find(|(interval, _)| path.contains(&format!("interval={interval}&")));
        found.map_or_else(|| status(422), |(_, answer)| ok(*answer))
    })
}

#[test]
fn a_minute_counts_once_it_is_over() {
    let (client, fake) = yahoo(&[("1m", MINUTES), ("1d", ETF_DAYS)]);
    let at = |moment: &str| ask(&client, Source::Yahoo, "IWDA.AS", moment).map(text);
    // The bar of 17:27 ends at 17:28, and the one of 17:28 holds prices from after it.
    let during = at("2026-12-23 17:28").unwrap();
    assert_eq!(during, "131.21 2026-12-23T16:28:00Z Minute");
    // Nobody traded from 17:26 to 17:27.
    let quiet = at("2026-12-23 17:27").unwrap();
    assert_eq!(quiet, "131.22 2026-12-23T16:26:00Z Minute");
    // After the close, not the price of the next day, which the answer gives with this time.
    for evening in ["2026-12-23 17:30", "2026-12-23 23:00", "2026-12-24 08:59"] {
        let closed = at(evening).unwrap();
        assert_eq!(closed, "131.22 2026-12-23T16:30:00Z Minute", "{evening}");
    }
    assert_eq!(asked(&fake), [5, 0, 0, 5]);
    // Nothing but the symbol and the times leaves the device.
    let expected = "GET /v8/finance/chart/IWDA.AS?period1=1797697680&period2=1798043280\
                    &interval=1m&includePrePost=false HTTP/1.1\r\n";
    assert!(fake.requests()[1].starts_with(expected));
}

#[test]
fn a_closed_market_gives_its_last_price() {
    let (client, fake) = yahoo(&[("1d", ETF_DAYS)]);
    let at = |moment: &str| ask(&client, Source::Yahoo, "IWDA.AS", moment).map(text);
    let friday = "132.06 2026-12-24T13:02:45Z Latest";
    for weekend in ["2026-12-27", "2026-12-27 21:00", "2026-12-25 10:00"] {
        assert_eq!(at(weekend).unwrap(), friday, "{weekend}");
    }
    assert_eq!(asked(&fake), [0, 0, 0, 3]);
    // Without a time, it is the last close of the days until then. Two of them have none.
    assert_eq!(at("2026-12-26").unwrap(), "132.06 2026-12-24 close");
    assert_eq!(at("2026-12-23").unwrap(), "131.27 2026-12-23 close");
    assert_eq!(at("2026-12-21").unwrap(), "127.72 2026-12-17 close");
    assert_eq!(at("2026-12-01"), Err(Error::NoPrices));
}

#[test]
fn each_step_replaces_one_that_is_missing() {
    let empty: &str = r#"{"chart":{"result":[{"meta":{"currency":"USD","symbol":"NFLX",
        "exchangeTimezoneName":"America/New_York","dataGranularity":"5m"},
        "indicators":{"quote":[{}]}}]}}"#;
    let answers = [("5m", empty), ("1h", HOURS), ("1d", DAYS)];
    let (client, fake) = yahoo(Vec::leak(answers.to_vec()));
    let at = |moment: &str| ask(&client, Source::Yahoo, "NFLX", moment).map(text);
    // The limits are 30, 60 and 730 days.
    for (day, expected) in [
        ("2026-12-01 16:00", [1, 1, 1, 1]),
        ("2026-11-10 16:00", [1, 2, 2, 2]),
        ("2026-06-10 16:00", [1, 2, 3, 3]),
        ("2024-12-20 16:00", [1, 2, 3, 4]),
    ] {
        let _ = at(day);
        assert_eq!(asked(&fake), expected, "{day}");
    }
}

/// On 2025-11-13, the share closed at 1154.23 dollars. Yahoo now says 115.423.
#[test]
fn a_later_split_is_undone_during_the_day_too() {
    let (client, _fake) = yahoo(&[("1h", HOURS), ("1d", DAYS)]);
    let at = |moment: &str| ask(&client, Source::Yahoo, "NFLX", moment).map(text);
    let hour = at("2025-11-13 17:00").unwrap();
    assert_eq!(hour, "1161.365 2025-11-13T15:30:00Z Hour split");
    // The last bar of the day takes half an hour: 22:00 in Paris is the close in New York.
    let evening = at("2025-11-13 22:00").unwrap();
    assert_eq!(evening, "1154.59 2025-11-13T21:00:00Z Hour split");
    let close = at("2025-11-13").unwrap();
    assert_eq!(close, "1154.23 2025-11-13 close split");
    // Units of the day of the split are new ones, even before the exchange opens.
    let split = at("2025-11-17 10:00").unwrap();
    assert_eq!(split, "111.2605 2025-11-14T21:00:00Z Hour");
    assert_eq!(at("2025-11-17").unwrap(), "110.29 2025-11-17 close");
}

/// On 2024-06-07, the share closed at 1208.88 dollars.
#[test]
fn old_prices_are_daily_closes() {
    let (client, fake) = yahoo(&[("1d", OLD_DAYS)]);
    let at = |moment: &str| ask(&client, Source::Yahoo, "NVDA", moment).map(text);
    assert_eq!(at("2024-06-07").unwrap(), "1208.88 2024-06-07 close split");
    assert_eq!(at("2024-06-09").unwrap(), "1208.88 2024-06-07 close split");
    assert_eq!(at("2024-06-10").unwrap(), "121.79 2024-06-10 close");
    // During the day, its close is still unknown.
    let during = at("2024-06-07 21:00").unwrap();
    assert_eq!(during, "1209.98 2024-06-06 close split");
    // The session in the answer is short, so it does not tell when this day ended.
    assert_eq!(at("2024-06-07 23:00").unwrap(), during);
    assert_eq!(asked(&fake), [0, 0, 0, 5]);

    // With a normal one, it is known a few minutes after 16:00 in New York.
    let normal = OLD_DAYS.replace("\"end\":1798135200", "\"end\":1798146000");
    let (client, _fake) = answering(move |_| ok(normal.clone()));
    let at = |moment: &str| ask(&client, Source::Yahoo, "NVDA", moment).map(text);
    assert_eq!(at("2024-06-07 22:14").unwrap(), during);
    let after = at("2024-06-07 22:15").unwrap();
    assert_eq!(after, "1208.88 2024-06-07 close split");
}

#[test]
fn a_split_in_the_future_is_not_undone_and_a_merge_is() {
    let of = |date: &str, numerator: u32, denominator: u32| {
        let time: Timestamp = format!("{date}T14:30:00Z").parse().unwrap();
        let split = format!(
            r#""date":{},"numerator":{numerator},"denominator":{denominator}"#,
            time.as_second()
        );
        let answer = OLD_DAYS.replace(
            r#""date":1718026200,"numerator":10.0,"denominator":1.0"#,
            &split,
        );
        let (client, _fake) = answering(move |_| ok(answer.clone()));
        text(ask(&client, Source::Yahoo, "NVDA", "2024-06-05").unwrap())
    };
    assert_eq!(of("2026-12-28", 10, 1), "122.44 2024-06-05 close");
    assert_eq!(of("2024-06-06", 1, 20), "6.122 2024-06-05 close split");
    // 122.44 * 2 / 3, exact until the last digit.
    let third = of("2024-06-06", 2, 3);
    assert!(third.starts_with("81.62666666666666666666666"), "{third}");
}

#[test]
fn failures_stop_or_fall_back() {
    let asking = |code| {
        let (client, fake) = answering(move |path| {
            if path.contains("interval=1d&") {
                ok(ETF_DAYS)
            } else {
                status(code)
            }
        });
        let found = ask(&client, Source::Yahoo, "IWDA.AS", "2026-12-23 12:00");
        assert_eq!(text(found.unwrap()), "130.27 2026-12-22 close", "{code}");
        (client, asked(&fake))
    };
    assert_eq!(asking(422).1, [1, 1, 1, 1]);
    assert_eq!(asking(503).1, [1, 0, 0, 1]);
    // A source that asks to wait is not asked again.
    let (client, requests) = asking(429);
    assert_eq!(requests, [1, 0, 0, 1]);
    let again = ask(&client, Source::Yahoo, "IWDA.AS", "2026-12-23 12:00");
    assert_eq!(again, Err(Error::Throttled));

    let ask_only = |answer: fn() -> Answer| {
        let (client, _fake) = answering(move |_| answer());
        ask(&client, Source::Yahoo, "IWDA.AS", "2026-12-23 12:00")
    };
    assert_eq!(ask_only(|| status(404)), Err(Error::NotFound));
    let pence = || ok(ETF_DAYS.replace("\"EUR\"", "\"GBp\""));
    let currency = Error::Currency("GBp".to_owned());
    assert_eq!(ask_only(pence), Err(currency));
    let endless = || ok(ETF_DAYS.replace("\"end\":1798129800", "\"end\":9999999999999999"));
    assert_eq!(ask_only(endless), Err(Error::Unexpected));
    // Longer intervals than those asked for would give prices from after the moment.
    assert_eq!(
        ask_only(|| ok(ETF_DAYS)).map(text).unwrap(),
        "130.27 2026-12-22 close"
    );
    let (client, fake) = answering(|_| ok(ETF_DAYS));
    let future = ask(&client, Source::Yahoo, "IWDA.AS", "2026-12-28");
    assert_eq!(future, Err(Error::Future));
    assert!(fake.requests().is_empty());
}

#[test]
fn coins_have_a_price_every_hour_for_one_year() {
    let (client, fake) = answering(|path| {
        ok(if path.contains("/simple/price") {
            r#"{"ethereum":{"eur":1492.35,"last_updated_at":1798401839}}"#
        } else if path.contains("from=1798") {
            r#"{"prices":[[1798394700000,10],[1798395000000,11],[1798395300000,12]]}"#
        } else {
            COIN
        })
    });
    let at = |moment: &str| ask(&client, Source::CoinGecko, "ethereum", moment).map(text);
    let hour = at("2026-11-25 11:30").unwrap();
    assert_eq!(hour, "1501.342395 2026-11-25T10:00:00Z Hour");
    let exact = at("2026-11-25 12:00").unwrap();
    assert_eq!(exact, "1504.733749 2026-11-25T11:00:00Z Hour");
    let recent = at("2026-12-27 19:13").unwrap();
    assert_eq!(recent, "11 2026-12-27T18:10:00Z FiveMinutes");
    let close = at("2026-11-25").unwrap();
    assert_eq!(close, "1496.713502 2026-11-25 close");
    let latest = at("2026-12-27").unwrap();
    assert_eq!(latest, "1492.35 2026-12-27T20:03:59Z Latest");
    assert_eq!(at("2025-12-27 20:00"), Err(Error::TooOld));
    assert_eq!(at("2020-01-01"), Err(Error::TooOld));
    let sent = fake.requests();
    assert_eq!(sent.len(), 5);
    let expected = "GET /api/v3/coins/ethereum/market_chart/range?vs_currency=eur\
                    &from=1795581000&to=1795602600&precision=full HTTP/1.1\r\n";
    assert!(sent[0].starts_with(expected), "{}", sent[0]);
}
