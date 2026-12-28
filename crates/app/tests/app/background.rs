//! Checks of the alerts without a window, with prices from a server on this computer. Today is
//! 2025-03-31.

use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use portfolio_app::{
    Language, Notices,
    background::{Checked, Settings, check},
};
use portfolio_core::{
    Store,
    domain::{
        Account, AccountId, Alert, AlertId, AlertRule, Amount, Asset, AssetId, AssetKind, Currency,
        Listing, Name, Origin, PricePoint, PriceThreshold, Quantity, Side, Source, Sum,
        Transaction, TransactionId, TransactionKind,
    },
};
use portfolio_market::Client;
use rusqlite::Connection;
use rust_decimal::Decimal;
use serde_json::json;
use tempfile::TempDir;

use crate::{
    common::{App, now},
    fake::{Answer, Fake, ok, status},
};

const LIMIT: Duration = Duration::from_secs(30);

/// Closes of 2025-03-28 and today, at noon in UTC.
pub fn chart(symbol: &str, currency: &str, close: &str) -> Answer {
    ok(format!(
        r#"{{"chart":{{"result":[{{"meta":{{"currency":"{currency}","symbol":"{symbol}",
        "exchangeTimezoneName":"UTC","dataGranularity":"1d"}},
        "timestamp":[1743163200,1743422400],
        "indicators":{{"quote":[{{"close":[{close},{close}]}}]}}}}],"error":null}}}}"#
    ))
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

/// A portfolio in a folder, as the application left it.
pub struct Data {
    folder: TempDir,
    pub store: Store,
    account: Account,
}

impl Data {
    /// Checks are on, and there is no alert yet.
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("portfolio.db");
        let mut store = Store::open(path, Box::new(Timestamp::now)).unwrap();
        let account = Account {
            id: AccountId::random(),
            name: Name::new("Broker").unwrap(),
            currency: Currency::Eur,
        };
        store.add_account(&account).unwrap();
        let data = Self {
            folder,
            store,
            account,
        };
        data.settings(true);
        data
    }

    pub fn settings(&self, on: bool) {
        let language = Language::Fr;
        Settings { on, language }.save(self.path()).unwrap();
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    /// An asset at 100, linked to a listing with its name.
    pub fn asset(&mut self, name: &str, source: Source, currency: Currency) -> AssetId {
        let name = Name::new(name).unwrap();
        let asset = Asset {
            id: AssetId::random(),
            name: name.clone(),
            symbol: None,
            kind: AssetKind::Other,
            currency,
        };
        self.store.add_asset(&asset).unwrap();
        let listing = Listing {
            source,
            symbol: name,
        };
        self.store.link_asset(asset.id, &listing).unwrap();
        let price = PricePoint {
            asset: asset.id,
            date: "2025-03-27".parse().unwrap(),
            price: Amount::new(dec("100")).unwrap(),
            origin: Origin::Manual,
        };
        self.store.set_price(&price).unwrap();
        asset.id
    }

    fn buy(&mut self, asset: AssetId, currency: Currency) {
        let purchase = Transaction {
            id: TransactionId::random(),
            account: self.account.id,
            asset,
            kind: TransactionKind::Buy,
            date: "2025-03-27".parse().unwrap(),
            time: None,
            quantity: Quantity::new(dec("1")).unwrap(),
            unit_price: Amount::new(dec("100")).unwrap(),
            price_currency: currency,
            fee: Amount::new(dec("0")).unwrap(),
            fee_currency: currency,
            note: None,
        };
        self.store.add_transaction(&purchase).unwrap();
    }

    fn alert(&mut self, rule: AlertRule) -> Alert {
        let alert = Alert {
            id: AlertId::random(),
            rule,
            paused: false,
            note: None,
        };
        self.store.add_alert(&alert).unwrap();
        alert
    }

    /// Above 120 euros, which the prices recorded so far do not reach.
    pub fn price_alert(&mut self, asset: AssetId) -> Alert {
        self.alert(AlertRule::Price {
            asset,
            side: Side::Above,
            threshold: PriceThreshold {
                price: Sum::new(dec("120")).unwrap(),
                currency: Currency::Eur,
                entered_on: "2025-03-27".parse().unwrap(),
            },
        })
    }

    fn value_alert(&mut self, amount: &str) {
        self.alert(AlertRule::Value {
            side: Side::Above,
            amount: Sum::new(dec(amount)).unwrap(),
            currency: Currency::Eur,
        });
    }

    /// As the application does each time it is open.
    pub fn arm(&mut self) {
        assert_eq!(self.store.check_alerts(now().date()).unwrap(), []);
    }

    fn check(&self, fake: &Fake) -> Checked {
        self.check_within(fake, LIMIT, &|| false)
    }

    fn check_within(&self, fake: &Fake, limit: Duration, is_stopped: &dyn Fn() -> bool) -> Checked {
        check(self.path(), &client(fake), now, limit, is_stopped)
    }

    fn prices(&self, asset: AssetId) -> usize {
        self.store.prices(asset).unwrap().len()
    }
}

