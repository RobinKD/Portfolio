//! Mood of the markets, from a server on this computer. Today is 2025-03-31.

use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

use portfolio_core::domain::{Currency, Source};
use serde_json::{Value, json};

use crate::{
    common::{App, Window},
    fake::{Fake, ok, status},
    update::{chart, linked},
};

fn mood(app: &Window, ask: &str) -> Value {
    app.ok("stock_mood", json!({ "ask": ask }))
}

/// Closes of 10, 12, 14, 16 and 15, from 2025-03-24 to 2025-03-28.
fn week() -> String {
    r#"{"chart":{"result":[{"meta":{"currency":"USD","symbol":"^VIX",
        "exchangeTimezoneName":"UTC","dataGranularity":"1d","regularMarketTime":1743192000,
        "currentTradingPeriod":{"regular":{"start":1743163200,"end":1743192000}}},
        "timestamp":[1742817600,1742904000,1742990400,1743076800,1743163200],
        "indicators":{"quote":[{"close":[10,12,14,16,15]}]}}],"error":null}}"#
        .to_owned()
}

/// A source that gives this status, and the number of requests about the VIX.
fn source(code: &Arc<AtomicU16>) -> Fake {
    let code = Arc::clone(code);
    Fake::new(move |path| match code.load(Ordering::Relaxed) {
        _ if path.contains("/SHR?") => chart("SHR", "EUR"),
        200 => ok(week()),
        code => status(code),
    })
}

fn coins(app: &Window, ask: &str) -> Value {
    app.ok("coin_mood", json!({ "ask": ask }))
}

fn asked(fake: &Fake) -> usize {
    let requests = fake.requests();
    requests.iter().filter(|text| text.contains("VIX")).count()
}

#[test]
fn two_openings_make_one_request() {
    let fake = source(&Arc::new(200.into()));
    let app = linked(&[], &fake);
    let found = json!({
        "mood": { "date": "2025-03-28", "close": "15", "others": 4, "higherThan": "75" },
        "failure": null,
    });
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let window = app.window.clone();
            scope.spawn(|| {
                let window = window;
                assert_eq!(mood(&window, "when_due"), found);
            });
        }
    });
    assert_eq!(asked(&fake), 1);
    assert_eq!(mood(&app.window, "never"), found);
    assert_eq!(asked(&fake), 1);
    assert_eq!(mood(&app.window, "now"), found);
    assert_eq!(asked(&fake), 2);
}

/// The interface calls nothing while it is off, and only allows this without automatic updates.
#[test]
fn nothing_is_asked_unless_allowed() {
    let fake = source(&Arc::new(200.into()));
    let app = linked(&[(Source::Yahoo, "SHR", Currency::Eur)], &fake);
    for step in app
        .window
        .ok("update_steps", json!({ "currency": "EUR" }))
        .as_array()
        .unwrap()
    {
        let step = json!({ "step": step, "currency": "EUR" });
        app.window.ok("run_update_step", step);
    }
    assert!(!fake.requests().is_empty());
    let nothing = json!({ "mood": null, "failure": null });
    assert_eq!(mood(&app.window, "never"), nothing);
    assert_eq!(coins(&app.window, "never"), nothing);
    let requests = fake.requests();
    assert!(!requests.iter().any(|text| text.contains("/global")));
    assert_eq!(asked(&fake), 0);
}

#[test]
fn a_failing_source_does_not_hide_the_other() {
    let fake = Fake::new(|path| match path {
        "/api/v3/global" => ok(r#"{"data":{"updated_at":1743422400,
            "fear_and_greed_index":{"value":18,"sentiment":"extreme_fear"}}}"#),
        _ => status(503),
    });
    let app = linked(&[], &fake);
    let failure = json!({ "code": "source_unavailable" });
    assert_eq!(mood(&app.window, "when_due")["failure"], failure);
    let found = json!({ "time": "2025-03-31T12:00:00Z", "value": 18, "sentiment": "extreme_fear" });
    let found = json!({ "mood": found, "failure": null });
    assert_eq!(coins(&app.window, "when_due"), found);
    assert_eq!(coins(&app.window, "when_due"), found);
    assert_eq!(fake.requests().len(), 2);
}

/// The page names no address.
#[test]
fn the_link_opens_one_page_in_the_browser() {
    let app = App::in_memory();
    app.window.ok(
        "open_fear_and_greed",
        json!({ "address": "https://example.com" }),
    );
    let page = "https://edition.cnn.com/markets/fear-and-greed";
    assert_eq!(*app.opened.lock().unwrap(), [page]);
}

#[test]
fn a_failure_keeps_the_last_value_and_waits_too() {
    let code = Arc::new(AtomicU16::new(503));
    let fake = source(&code);
    let app = linked(&[], &fake);
    let failure = json!({ "code": "source_unavailable" });
    let nothing = json!({ "mood": null, "failure": failure });
    assert_eq!(mood(&app.window, "when_due"), nothing);
    assert_eq!(mood(&app.window, "when_due"), nothing);
    assert_eq!(asked(&fake), 1);

    code.store(200, Ordering::Relaxed);
    let found = mood(&app.window, "now");
    assert_eq!(found["failure"], Value::Null);
    // Not about an asset of the user.
    code.store(404, Ordering::Relaxed);
    let kept = mood(&app.window, "now");
    assert_eq!(kept["mood"], found["mood"]);
    assert_eq!(kept["failure"], json!({ "code": "source_changed" }));

    let offline = App::in_memory();
    let answer = mood(&offline.window, "when_due");
    let failure = json!({ "code": "offline" });
    assert_eq!(answer, json!({ "mood": null, "failure": failure }));
}

/// Its server cannot be reached: a request would give a failure.
#[test]
fn the_demo_has_an_example_without_any_request() {
    for ask in ["never", "when_due", "now"] {
        let answer = mood(&App::demo().window, ask);
        assert_eq!(answer["failure"], Value::Null);
        assert_eq!(answer["mood"]["date"], "2025-03-30");
        assert_eq!(answer["mood"]["others"], 249);
        let answer = coins(&App::demo().window, ask);
        assert_eq!(answer["mood"]["value"], 62);
        assert_eq!(answer["failure"], Value::Null);
    }
}
