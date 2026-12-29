//! The client against a server on this computer. The files are answers of the real services.
#![cfg(test)]

mod fake;
mod mood;
mod quote;

use std::time::{Duration, Instant};

use fake::{Answer, Fake, ok, status};
use jiff::{Timestamp, civil::Date};
use portfolio_core::{
    PriceHistory, PriceRequest, Store,
    domain::{
        Account, AccountId, Amount, Asset, AssetId, AssetKind, Currency, Listing, Name, Quantity,
        Source, Split, Transaction, TransactionId, TransactionKind,
    },
};
use portfolio_market::{Client, Error, Found};

const SPLIT: &str = include_str!("answers/yahoo-split.json");
const RATES: &str = include_str!("answers/yahoo-rates.json");

fn client(yahoo: &Fake, coingecko: &Fake) -> Client {
    Client::with_servers(&yahoo.address, &coingecko.address, Duration::from_secs(5))
}

/// A client whose sources both give these answers.
fn answering(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> (Client, Fake) {
    let fake = Fake::new(answer);
    (client(&fake, &fake), fake)
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// Asks for the prices of an asset without transactions, so from ten days before today.
fn request(source: Source, symbol: &str, currency: Currency, today: &str) -> PriceRequest {
    request_since(today, source, symbol, currency, today)
}

/// Asks from ten days before a purchase.
fn request_since(
    bought: &str,
    source: Source,
    symbol: &str,
    currency: Currency,
    today: &str,
) -> PriceRequest {
    let mut store = Store::open_in_memory(Box::new(|| Timestamp::UNIX_EPOCH)).unwrap();
    let asset = Asset {
        id: AssetId::random(),
        name: Name::new("Asset").unwrap(),
        symbol: None,
        kind: AssetKind::Other,
        currency,
    };
    store.add_asset(&asset).unwrap();
    let account = Account {
        id: AccountId::random(),
        name: Name::new("Account").unwrap(),
        currency,
    };
    store.add_account(&account).unwrap();
    let purchase = Transaction {
        id: TransactionId::random(),
        account: account.id,
        asset: asset.id,
        kind: TransactionKind::Buy,
        date: date(bought),
        time: None,
        quantity: Quantity::new(1.into()).unwrap(),
        unit_price: Amount::new(1.into()).unwrap(),
        price_currency: currency,
        fee: Amount::new(0.into()).unwrap(),
        fee_currency: currency,
        note: None,
    };
    store.add_transaction(&purchase).unwrap();
    let symbol = Name::new(symbol).unwrap();
    store
        .link_asset(asset.id, &Listing { source, symbol })
        .unwrap();
    store.price_request(asset.id, date(today)).unwrap().unwrap()
}

fn share() -> PriceRequest {
    request(Source::Yahoo, "NVDA", Currency::Usd, "2024-06-14")
}

fn closes(history: &PriceHistory) -> Vec<String> {
    let closes = history.closes.iter();
    closes
        .map(|(day, price)| format!("{day} {}", price.get()))
        .collect()
}

/// A daily chart of `TEST` in euros, with this time zone, times, and closes.
fn chart(zone: &str, times: &str, closes: &str, meta: &str) -> String {
    format!(
        r#"{{"chart":{{"result":[{{"meta":{{"currency":"EUR","symbol":"TEST",
        "exchangeTimezoneName":"{zone}","dataGranularity":"1d"{meta}}},"timestamp":[{times}],
        "indicators":{{"quote":[{{"close":[{closes}]}}]}}}}],"error":null}}}}"#
    )
}

fn prices_of(answer: String) -> Result<Vec<String>, Error> {
    let (client, _fake) = answering(move |_| ok(answer.clone()));
    let request = request(Source::Yahoo, "TEST", Currency::Eur, "2026-07-10");
    client.prices(&request).map(|history| closes(&history))
}

#[test]
fn reads_prices_and_splits_of_yahoo() {
    let (client, fake) = answering(|_| ok(SPLIT));
    let request = share();
    let history = client.prices(&request).unwrap();
    // The answer says 116.43699645996094, 122.44000244140625...
    let expected = [
        "2024-06-04 116.437",
        "2024-06-05 122.44",
        "2024-06-06 120.998",
    ];
    assert_eq!(closes(&history)[..3], expected);
    assert_eq!(history.closes.len(), 9);
    let split = Split {
        asset: request.asset,
        date: date("2024-06-10"),
        numerator: 10.try_into().unwrap(),
        denominator: 1.try_into().unwrap(),
    };
    assert_eq!(history.splits, [split]);

    // Nothing but the symbol and the dates leaves the device.
    let expected = format!(
        "GET /v8/finance/chart/NVDA?period1=1717372800&period2=1718496000&interval=1d\
         &events=div%2Csplit HTTP/1.1\r\naccept-encoding: gzip\r\n\
         user-agent: Mozilla/5.0 (compatible)\r\naccept: */*\r\nhost: {}\r\n\r\n",
        fake.address.trim_start_matches("http://")
    );
    assert_eq!(fake.requests(), [expected]);
}