pub fn client(fake: &Fake) -> Client {
    Client::with_servers(&fake.address, &fake.address, Duration::from_secs(5))
}

/// Titles and texts of what a check told.
fn told(checked: Checked) -> Vec<String> {
    let Checked::Done(Notices { alerts, .. }) = checked else {
        panic!("useless");
    };
    let told = alerts.into_iter();
    told.map(|notice| format!("{} / {}", notice.title, notice.text))
        .collect()
}

/// Paths of the requests, without their query.
fn asked(fake: &Fake) -> Vec<String> {
    let requests = fake.requests().into_iter();
    let mut asked: Vec<_> = requests
        .map(|request| request.split([' ', '?']).nth(1).unwrap().to_owned())
        .collect();
    asked.sort();
    asked
}

#[test]
fn only_what_the_alerts_look_at_is_asked_for() {
    let fake = Fake::new(|path| {
        if path.contains("/simple/price") {
            return ok(r#"{"wanted-coin":{"eur":1.5,"last_updated_at":1743422400}}"#);
        }
        if path.contains("/coins/") {
            return ok(r#"{"prices":[[1743206400000,130],[1743422400000,130]]}"#);
        }
        if path.contains("EURUSD") {
            return chart("EURUSD=X", "USD", "0.5");
        }
        chart("SHARE", "EUR", "130")
    });
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    let coin = data.asset("wanted-coin", Source::CoinGecko, Currency::Eur);
    for (name, source) in [("OTHER", Source::Yahoo), ("other-coin", Source::CoinGecko)] {
        let other = data.asset(name, source, Currency::Eur);
        // Following it is not enough.
        data.store.watch_asset(other, true).unwrap();
    }
    data.price_alert(share);
    data.price_alert(coin);
    data.arm();
    let mut expected = [
        "SHARE : cours de 120,00\u{a0}€ ou plus / Atteinte : 130,00\u{a0}€",
        "wanted-coin : cours de 120,00\u{a0}€ ou plus / Atteinte : 130,00\u{a0}€",
    ];
    let mut found = told(data.check(&fake));
    found.sort();
    expected.sort_unstable();
    assert_eq!(found, expected);
    let asked = asked(&fake);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].contains("/coins/wanted-coin/"), "{asked:?}");
    assert!(asked[1].ends_with("/chart/SHARE"), "{asked:?}");
    assert_eq!(data.prices(share), 3);
}

#[test]
fn the_value_of_the_portfolio_needs_every_holding_and_the_rates() {
    let fake = Fake::new(|path| match path {
        _ if path.contains("EURUSD") => chart("EURUSD=X", "USD", "2"),
        _ if path.contains("/DOLLARS?") => chart("DOLLARS", "USD", "200"),
        _ => chart("EUROS", "EUR", "150"),
    });
    let mut data = Data::new();
    let euros = data.asset("EUROS", Source::Yahoo, Currency::Eur);
    let dollars = data.asset("DOLLARS", Source::Yahoo, Currency::Usd);
    data.asset("NOT-HELD", Source::Yahoo, Currency::Usd);
    data.buy(euros, Currency::Eur);
    data.value_alert("250");
    data.arm();
    assert_eq!(told(data.check(&fake)), [""; 0]);
    assert_eq!(asked(&fake).len(), 1);

    data.buy(dollars, Currency::Usd);
    let value = "Portefeuille d’une valeur de 250,00\u{a0}€ ou plus / Atteinte : 250,00\u{a0}€";
    assert_eq!(told(data.check(&fake)), [value]);
    let asked = asked(&fake);
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(!asked.iter().any(|path| path.contains("NOT-HELD")));
}