/// The first answer covers a split of 10 for 1 on 2024-06-10. NVIDIA paid 0.04 dollars
/// for one share in March 2024, which is 0.004 for each share of today, and then 0.01.
#[test]
fn reads_dividends_of_yahoo_adjusted_like_the_prices() {
    for (answer, symbol, currency, bought, today, expected) in [
        (
            include_str!("answers/yahoo-dividends-split.json"),
            "NVDA",
            Currency::Usd,
            "2024-03-01",
            "2024-06-30",
            [("2024-03-05", "0.004"), ("2024-06-11", "0.01")],
        ),
        // The day begins in Paris two hours earlier than in UTC.
        (
            include_str!("answers/yahoo-dividends-euro.json"),
            "MC.PA",
            Currency::Eur,
            "2024-04-12",
            "2024-12-31",
            [("2024-04-23", "7.5"), ("2024-12-02", "5.5")],
        ),
    ] {
        let (client, _fake) = answering(move |_| ok(answer));
        let since = request_since(bought, Source::Yahoo, symbol, currency, today);
        let history = client.prices(&since).unwrap();
        let dividends = history.dividends.iter();
        let dividends: Vec<_> = dividends
            .map(|(day, amount)| (day.to_string(), amount.get().to_string()))
            .collect();
        let expected = expected.map(|(day, amount)| (day.to_owned(), amount.to_owned()));
        assert_eq!(dividends, expected);
        // Those from before the days asked for are left out, like the prices.
        let last = request(Source::Yahoo, symbol, currency, today);
        assert!(client.prices(&last).unwrap().dividends.is_empty());
    }
}

#[test]
fn dividends_of_one_day_are_added_and_odd_ones_left_out() {
    let dividends_of = |events: &str| {
        let answer = chart("UTC", "1783296000", "1.5", "").replace(
            "\"indicators\"",
            &format!("\"events\":{{\"dividends\":{events}}},\"indicators\""),
        );
        let (client, _fake) = answering(move |_| ok(answer.clone()));
        let request = request(Source::Yahoo, "TEST", Currency::Eur, "2026-07-10");
        let history = client.prices(&request).unwrap();
        assert_eq!(closes(&history), ["2026-07-06 1.5"]);
        let dividends = history.dividends.into_iter();
        let row = |(day, amount): (Date, Amount)| format!("{day} {}", amount.get());
        dividends.map(row).collect::<Vec<_>>()
    };
    let two = r#"{"a":{"date":1783296000,"amount":0.25},"b":{"date":1783299600,"amount":0.1},
                  "c":{"date":1783382400,"amount":0}}"#;
    assert_eq!(dividends_of(two), ["2026-07-06 0.35"]);
    assert_eq!(dividends_of("{}"), [] as [String; 0]);
    for bad in [
        r#"{"date":1783296000,"amount":-0.25}"#,
        r#"{"date":1783296000,"amount":1e30}"#,
        r#"{"date":1783296000,"amount":null}"#,
        r#"{"date":1783296000}"#,
        r#"{"date":"2026-07-06","amount":1}"#,
        r#"{"date":9e18,"amount":1}"#,
        r#"{"date":9000000000000000000,"amount":1}"#,
        "null",
    ] {
        let events = format!(r#"{{"a":{bad},"b":{{"date":1783382400,"amount":0.1}}}}"#);
        assert_eq!(dividends_of(&events), ["2026-07-07 0.1"], "{bad}");
    }
    for none in ["null", "[]", "1"] {
        assert_eq!(dividends_of(none), [] as [String; 0]);
    }
}

#[test]
fn reads_exchange_rates() {
    let (client, _fake) = answering(|path| {
        assert!(path.starts_with("/v8/finance/chart/EURUSD%3DX?"), "{path}");
        ok(RATES)
    });
    let rates = client
        .rates(date("2026-12-17"), date("2026-12-27"))
        .unwrap();
    assert_eq!(rates.len(), 7);
    let rate = |day: &str| rates[&date(day)].get().to_string();
    assert_eq!(rate("2026-12-17"), "1.0671675");
    // The close of the last day is null: the last known rate of that day stands in.
    assert_eq!(rate("2026-12-25"), "1.0704");
}

#[test]
fn days_are_those_of_the_exchange() {
    let day = |zone: &str, time: &str| {
        let second = time.parse::<Timestamp>().unwrap().as_second().to_string();
        prices_of(chart(zone, &second, "1.5", "")).unwrap()
    };
    // Midnight in London in summer is still the day before in UTC.
    let london = day("Europe/London", "2026-07-05T23:00:00Z");
    assert_eq!(london, ["2026-07-06 1.5"]);
    assert_eq!(day("Asia/Tokyo", "2026-07-06T00:00:00Z"), london);
    assert_eq!(day("Asia/Tokyo", "2026-07-05T15:00:00Z"), london);
    assert_eq!(day("America/New_York", "2026-07-07T03:59:59Z"), london);
    let next = day("America/New_York", "2026-07-07T04:00:00Z");
    assert_eq!(next, ["2026-07-07 1.5"]);
}

#[test]
fn days_without_a_price_are_left_out() {
    // 2026-07-06 to 2026-07-09, then a day long before the one asked for.
    let times = "1783296000,1783382400,1783468800,1783555200,1700000000";
    let answer = chart("UTC", times, "10,null,0,12.5,9", "");
    assert_eq!(
        prices_of(answer).unwrap(),
        ["2026-07-06 10", "2026-07-09 12.5"]
    );
    let nothing = chart("UTC", "", "", "").replace(r#""timestamp":[],"#, "");
    let nothing = nothing.replace(r#""close":[]"#, "");
    assert_eq!(prices_of(nothing), Err(Error::NoPrices));
}

#[test]
fn unexpected_answers_are_refused() {
    let good = chart("UTC", "1783296000", "10", "");
    prices_of(good.clone()).unwrap();
    for (part, bad) in [
        ("[10]", "[NaN]"),
        ("[10]", "[-10]"),
        ("[10]", "[1e40]"),
        ("[10]", "[10,11]"),
        ("[1783296000]", "[99999999999999]"),
        ("\"TEST\"", "\"OTHER\""),
        ("\"1d\"", "\"1wk\""),
        ("\"UTC\"", "\"Mars/Olympus\""),
        ("\"EUR\"", "null"),
        ("\"quote\":[", "\"quote\":[],\"x\":["),
        ("\"result\":[", "\"result\":null,\"x\":["),
        ("{\"chart\"", "<html>"),
    ] {
        assert!(good.contains(part), "{part}");
        let answer = prices_of(good.replace(part, bad));
        assert_eq!(answer, Err(Error::Unexpected), "{bad}");
    }
    let pence = prices_of(good.replace("EUR", "GBp"));
    assert_eq!(pence, Err(Error::Currency("GBp".to_owned())));
    for bad in ["0.0", "-10.0", "1e30", "1e-30"] {
        let split = SPLIT.replace("\"numerator\":10.0", &format!("\"numerator\":{bad}"));
        let (client, _fake) = answering(move |_| ok(split.clone()));
        assert_eq!(client.prices(&share()), Err(Error::Unexpected), "{bad}");
    }
}

#[test]
fn failures_are_told_apart() {
    let codes = [
        (400, Error::Unexpected),
        (403, Error::Unexpected),
        (404, Error::NotFound),
        (429, Error::Throttled),
        (500, Error::Unavailable),
        (503, Error::Unavailable),
    ];
    for (code, error) in codes {
        let (client, _fake) = answering(move |_| status(code));
        assert_eq!(client.prices(&share()), Err(error), "{code}");
    }
    let nowhere = "http://127.0.0.1:9";
    let client = Client::with_servers(nowhere, nowhere, Duration::from_secs(5));
    assert_eq!(client.prices(&share()), Err(Error::Offline));
}

#[test]
fn redirects_are_not_followed() {
    let other = Fake::new(|_| ok(SPLIT));
    let location = format!("Location: {}/v8", other.address);
    for code in [301, 302, 307] {
        let location = location.clone();
        let (client, _fake) = answering(move |_| Answer {
            header: location.clone(),
            ..status(code)
        });
        assert_eq!(client.prices(&share()), Err(Error::Unexpected));
    }
    assert!(other.requests().is_empty());
}

#[test]
fn a_throttled_source_is_left_alone() {
    let yahoo = Fake::new(|_| Answer {
        header: "Retry-After: 1".to_owned(),
        ..status(429)
    });
    let coingecko = Fake::new(|_| ok(include_str!("answers/coingecko-search.json")));
    let client = client(&yahoo, &coingecko);
    for _ in 0..3 {
        assert_eq!(client.prices(&share()), Err(Error::Throttled));
    }
    assert_eq!(yahoo.requests().len(), 1);
    client.search(Source::CoinGecko, "bitcoin").unwrap();
    std::thread::sleep(Duration::from_millis(1050));
    assert_eq!(client.prices(&share()), Err(Error::Throttled));
    assert_eq!(yahoo.requests().len(), 2);
}

#[test]
fn large_and_slow_answers_are_cut_short() {
    let (client, _fake) = answering(|_| ok(vec![b' '; 9 << 20]));
    assert_eq!(client.prices(&share()), Err(Error::Unexpected));

    let slow = Fake::new(|_| Answer {
        delay: Duration::from_secs(30),
        ..ok(SPLIT)
    });
    let client = Client::with_servers(&slow.address, &slow.address, Duration::from_millis(300));
    let start = Instant::now();
    assert_eq!(client.prices(&share()), Err(Error::Offline));
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// Ticker, exchange and currency.
fn listed(found: &[Found]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    let found = found.iter();
    found
        .map(|f| (&*f.ticker, f.exchange.as_deref(), f.currency.as_deref()))
        .collect()
}

#[test]
fn an_isin_finds_every_exchange() {
    let (client, fake) = answering(|path| match path {
        _ if path.contains("q=IE00B4L5Y983&") => ok(include_str!("answers/yahoo-isin.json")),
        _ if path.contains("q=iShares%20Core") => ok(include_str!("answers/yahoo-name.json")),
        _ if path.contains("/spark?") => ok(include_str!("answers/yahoo-currencies.json")),
        _ => status(404),
    });
    let found = client.search(Source::Yahoo, "IE00B4L5Y983").unwrap();
    let rows = listed(&found);
    assert_eq!(rows[0], ("IWDA.L", Some("London"), None));
    assert_eq!(rows[1], ("IWDA.AS", Some("Amsterdam"), Some("EUR")));
    assert_eq!(rows.len(), 6);
    assert_eq!(found[1].kind, AssetKind::Etf);
    assert_eq!(found[1].name, "iShares Core MSCI World UCITS ETF USD (Acc)");
    assert_eq!(fake.requests().len(), 3);
}

/// Stuttgart gives its current price and nothing else, unlike Milan. The search tells it without
/// another request.
#[test]
fn a_listing_without_history_is_told_from_the_others() {
    let (client, fake) = answering(|path| match path {
        _ if path.contains("/spark?") => ok(include_str!("answers/yahoo-no-history-spark.json")),
        _ if path.contains("/finance/search?") => {
            ok(include_str!("answers/yahoo-no-history-search.json"))
        }
        _ if path.contains(".SG?") => ok(include_str!("answers/yahoo-no-history.json")),
        _ => ok(include_str!("answers/yahoo-with-history.json")),
    });
    let found = client.search(Source::Yahoo, "gold 3x").unwrap();
    let found: Vec<_> = found.iter().map(|f| (&*f.ticker, f.only_current)).collect();
    assert_eq!(found, [("3GOL.MI", false), ("IE00B8HGT870.SG", true)]);
    assert_eq!(fake.requests().len(), 2);

    let prices = |symbol| {
        let wanted = request(Source::Yahoo, symbol, Currency::Eur, "2026-12-28");
        client.prices(&wanted).unwrap()
    };
    let only = prices("IE00B8HGT870.SG");
    let name = "WisdomTree Gold 3x Daily Levera";
    assert_eq!(only.only_current.as_deref(), Some(name));
    let closes: Vec<_> = only.closes.into_keys().collect();
    assert_eq!(closes, [date("2026-12-28")]);
    let whole = prices("3GOL.MI");
    assert!(whole.closes.len() > 1);
    assert_eq!(whole.only_current, None);
}

/// Listed today: there is a first day, so more will come. Neither does an answer without the first
/// day say that there is none.
#[test]
fn a_new_listing_has_a_history_that_starts() {
    for first_day in [r#","firstTradeDate":1735205400"#, ""] {
        let (client, _fake) = answering(move |_| {
            ok(format!(
                r#"{{"chart":{{"result":[{{"meta":{{"currency":"EUR","symbol":"NEW",
                "exchangeTimezoneName":"UTC","dataGranularity":"1d","regularMarketPrice":5,
                "regularMarketTime":1735205400{first_day}}},
                "indicators":{{"quote":[{{}}]}}}}],"error":null}}}}"#
            ))
        });
        let wanted = request(Source::Yahoo, "NEW", Currency::Eur, "2024-12-26");
        let history = client.prices(&wanted).unwrap();
        assert_eq!((history.closes.len(), history.only_current), (1, None));
    }
}