#[test]
fn nothing_is_asked_without_an_alert_or_with_the_checks_off() {
    let fake = Fake::new(|_| status(500));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    assert_eq!(data.check(&fake), Checked::Useless);
    let mut alert = data.price_alert(share);
    alert.paused = true;
    data.store.update_alert(&alert).unwrap();
    assert_eq!(data.check(&fake), Checked::Useless);
    alert.paused = false;
    data.store.update_alert(&alert).unwrap();
    data.settings(false);
    assert_eq!(data.check(&fake), Checked::Useless);
    for content in ["", "{}", r#"{"on":true,"language":"xx"}"#] {
        fs::write(data.path().join("background.json"), content).unwrap();
        assert_eq!(data.check(&fake), Checked::Useless);
    }
    fs::remove_file(data.path().join("background.json")).unwrap();
    assert_eq!(data.check(&fake), Checked::Useless);
    assert_eq!(asked(&fake), [""; 0]);
}

#[test]
fn an_older_newer_or_missing_file_is_left_to_the_application() {
    let fake = Fake::new(|_| status(500));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    let path = data.path().join("portfolio.db");
    let raw = Connection::open(&path).unwrap();
    let newest = i64::from(Store::SCHEMA_VERSION);
    for version in [newest - 1, newest + 1] {
        raw.pragma_update(None, "user_version", version).unwrap();
        assert_eq!(told(data.check(&fake)), [""; 0]);
    }
    fs::write(&path, "not a database, but long enough to be looked at").unwrap();
    assert_eq!(data.check(&fake), Checked::Failed);
    fs::remove_file(&path).unwrap();
    assert_eq!(told(data.check(&fake)), [""; 0]);
    assert!(!path.exists());
    assert!(!data.path().join("backups").exists());
    assert_eq!(asked(&fake), [""; 0]);
}

#[test]
fn without_a_network_the_known_prices_count_and_few_requests_are_made() {
    // Nothing answers there: the server is closed at once.
    let nowhere = "http://127.0.0.1:9";
    let client = Client::with_servers(nowhere, nowhere, Duration::from_secs(5));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    data.arm();
    let check = |data: &Data| told(check(data.path(), &client, now, LIMIT, &|| false));
    assert_eq!(check(&data), [""; 0]);
    // Entered by the user, and not checked yet.
    let set = |data: &mut Data, date: &str, price: &str| {
        let price = PricePoint {
            asset: share,
            date: date.parse().unwrap(),
            price: Amount::new(dec(price)).unwrap(),
            origin: Origin::Manual,
        };
        data.store.set_price(&price).unwrap();
    };
    set(&mut data, "2025-03-28", "130");
    assert_eq!(check(&data).len(), 1);

    // A price of more than a week ago tells nothing.
    let mut data = Data::new();
    let old = data.asset("OLD", Source::Yahoo, Currency::Eur);
    data.price_alert(old);
    data.arm();
    let day = "2025-03-27".parse().unwrap();
    data.store.delete_price(old, day).unwrap();
    let price = PricePoint {
        asset: old,
        date: "2025-03-20".parse().unwrap(),
        price: Amount::new(dec("130")).unwrap(),
        origin: Origin::Manual,
    };
    data.store.set_price(&price).unwrap();
    assert_eq!(check(&data), [""; 0]);
}

#[test]
fn a_price_that_cannot_be_fetched_does_not_stop_the_others() {
    let fake = Fake::new(|path| {
        if path.contains("/BAD?") {
            return status(404);
        }
        chart("GOOD", "EUR", "130")
    });
    let mut data = Data::new();
    for name in ["BAD", "GOOD"] {
        let asset = data.asset(name, Source::Yahoo, Currency::Eur);
        data.price_alert(asset);
    }
    data.arm();
    let told = told(data.check(&fake));
    assert_eq!(told.len(), 1);
    assert!(told[0].starts_with("GOOD"), "{told:?}");
}