#[test]
fn coins_are_found_in_both_currencies() {
    let (client, _fake) = answering(|path| match path {
        _ if path.contains("/spark?") => ok(include_str!("answers/yahoo-currencies.json")),
        _ if path.contains("/finance/search?") => ok(include_str!("answers/yahoo-coins.json")),
        _ => ok(include_str!("answers/coingecko-search.json")),
    });
    // Futures are left out, and a coin in euros that does not exist too.
    let found = client.search(Source::Yahoo, "bitcoin").unwrap();
    let tickers: Vec<_> = found.iter().map(|found| &found.ticker).collect();
    let expected = ["BTC-USD", "BTC-EUR", "BTCC-B.TO", "BTCC-U.TO", "BCH-USD"];
    assert_eq!(tickers, expected);
    assert_eq!(found[1].name, "Bitcoin EUR");

    let found = client.search(Source::CoinGecko, "bitcoin").unwrap();
    assert_eq!(found.len(), 10);
    assert_eq!(listed(&found)[1], ("BTC", None, Some("USD")));
    assert_eq!(found[1].listing.symbol.as_str(), "bitcoin");
}

#[test]
fn texts_of_a_source_cannot_disturb_the_interface() {
    let long = "x".repeat(5000);
    let (client, _fake) = answering(move |path| {
        ok(if path.contains("/spark?") {
            r#"{"spark":{"result":[{"symbol":"A.PA","response":[{"meta":{"currency":"EUR"}}]}]}}"#
                .to_owned()
        } else {
            let quote = format!(
                r#"{{"symbol":"A.PA","quoteType":"ETF","longname":"\u202eFund\n{long}","exchDisp":"{long}"}}"#
            );
            let bad = r#"{"symbol":"B\u202e.PA","quoteType":"ETF"}"#;
            format!(r#"{{"quotes":[{quote},{bad}]}}"#)
        })
    });
    let found = client.search(Source::Yahoo, "fund").unwrap();
    assert_eq!(listed(&found), [("A.PA", None, Some("EUR"))]);
    assert!(found[0].name.starts_with("Fund xxx") && found[0].name.len() <= 120);

    let endless = chart("UTC", "1783296000", "10", "").replace("EUR", &"E".repeat(5000));
    assert_eq!(prices_of(endless), Err(Error::Unexpected));
}

#[test]
fn reads_prices_of_coingecko() {
    let (client, fake) = answering(|path| {
        ok(if path.contains("/simple/price") {
            r#"{"ethereum":{"eur":1492.35,"last_updated_at":1798387599},"gone":{}}"#
        } else {
            include_str!("answers/coingecko-chart.json")
        })
    });
    let coin = |id: &str| request(Source::CoinGecko, id, Currency::Eur, "2026-12-27");
    let history = client.prices(&coin("ethereum")).unwrap();
    // The price at midnight is the close of the day before; the last one is from today.
    let expected = [
        "2026-12-22 1444.768599",
        "2026-12-23 1428.27011",
        "2026-12-24 1457.158609",
        "2026-12-25 1479.683786",
        "2026-12-26 1474.231475",
        "2026-12-27 1493.167482",
    ];
    assert_eq!(closes(&history), expected);
    let requests = [coin("ethereum"), coin("gone"), share()];
    let current = client.current_coins(&requests).unwrap();
    assert_eq!(current.len(), 1);
    let (day, price) = current[&requests[0].asset];
    assert_eq!(
        (day, price.get().to_string()),
        (date("2026-12-27"), "1492.35".to_owned())
    );
    assert_eq!(client.check(&requests[0].listing, Currency::Eur), Ok(()));
    let unknown = client.check(&requests[1].listing, Currency::Eur);
    assert_eq!(unknown, Err(Error::NotFound));
    let sent = fake.requests();
    assert!(
        sent[0].starts_with("GET /api/v3/coins/ethereum/market_chart?vs_currency=eur&days=11&")
    );
    assert!(sent.len() == 4 && sent[1].contains("%2C"));
}