#[test]
fn the_time_limit_stops_the_requests_and_what_is_known_is_checked() {
    let fake = Fake::new(|path| {
        thread::sleep(Duration::from_millis(300));
        let name = path.split(['/', '?']).nth(4).unwrap();
        chart(name, "EUR", "130")
    });
    let mut data = Data::new();
    for index in 0..10 {
        let asset = data.asset(&format!("SHARE{index}"), Source::Yahoo, Currency::Eur);
        data.price_alert(asset);
    }
    data.arm();
    let started = Instant::now();
    let limit = Duration::from_millis(500);
    let told = told(data.check_within(&fake, limit, &|| false));
    assert!(started.elapsed() < Duration::from_millis(2000));
    let asked = asked(&fake).len();
    assert!((1..=3).contains(&asked), "{asked}");
    assert_eq!(told.len(), asked);
}

#[test]
fn a_check_that_is_stopped_leaves_nothing() {
    let stopped = std::sync::Arc::new(AtomicBool::new(false));
    let stop = stopped.clone();
    let fake = Fake::new(move |_| {
        // The user opens the application, which then checks by itself.
        stop.store(true, Ordering::SeqCst);
        chart("SHARE", "EUR", "130")
    });
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    data.arm();
    let is_stopped = || stopped.load(Ordering::SeqCst);
    let checked = data.check_within(&fake, LIMIT, &is_stopped);
    assert_eq!(told(checked), [""; 0]);
    assert_eq!(asked(&fake).len(), 1);
    assert_eq!(data.prices(share), 1);
    assert_eq!(told(data.check(&fake)).len(), 1);
}

#[test]
fn several_checks_at_once_and_the_open_application_tell_an_alert_once() {
    let fake = Fake::new(|_| chart("SHARE", "EUR", "130"));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    data.arm();
    let app = App::in_folder(data.path(), None);
    let path = data.path();
    let count: usize = thread::scope(|scope| {
        let check = || told(check(path, &client(&fake), now, LIMIT, &|| false)).len();
        let checks: Vec<_> = (0..4).map(|_| scope.spawn(check)).collect();
        for _ in 0..20 {
            // What the interface does in the meantime never fails.
            app.ok("alerts", json!({ "check": false }));
            let account = json!({ "name": "Other", "currency": "EUR" });
            app.ok("save_account", json!({ "account": account }));
        }
        checks.into_iter().map(|check| check.join().unwrap()).sum()
    });
    assert_eq!(count, 1);
    // It is in the overview until the user has seen it.
    let alerts = app.ok("alerts", json!({ "check": true }));
    assert_eq!(alerts[0]["unseen"]["on"], "2025-03-31");
}

#[test]
fn a_locked_file_is_left_for_the_next_check() {
    let fake = Fake::new(|_| chart("SHARE", "EUR", "130"));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    data.arm();
    // As during a merge or a restore that takes long.
    let other = Connection::open(data.path().join("portfolio.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(data.check(&fake), Checked::Failed);
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(data.prices(share), 1);
    assert_eq!(told(data.check(&fake)).len(), 1);
}

#[test]
fn the_interface_turns_the_checks_on_and_off() {
    let fake = Fake::new(|_| chart("SHARE", "EUR", "130"));
    let mut data = Data::new();
    let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
    data.price_alert(share);
    data.arm();
    let app = App::in_folder(data.path(), None);
    let set = |on: bool| json!({ "on": on, "language": "en" });
    app.ok("set_background_checks", set(false));
    assert_eq!(data.check(&fake), Checked::Useless);
    app.ok("set_background_checks", set(true));
    let expected = "SHARE: price at or above €120.00 / Reached: €130.00";
    assert_eq!(told(data.check(&fake)), [expected]);

    let demo = App::demo().err("set_background_checks", set(true));
    assert_eq!(demo, json!({ "code": "demo" }));
}
