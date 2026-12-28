//! Alerts: when each kind is reached, when it fires, and what this device keeps of it.
#![cfg(test)]

#[path = "common/alerts.rs"]
mod alerts;
mod common;
#[path = "common/short.rs"]
mod short;

use std::{path::Path, thread};

use alerts::{alert, day_rule, gain_rule, price_rule, value_rule};
use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Backup, Error, Period, PriceHistory, Reading, Recorded, Scope, Store, Unchecked, WatchedAsset,
    domain::{
        Account, Alert, AlertRule, Amount, Asset, AssetId, Currency, Listing, Name, Percent, Side,
        Source, Split, Sum,
    },
};
use rusqlite::Connection;
use short::{buy_back, short_sell};

use Side::{Above, Below};

/// A Friday.
const FRIDAY: &str = "2024-06-07";
const SATURDAY: &str = "2024-06-08";
const MONDAY: &str = "2024-06-10";

fn new_store() -> Store {
    Store::open_in_memory(clock()).unwrap()
}

/// Ten shares bought at 100 euros, long ago.
fn holding() -> (Store, Account, Asset) {
    let mut store = new_store();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-01-02", "10", "100");
    store.add_transaction(&purchase).unwrap();
    (store, account, asset)
}

fn set_prices(store: &mut Store, asset: &Asset, prices: &[(&str, &str)]) {
    for (day, value) in prices {
        store.set_price(&price(asset, day, value)).unwrap();
    }
}

#[track_caller]
fn read(store: &Store, rule: AlertRule, day: &str) -> Result<Reading, Unchecked> {
    store.read_alert(&rule, date(day)).unwrap()
}

/// What the alert looks at, and whether it is reached.
#[track_caller]
fn found(store: &Store, rule: AlertRule, day: &str) -> (String, bool) {
    let reading = read(store, rule, day).unwrap();
    (reading.value.normalize().to_string(), reading.reached)
}

/// Values of the alerts that fire in a check on this day.
#[track_caller]
fn check(store: &mut Store, day: &str) -> Vec<String> {
    let fired = store.check_alerts(date(day)).unwrap().into_iter();
    let values = fired.map(|fired| {
        assert_eq!(fired.fired.on, date(day));
        fired.fired.value.normalize().to_string()
    });
    values.collect()
}

fn listing() -> Listing {
    listing_of("SHR")
}

fn listing_of(symbol: &str) -> Listing {
    Listing {
        source: Source::Yahoo,
        symbol: Name::new(symbol).unwrap(),
    }
}

/// An update of the prices that the source answers in this way.
fn fetch(store: &mut Store, asset: AssetId, day: &str, closes: &[(&str, &str)], splits: &[Split]) {
    let request = store.price_request(asset, date(day)).unwrap().unwrap();
    let closes = closes.iter();
    let history = PriceHistory {
        closes: closes
            .map(|(day, close)| (date(day), Amount::new(dec(close)).unwrap()))
            .collect(),
        splits: splits.to_vec(),
        ..PriceHistory::default()
    };
    let recorded = store.record_prices(&request.whole(), &history).unwrap();
    assert_eq!(recorded, Recorded::Saved);
}

#[test]
fn a_price_is_compared_with_the_threshold_itself_included() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[(FRIDAY, "120.50")]);
    for (side, threshold, reached) in [
        (Above, "120.49", true),
        (Above, "120.5", true),
        (Above, "120.51", false),
        (Below, "120.49", false),
        (Below, "120.500", true),
        (Below, "120.51", true),
    ] {
        let rule = price_rule(&asset, side, threshold, FRIDAY);
        assert_eq!(found(&store, rule, FRIDAY), ("120.5".into(), reached));
    }
}

#[test]
fn a_change_of_the_day_compares_with_the_day_before_that_has_a_price() {
    let (mut store, _, asset) = holding();
    // Nothing on the weekend: Monday is compared with Friday, 105 / 100.
    set_prices(&mut store, &asset, &[(FRIDAY, "100"), (MONDAY, "105")]);
    let up = |percent| day_rule(&asset, Above, percent);
    let down = |percent| day_rule(&asset, Below, percent);
    assert_eq!(found(&store, up("5"), MONDAY), ("5".into(), true));
    assert_eq!(found(&store, up("5.01"), MONDAY), ("5".into(), false));
    assert_eq!(found(&store, down("5"), MONDAY), ("5".into(), false));
    // 97.5 / 100 the next day, by a later price of the same day.
    set_prices(&mut store, &asset, &[(MONDAY, "97.5")]);
    assert_eq!(found(&store, down("2.5"), MONDAY), ("-2.5".into(), true));
    assert_eq!(found(&store, down("2.6"), MONDAY), ("-2.5".into(), false));
    // 1 of 3 has no exact percentage: 4 / 3 is a rise of a third.
    set_prices(&mut store, &asset, &[(FRIDAY, "3"), (MONDAY, "4")]);
    assert!(found(&store, up("33.3333333333333333333333333"), MONDAY).1);
    assert!(!found(&store, up("33.3333333333333333333333334"), MONDAY).1);
}

#[test]
fn a_gain_compares_with_the_average_cost_of_what_is_held_in_all_accounts() {
    let (mut store, first, asset) = holding();
    let second = account("Second");
    store.add_account(&second).unwrap();
    // 10 at 100 and 30 at 120 in two accounts, then 10 of the 30 sold: 10 at 100 and 20 at 120
    // cost 3400 for 30, 113.33 each.
    for transaction in [
        buy(&second, &asset, "2024-02-01", "30", "120"),
        sell(&second, &asset, "2024-03-01", "10", "500"),
    ] {
        store.add_transaction(&transaction).unwrap();
    }
    // 30 * 124.6666... = 3740, 10 % more.
    set_prices(&mut store, &asset, &[(FRIDAY, "124.67")]);
    let up = |percent| gain_rule(&asset, Above, percent);
    let down = |percent| gain_rule(&asset, Below, percent);
    assert!(found(&store, up("10"), FRIDAY).1);
    assert!(!found(&store, up("10.01"), FRIDAY).1);
    // 30 * 102 = 3060, 10 % less.
    set_prices(&mut store, &asset, &[(FRIDAY, "102")]);
    assert_eq!(found(&store, down("10"), FRIDAY), ("-10".into(), true));
    assert_eq!(found(&store, down("10.01"), FRIDAY), ("-10".into(), false));
    assert_eq!(found(&store, up("1"), FRIDAY), ("-10".into(), false));

    // Once everything is sold, there is nothing to compare, and a new purchase starts again.
    store
        .add_transaction(&sell(&first, &asset, "2024-04-01", "10", "1"))
        .unwrap();
    store
        .add_transaction(&sell(&second, &asset, "2024-04-01", "20", "1"))
        .unwrap();
    let nothing = Err(Unchecked::NothingHeld);
    assert_eq!(read(&store, up("10"), FRIDAY), nothing);
    store
        .add_transaction(&buy(&first, &asset, "2024-05-01", "1", "51"))
        .unwrap();
    assert_eq!(found(&store, up("100"), FRIDAY), ("100".into(), true));
}

#[test]
fn a_purchase_in_the_other_currency_is_converted_with_the_rate_of_its_day() {
    let (mut store, account, asset) = holding();
    let purchase = store
        .transactions(portfolio_core::Scope::Portfolio)
        .unwrap()
        .remove(0);
    store.delete_transaction(purchase.id).unwrap();
    // 110 dollars at 1.10 are 100 euros.
    let mut foreign = buy(&account, &asset, "2024-02-01", "1", "110");
    foreign.price_currency = Currency::Usd;
    store.add_transaction(&foreign).unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "150")]);
    let rule = gain_rule(&asset, Above, "50");
    assert_eq!(read(&store, rule, FRIDAY), Err(Unchecked::NoRate));
    store
        .set_exchange_rate(&rate("2024-02-01", "1.10"))
        .unwrap();
    store
        .set_exchange_rate(&rate("2024-06-01", "1.25"))
        .unwrap();
    assert_eq!(found(&store, rule, FRIDAY), ("50".into(), true));
}

#[test]
fn a_value_is_the_one_of_all_holdings_in_the_currency_of_the_alert() {
    let (mut store, account, asset_eur) = holding();
    let dollars = asset("Dollars", Currency::Usd);
    store.add_asset(&dollars).unwrap();
    store
        .add_transaction(&buy(&account, &dollars, "2024-02-01", "4", "50"))
        .unwrap();
    set_prices(&mut store, &asset_eur, &[(FRIDAY, "110")]);
    let euros = |side, amount| value_rule(side, amount, Currency::Eur);
    let missing = Err(Unchecked::NoPrice(dollars.id));
    assert_eq!(read(&store, euros(Above, "1"), FRIDAY), missing);
    set_prices(&mut store, &dollars, &[(FRIDAY, "62.5")]);
    let no_rate = Err(Unchecked::NoRate);
    assert_eq!(read(&store, euros(Above, "1"), FRIDAY), no_rate);
    // 10 * 110 euros and 4 * 62.5 dollars, at 1.25 dollars for a euro. The cash does not count.
    store.set_exchange_rate(&rate(FRIDAY, "1.25")).unwrap();
    assert_eq!(
        found(&store, euros(Above, "1300"), FRIDAY),
        ("1300".into(), true)
    );
    assert!(!found(&store, euros(Above, "1300.01"), FRIDAY).1);
    assert!(found(&store, euros(Below, "1300"), FRIDAY).1);
    let rule = value_rule(Below, "1625", Currency::Usd);
    assert_eq!(found(&store, rule, FRIDAY), ("1625".into(), true));

    let empty = new_store();
    let rule = euros(Below, "10");
    assert_eq!(read(&empty, rule, FRIDAY), Err(Unchecked::NothingHeld));
}

/// Sales and conversions leave a last digit rounded, which must not keep an alert from its threshold.
#[test]
fn a_threshold_is_reached_exactly_at_it_despite_divisions() {
    // 1 at 1 and 2 at 2, then one sold: the other two cost 10/3, and 3 is 10 % less.
    let mut store = new_store();
    let (account, share) = add_holding(&mut store, Currency::Eur);
    for transaction in [
        buy(&account, &share, "2024-01-02", "1", "1"),
        buy(&account, &share, "2024-01-03", "2", "2"),
        sell(&account, &share, "2024-01-04", "1", "2"),
    ] {
        store.add_transaction(&transaction).unwrap();
    }
    set_prices(&mut store, &share, &[(FRIDAY, "1.5")]);
    let loss = |percent| found(&store, gain_rule(&share, Below, percent), FRIDAY);
    assert_eq!(loss("10"), ("-10".into(), true));
    assert!(!loss("10.000000001").1);

    // Three times 1000 dollars at 1.2 are three times 833.33... euros, and 2500 together.
    let mut store = new_store();
    let (account, _) = add_holding(&mut store, Currency::Eur);
    for name in ["First", "Second", "Third"] {
        let dollars = asset(name, Currency::Usd);
        store.add_asset(&dollars).unwrap();
        let purchase = buy(&account, &dollars, "2024-01-02", "10", "1");
        store.add_transaction(&purchase).unwrap();
        set_prices(&mut store, &dollars, &[(FRIDAY, "100")]);
    }
    store.set_exchange_rate(&rate(FRIDAY, "1.2")).unwrap();
    for side in [Above, Below] {
        let value = found(&store, value_rule(side, "2500", Currency::Eur), FRIDAY);
        assert_eq!(value, ("2500".into(), true), "{side:?}");
    }
    let above = found(
        &store,
        value_rule(Above, "2500.000000001", Currency::Eur),
        FRIDAY,
    );
    assert!(!above.1);
}

#[test]
fn it_fires_once_and_again_after_it_was_false_but_once_a_day() {
    let (mut store, _, asset) = holding();
    let rule = price_rule(&asset, Above, "120", FRIDAY);
    store.add_alert(&alert(rule)).unwrap();
    for (day, value, expected) in [
        (FRIDAY, "119", None),
        (FRIDAY, "120", Some("120")),
        // Still true.
        (FRIDAY, "121", None),
        (SATURDAY, "121", None),
        (MONDAY, "119", None),
        (MONDAY, "122", Some("122")),
        // False, then true on the same day.
        (MONDAY, "118", None),
        (MONDAY, "123", None),
        // Still true on the next day.
        ("2024-06-11", "123", Some("123")),
        ("2024-06-11", "123", None),
        ("2024-06-12", "123", None),
    ] {
        set_prices(&mut store, &asset, &[(day, value)]);
        let expected: Vec<_> = expected.into_iter().map(str::to_owned).collect();
        assert_eq!(check(&mut store, day), expected, "{day} {value}");
        // Checking again tells nothing new.
        assert_eq!(check(&mut store, day), [""; 0], "{day} {value}");
    }
    let [status] = &store.alert_statuses(date("2024-06-12")).unwrap()[..] else {
        panic!("one alert expected");
    };
    assert_eq!(status.reached_on, Some(date(MONDAY)));
    assert_eq!(status.unseen.unwrap().on, date("2024-06-11"));
}

#[test]
fn a_new_alert_that_is_already_reached_waits_until_it_is_not() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[(FRIDAY, "130")]);
    let mut first = alert(price_rule(&asset, Above, "120", FRIDAY));
    store.add_alert(&first).unwrap();
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(SATURDAY, "119")]);
    assert_eq!(check(&mut store, SATURDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(MONDAY, "125")]);

    // Another threshold makes a new alert of it, a note does not.
    let mut other = first.clone();
    other.rule = price_rule(&asset, Above, "124", MONDAY);
    store.update_alert(&other).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    first.note = Some("Sell half".into());
    first.rule = price_rule(&asset, Above, "126", MONDAY);
    store.update_alert(&first).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    first.note = None;
    store.update_alert(&first).unwrap();
    set_prices(&mut store, &asset, &[(MONDAY, "127")]);
    assert_eq!(check(&mut store, MONDAY), ["127"]);

    // What it told is not shown with the words of another rule, and one day has one alert.
    first.rule = price_rule(&asset, Above, "128", MONDAY);
    store.update_alert(&first).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    let unseen = |store: &Store| store.alert_statuses(date(MONDAY)).unwrap()[0].unseen;
    assert_eq!(unseen(&store), None);
    set_prices(&mut store, &asset, &[(MONDAY, "129")]);
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    assert_eq!(check(&mut store, "2024-06-11"), ["129"]);
}

#[test]
fn a_paused_alert_does_not_fire_and_starts_again() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[(FRIDAY, "100")]);
    let mut paused = alert(price_rule(&asset, Above, "120", FRIDAY));
    store.add_alert(&paused).unwrap();
    check(&mut store, FRIDAY);
    paused.paused = true;
    store.update_alert(&paused).unwrap();
    set_prices(&mut store, &asset, &[(MONDAY, "125")]);
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    paused.paused = false;
    store.update_alert(&paused).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(MONDAY, "119")]);
    check(&mut store, MONDAY);
    set_prices(&mut store, &asset, &[(MONDAY, "125")]);
    assert_eq!(check(&mut store, MONDAY), ["125"]);
}

#[test]
fn the_change_of_a_day_fires_once_for_the_day_of_its_price() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[("2024-06-06", "100")]);
    let rule = day_rule(&asset, Above, "5");
    store.add_alert(&alert(rule)).unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "101")]);
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(FRIDAY, "106")]);
    assert_eq!(check(&mut store, FRIDAY), ["6"]);
    // Up and down again: the price of Friday does not fire on Saturday or Sunday.
    set_prices(&mut store, &asset, &[(FRIDAY, "104")]);
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(FRIDAY, "107")]);
    for day in [FRIDAY, SATURDAY, "2024-06-09", MONDAY] {
        assert_eq!(check(&mut store, day), [""; 0], "{day}");
    }
    // Monday is another day: 113.42 / 107 is up by 6 %, without having been seen below 5 %.
    set_prices(&mut store, &asset, &[(MONDAY, "113.42")]);
    assert_eq!(check(&mut store, MONDAY), ["6"]);
    // Without the price of Monday, the change of Friday is not news.
    store.delete_price(asset.id, date(MONDAY)).unwrap();
    assert_eq!(check(&mut store, "2024-06-11"), [""; 0]);

    // One recorded when the change is already as large only tells the next day.
    let (mut store, _, asset) = holding();
    set_prices(
        &mut store,
        &asset,
        &[("2024-06-06", "100"), (FRIDAY, "110")],
    );
    store
        .add_alert(&alert(day_rule(&asset, Above, "5")))
        .unwrap();
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(MONDAY, "121")]);
    assert_eq!(check(&mut store, MONDAY), ["10"]);
}

#[test]
fn missing_and_old_data_neither_fire_nor_arm() {
    let (mut store, _, asset) = holding();
    let rule = price_rule(&asset, Above, "120", FRIDAY);
    assert_eq!(
        read(&store, rule, FRIDAY),
        Err(Unchecked::NoPrice(asset.id))
    );
    store.add_alert(&alert(rule)).unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "125")]);
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    // The price is a week old at most, like in the overview.
    assert!(read(&store, rule, "2024-06-14").is_ok());
    let old = Err(Unchecked::OldPrice(asset.id, date(FRIDAY)));
    for rule in [
        rule,
        day_rule(&asset, Above, "1"),
        gain_rule(&asset, Above, "1"),
        value_rule(Above, "1", Currency::Eur),
    ] {
        assert_eq!(read(&store, rule, "2024-06-15"), old);
    }
    assert_eq!(check(&mut store, "2024-06-15"), [""; 0]);
    // It was never seen false, so it is still not armed.
    set_prices(&mut store, &asset, &[("2024-06-15", "126")]);
    assert_eq!(check(&mut store, "2024-06-15"), [""; 0]);

    // The day before is too far away.
    let rule = day_rule(&asset, Above, "1");
    let none = Err(Unchecked::NoEarlierPrice);
    assert_eq!(read(&store, rule, "2024-06-15"), none);
}

#[test]
fn a_missing_rate_leaves_an_armed_alert_armed() {
    let mut store = new_store();
    let (account, asset) = add_holding(&mut store, Currency::Usd);
    store
        .add_transaction(&buy(&account, &asset, FRIDAY, "10", "100"))
        .unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "100")]);
    store.set_exchange_rate(&rate(FRIDAY, "1")).unwrap();
    let rule = value_rule(Above, "1250", Currency::Eur);
    store.add_alert(&alert(rule)).unwrap();
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    store.delete_exchange_rate(date(FRIDAY)).unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "150")]);
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    store.set_exchange_rate(&rate(FRIDAY, "1.2")).unwrap();
    assert_eq!(check(&mut store, FRIDAY), ["1250"]);
}

#[test]
fn a_split_adjusts_the_threshold_of_a_price() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[(FRIDAY, "300")]);
    let rule = price_rule(&asset, Below, "250", FRIDAY);
    let recorded = alert(rule);
    store.add_alert(&recorded).unwrap();
    check(&mut store, FRIDAY);
    store.set_split(&split(&asset, MONDAY, 3, 1)).unwrap();
    // Only the price of the day of the split counts it for sure.
    let uncertain = Err(Unchecked::Split(asset.id, date(MONDAY)));
    for rule in [
        rule,
        gain_rule(&asset, Above, "1"),
        value_rule(Above, "1", Currency::Eur),
    ] {
        assert_eq!(read(&store, rule, MONDAY), uncertain);
    }
    // 100 is what 300 became. 83.33 is reached at 250 / 3.
    set_prices(&mut store, &asset, &[(MONDAY, "100")]);
    assert_eq!(found(&store, rule, MONDAY), ("100".into(), false));
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    let change = read(&store, day_rule(&asset, Below, "50"), MONDAY);
    assert_eq!(change, uncertain);
    set_prices(&mut store, &asset, &[(MONDAY, "83.34")]);
    assert!(!found(&store, rule, MONDAY).1);
    set_prices(&mut store, &asset, &[(MONDAY, "83.33")]);
    assert_eq!(check(&mut store, MONDAY), ["83.33"]);
    let status = store.alert_statuses(date(MONDAY)).unwrap().remove(0);
    assert_eq!(status.adjusted, Some(dec("83.3333")));
    // A gain is not changed by the split: 30 units at 83.33 for 1000.
    let gain = found(&store, gain_rule(&asset, Above, "1"), MONDAY);
    assert_eq!(gain, ("149.99".into(), true));

    // The form shows the adjusted price. Saved with another note, the entered one stays.
    let mut edited = recorded.clone();
    edited.note = Some("Buy".into());
    edited.rule = price_rule(&asset, Below, "83.3333", MONDAY);
    store.update_alert(&edited).unwrap();
    let expected = Alert {
        rule,
        ..edited.clone()
    };
    assert_eq!(store.alert(recorded.id).unwrap(), expected);
    edited.rule = price_rule(&asset, Below, "80", MONDAY);
    store.update_alert(&edited).unwrap();
    assert_eq!(store.alert(recorded.id).unwrap(), edited);
    assert_eq!(
        store.alert_statuses(date(MONDAY)).unwrap()[0].adjusted,
        None
    );
}

#[test]
fn a_reported_split_stops_the_alert_until_the_user_answers() {
    for apply in [true, false] {
        let (mut store, _, asset) = holding();
        store.link_asset(asset.id, &listing()).unwrap();
        fetch(&mut store, asset.id, FRIDAY, &[(FRIDAY, "300")], &[]);
        let rule = price_rule(&asset, Below, "250", FRIDAY);
        store.add_alert(&alert(rule)).unwrap();
        check(&mut store, FRIDAY);
        // The source adjusts every price at once.
        let closes = [(FRIDAY, "100"), (MONDAY, "99")];
        let splits = [split(&asset, MONDAY, 3, 1)];
        fetch(&mut store, asset.id, MONDAY, &closes, &splits);
        let pending = Err(Unchecked::PendingSplit(asset.id));
        for rule in [
            rule,
            day_rule(&asset, Above, "1"),
            gain_rule(&asset, Above, "1"),
            value_rule(Above, "1", Currency::Eur),
        ] {
            assert_eq!(read(&store, rule, MONDAY), pending);
        }
        assert_eq!(check(&mut store, MONDAY), [""; 0]);
        if apply {
            store.apply_reported_split(asset.id, date(MONDAY)).unwrap();
        } else {
            // The quantities already count it, but the prices did change.
            store.ignore_reported_split(asset.id, date(MONDAY)).unwrap();
        }
        assert_eq!(found(&store, rule, MONDAY), ("99".into(), false));
        assert_eq!(check(&mut store, MONDAY), [""; 0]);
    }
}

/// The user can record another ratio than the source reports, and ignore the reported one. The prices
/// changed once, by the reported one.
#[test]
fn a_corrected_split_does_not_adjust_the_threshold_twice() {
    let (mut store, _, asset) = holding();
    store.link_asset(asset.id, &listing()).unwrap();
    fetch(&mut store, asset.id, FRIDAY, &[(FRIDAY, "300")], &[]);
    let rule = price_rule(&asset, Below, "250", FRIDAY);
    store.add_alert(&alert(rule)).unwrap();
    let closes = [(FRIDAY, "100"), (MONDAY, "84")];
    let splits = [split(&asset, MONDAY, 3, 1)];
    fetch(&mut store, asset.id, MONDAY, &closes, &splits);
    store.ignore_reported_split(asset.id, date(MONDAY)).unwrap();
    store.set_split(&split(&asset, MONDAY, 2, 1)).unwrap();
    let status = store.alert_statuses(date(MONDAY)).unwrap().remove(0);
    assert_eq!(status.adjusted, Some(dec("83.3333")));
    assert_eq!(found(&store, rule, MONDAY), ("84".into(), false));
}

/// On the morning of a split that nobody knows yet, the user goes by the price of Friday.
#[test]
fn a_threshold_is_as_of_the_latest_price_when_it_was_entered() {
    let (mut store, _, asset) = holding();
    store.link_asset(asset.id, &listing()).unwrap();
    assert_eq!(
        store.threshold_day(asset.id, date(MONDAY)).unwrap(),
        date(MONDAY)
    );
    fetch(&mut store, asset.id, FRIDAY, &[(FRIDAY, "300")], &[]);
    let day = store.threshold_day(asset.id, date(MONDAY)).unwrap();
    assert_eq!(day, date(FRIDAY));
    let rule = price_rule(&asset, Below, "250", &day.to_string());
    store.add_alert(&alert(rule)).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    let closes = [(FRIDAY, "100"), (MONDAY, "99")];
    let splits = [split(&asset, MONDAY, 3, 1)];
    fetch(&mut store, asset.id, MONDAY, &closes, &splits);
    store.apply_reported_split(asset.id, date(MONDAY)).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    assert_eq!(
        store.threshold_day(asset.id, date(MONDAY)).unwrap(),
        date(MONDAY)
    );

    // Once the split is known, the user counts it before there is a price of it, and an old price
    // says nothing about today.
    let day = store.threshold_day(asset.id, date("2024-06-20")).unwrap();
    assert_eq!(day, date("2024-06-20"));
    store.set_split(&split(&asset, "2024-06-11", 2, 1)).unwrap();
    let day = store.threshold_day(asset.id, date("2024-06-12")).unwrap();
    assert_eq!(day, date("2024-06-12"));
}

/// Until its day, the units held already count it and the price does not: ten units at 100 would be
/// worth a third.
#[test]
fn a_split_to_come_is_no_loss() {
    let (mut store, _, asset) = holding();
    set_prices(&mut store, &asset, &[(FRIDAY, "100")]);
    let rules = [
        gain_rule(&asset, Below, "50"),
        value_rule(Below, "500", Currency::Eur),
    ];
    for rule in rules {
        store.add_alert(&alert(rule)).unwrap();
        assert!(!found(&store, rule, FRIDAY).1);
    }
    check(&mut store, FRIDAY);
    store.set_split(&split(&asset, MONDAY, 1, 3)).unwrap();
    for rule in rules {
        let uncertain = Err(Unchecked::Split(asset.id, date(MONDAY)));
        assert_eq!(read(&store, rule, FRIDAY), uncertain);
    }
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    set_prices(&mut store, &asset, &[(MONDAY, "300")]);
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    assert_eq!(found(&store, rules[1], MONDAY), ("1000".into(), false));
}

/// Nobody is asked about its splits, because no quantity depends on them.
#[test]
fn a_split_of_an_asset_that_was_never_held_adjusts_the_threshold_too() {
    let mut store = new_store();
    let (_, asset) = add_holding(&mut store, Currency::Eur);
    store.link_asset(asset.id, &listing()).unwrap();
    let rule = price_rule(&asset, Below, "250", FRIDAY);
    let closes = [(FRIDAY, "100"), (MONDAY, "84")];
    let splits = [split(&asset, MONDAY, 3, 1)];
    fetch(&mut store, asset.id, MONDAY, &closes, &splits);
    assert_eq!(store.pending_splits().unwrap(), []);
    assert_eq!(found(&store, rule, MONDAY), ("84".into(), false));
    // One entered on the day of the split counts it.
    let rule = price_rule(&asset, Below, "84", MONDAY);
    assert_eq!(found(&store, rule, MONDAY), ("84".into(), true));
}

#[test]
fn what_cannot_be_compared_says_why() {
    let (mut store, account, share) = holding();
    set_prices(&mut store, &share, &[(FRIDAY, "120")]);
    let rule = price_rule(&share, Above, "1", FRIDAY);
    let mut dollars = share.clone();
    dollars.currency = Currency::Usd;
    store.update_asset(&dollars).unwrap();
    assert_eq!(read(&store, rule, FRIDAY), Err(Unchecked::OtherCurrency));

    let given = asset("Given", Currency::Eur);
    store.add_asset(&given).unwrap();
    store
        .add_transaction(&buy(&account, &given, "2024-01-02", "1", "0"))
        .unwrap();
    set_prices(&mut store, &given, &[(FRIDAY, "5")]);
    let gain = gain_rule(&given, Above, "1");
    assert_eq!(read(&store, gain, FRIDAY), Err(Unchecked::NoCost));

    // One absurd threshold does not hide the others.
    let largest = "79228162514264337593543950335";
    let absurd = AlertRule::DayChange {
        asset: given.id,
        side: Above,
        percent: Percent::new(dec(largest)).unwrap(),
    };
    set_prices(&mut store, &given, &[("2024-06-06", "4")]);
    store.add_alert(&alert(absurd)).unwrap();
    store
        .add_alert(&alert(price_rule(&given, Above, "1", FRIDAY)))
        .unwrap();
    let statuses = store.alert_statuses(date(FRIDAY)).unwrap();
    assert_eq!(statuses[0].reading, Err(Unchecked::TooLarge));
    assert!(statuses[1].reading.is_ok());
    assert_eq!(check(&mut store, FRIDAY), [""; 0]);
    assert!(matches!(Sum::new(dec("0")), Err(Error::NotPositive(_))));
}

/// A folder with a portfolio in which an armed alert is reached.
fn reached(folder: &Path) -> (Store, Alert, Asset) {
    let mut store = Store::open(folder.join("portfolio.db"), clock()).unwrap();
    let (_, asset) = add_holding(&mut store, Currency::Eur);
    set_prices(&mut store, &asset, &[(FRIDAY, "100")]);
    let alert = alert(price_rule(&asset, Above, "120", FRIDAY));
    store.add_alert(&alert).unwrap();
    check(&mut store, FRIDAY);
    set_prices(&mut store, &asset, &[(MONDAY, "120")]);
    (store, alert, asset)
}

#[test]
fn of_several_checks_at_once_only_one_fires() {
    for _ in 0..10 {
        let folder = tempfile::tempdir().unwrap();
        let (_, _, _) = reached(folder.path());
        let path = folder.path().join("portfolio.db");
        let fired: usize = thread::scope(|scope| {
            let checks: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let mut store = Store::open(&path, clock()).unwrap();
                        store.check_alerts(date(MONDAY)).unwrap().len()
                    })
                })
                .collect();
            checks.into_iter().map(|check| check.join().unwrap()).sum()
        });
        assert_eq!(fired, 1);
    }
}

#[test]
fn what_it_told_stays_until_the_user_saw_it() {
    let folder = tempfile::tempdir().unwrap();
    let (mut store, alert, asset) = reached(folder.path());
    assert_eq!(check(&mut store, MONDAY), ["120"]);
    drop(store);
    let mut store = Store::open(folder.path().join("portfolio.db"), clock()).unwrap();
    let unseen = |store: &Store| store.alert_statuses(date(MONDAY)).unwrap()[0].unseen;
    assert_eq!(unseen(&store).unwrap().value, dec("120"));
    // The user saw another one.
    store.dismiss_alert(alert.id, date(FRIDAY)).unwrap();
    assert!(unseen(&store).is_some());
    store.dismiss_alert(alert.id, date(MONDAY)).unwrap();
    assert_eq!(unseen(&store), None);
    // It is no reason to fire again.
    assert_eq!(check(&mut store, "2024-06-11"), [""; 0]);

    store.delete_alert(alert.id).unwrap();
    assert_eq!(store.alert_statuses(date(MONDAY)).unwrap(), []);
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    let gone = store.update_alert(&alert).unwrap_err();
    assert!(matches!(gone, Error::NotFound("alert")));
    store.delete_asset(asset.id).unwrap();
    let gone = store.add_alert(&alert).unwrap_err();
    assert!(matches!(gone, Error::NotFound("asset")));
}

#[test]
fn a_restore_keeps_what_this_device_knows_and_brings_nothing_of_another() {
    let folder = tempfile::tempdir().unwrap();
    let (mut store, _, _) = reached(folder.path());
    let path = folder.path().join("portfolio.db");
    // The alert is armed in the backup, and has fired since.
    let backup = Backup::of_database(&path, folder.path()).unwrap();
    assert_eq!(check(&mut store, MONDAY), ["120"]);
    drop(store);
    let mut store = Store::restore(&path, &backup, clock()).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    let status = store.alert_statuses(date(MONDAY)).unwrap().remove(0);
    assert_eq!(status.unseen.unwrap().on, date(MONDAY));

    let other = folder.path().join("other.db");
    let mut store = Store::restore(&other, &backup, clock()).unwrap();
    assert_eq!(check(&mut store, MONDAY), [""; 0]);
    assert_eq!(store.alert_statuses(date(MONDAY)).unwrap()[0].unseen, None);
}

#[test]
fn a_deleted_asset_takes_its_alerts_and_its_mark_with_it() {
    let folder = tempfile::tempdir().unwrap();
    let (mut store, _, asset) = reached(folder.path());
    let other = alert(value_rule(Above, "5", Currency::Eur));
    store.add_alert(&other).unwrap();
    store.watch_asset(asset.id, true).unwrap();
    store.watch_asset(asset.id, true).unwrap();
    assert_eq!(store.watched_assets().unwrap(), [asset.id]);
    store.watch_asset(asset.id, false).unwrap();
    assert_eq!(store.watched_assets().unwrap(), []);
    store.watch_asset(asset.id, true).unwrap();
    let summary = store.summary().unwrap();
    assert_eq!((summary.alerts, summary.watched), (2, 1));
    store.delete_asset(asset.id).unwrap();
    assert_eq!(store.alerts().unwrap(), [other]);
    assert_eq!(store.watched_assets().unwrap(), []);
    let refused = store.watch_asset(asset.id, true).unwrap_err();
    assert!(matches!(refused, Error::NotFound("asset")));
    // Its backup is complete.
    Backup::of_database(&folder.path().join("portfolio.db"), folder.path()).unwrap();
}

/// The state is checked when it is read, like everything in the file.
#[test]
fn a_damaged_state_gives_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let (mut store, _, _) = reached(folder.path());
    let raw = Connection::open(folder.path().join("portfolio.db")).unwrap();
    raw.execute("UPDATE alert_state SET price_day = 'x'", [])
        .unwrap();
    let error = store.check_alerts(date(MONDAY)).unwrap_err();
    assert!(matches!(
        error,
        Error::Corrupt {
            table: "alert_state",
            column: "price_day"
        }
    ));
}

#[test]
fn a_short_sale_gains_when_the_price_falls() {
    let mut store = new_store();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let sale = short_sell(&account, &asset, "2024-01-02", "10", "100");
    store.add_transaction(&sale).unwrap();
    set_prices(&mut store, &asset, &[(FRIDAY, "80")]);
    let gain = |side, percent| gain_rule(&asset, side, percent);
    assert_eq!(
        found(&store, gain(Above, "20"), FRIDAY),
        ("20".into(), true)
    );
    // Only the gain counts in the value, not the whole price of what is owed.
    let value = |side, amount| value_rule(side, amount, Currency::Eur);
    assert_eq!(
        found(&store, value(Above, "200"), FRIDAY),
        ("200".into(), true)
    );

    // The loss has no limit.
    set_prices(&mut store, &asset, &[(FRIDAY, "250")]);
    assert_eq!(
        found(&store, gain(Below, "150"), FRIDAY),
        ("-150".into(), true)
    );
    assert_eq!(
        found(&store, gain(Below, "151"), FRIDAY),
        ("-150".into(), false)
    );
    assert_eq!(
        found(&store, value(Below, "1"), FRIDAY),
        ("-1500".into(), true)
    );

    // Ten held in another account at 200: -1500 + 500 for 1000 + 2000.
    let other = common::account("Other");
    store.add_account(&other).unwrap();
    let purchase = buy(&other, &asset, "2024-01-02", "10", "200");
    store.add_transaction(&purchase).unwrap();
    let reading = read(&store, gain(Below, "33"), FRIDAY).unwrap();
    assert_eq!(
        (reading.value.round_dp(4), reading.reached),
        (dec("-33.3333"), true)
    );

    let back = buy_back(&account, &asset, "2024-06-05", "10", "90");
    store.add_transaction(&back).unwrap();
    assert_eq!(
        found(&store, gain(Above, "25"), FRIDAY),
        ("25".into(), true)
    );
}

/// An asset that is followed, and not held.
fn followed() -> (Store, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let asset = asset("Followed", Currency::Usd);
    store.add_asset(&asset).unwrap();
    store.watch_asset(asset.id, true).unwrap();
    (store, asset)
}

#[track_caller]
fn only(store: &Store, today: &str) -> WatchedAsset {
    let [watched] = store.watched_prices(date(today)).unwrap()[..] else {
        panic!("one asset expected");
    };
    watched
}

#[test]
fn the_change_of_the_day_is_the_one_of_the_alerts() {
    let (mut store, asset) = followed();
    let none = only(&store, MONDAY);
    assert_eq!(none.price, None);
    assert_eq!(none.day_change, Err(Unchecked::NoPrice(asset.id)));

    let friday = price(&asset, FRIDAY, "80");
    store.set_price(&friday).unwrap();
    let alone = only(&store, MONDAY);
    assert_eq!(alone.price, Some(friday));
    assert_eq!(alone.day_change, Err(Unchecked::NoEarlierPrice));

    // From 80 to 78 is 2.5 % less. The price of tomorrow does not count yet.
    let monday = price(&asset, MONDAY, "78");
    store.set_price(&monday).unwrap();
    store
        .set_price(&price(&asset, "2024-06-11", "500"))
        .unwrap();
    let watched = only(&store, MONDAY);
    assert_eq!(watched.price, Some(monday));
    assert_eq!(watched.day_change, Ok(dec("-2.5")));
    let rule = day_rule(&asset, Side::Below, "1");
    let reading = store.read_alert(&rule, date(MONDAY)).unwrap().unwrap();
    assert_eq!(watched.day_change, Ok(reading.value));
}

#[test]
fn an_old_price_is_shown_without_a_change() {
    let (mut store, asset) = followed();
    let last = price(&asset, FRIDAY, "80");
    store.set_price(&price(&asset, "2024-06-06", "70")).unwrap();
    store.set_price(&last).unwrap();
    assert!(only(&store, "2024-06-14").day_change.is_ok());
    let old = only(&store, "2024-06-15");
    assert_eq!(old.price, Some(last));
    let reason = Unchecked::OldPrice(asset.id, date(FRIDAY));
    assert_eq!(old.day_change, Err(reason));

    store.set_split(&split(&asset, FRIDAY, 2, 1)).unwrap();
    let reason = Unchecked::Split(asset.id, date(FRIDAY));
    assert_eq!(only(&store, FRIDAY).day_change, Err(reason));
}

#[test]
fn following_an_asset_changes_no_result_and_its_end_deletes_nothing() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, held) = add_holding(&mut store, Currency::Eur);
    let purchase = buy(&account, &held, FRIDAY, "10", "100");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&held, FRIDAY, "110")).unwrap();
    let day = date(MONDAY);
    let period = Period::new(date("2024-01-01"), day).unwrap();
    let report = |store: &Store| {
        let report = store.report(period, Currency::Eur).unwrap();
        let result = report.performance(Scope::Portfolio).unwrap();
        format!("{result:?}")
    };
    let before = report(&store);
    // Without a rate: any conversion of the other one would fail.
    let other = asset("Other", Currency::Usd);
    let id = store.watch_listing(&other, &listing_of("OTH")).unwrap();
    assert_eq!(id, other.id);
    store.watch_asset(held.id, true).unwrap();
    store.set_price(&price(&other, FRIDAY, "5")).unwrap();
    let rule = day_rule(&other, Side::Above, "5");
    store.add_alert(&alert(rule)).unwrap();
    assert_eq!(report(&store), before);

    store.watch_asset(other.id, false).unwrap();
    assert_eq!(store.watched_assets().unwrap(), [held.id]);
    assert_eq!(store.asset(other.id).unwrap(), other);
    assert_eq!(store.prices(other.id).unwrap().len(), 1);
    assert_eq!(store.links().unwrap()[&other.id], listing_of("OTH"));
    assert_eq!(store.alerts().unwrap().len(), 1);
}

#[test]
fn a_listing_is_followed_with_the_asset_that_has_it() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let first = asset("First", Currency::Eur);
    assert_eq!(
        store.watch_listing(&first, &listing_of("ONE")).unwrap(),
        first.id
    );
    // A second try, whose first answer was lost, and one after it was no longer followed.
    let again = asset("First", Currency::Eur);
    for watched in [true, false] {
        store.watch_asset(first.id, watched).unwrap();
        let id = store.watch_listing(&again, &listing_of("ONE")).unwrap();
        assert_eq!(id, first.id);
        assert_eq!(store.watched_assets().unwrap(), [first.id]);
    }
    assert_eq!(store.assets().unwrap(), [first]);
    // A coin has the same listing in both currencies.
    let dollars = asset("Dollars", Currency::Usd);
    let id = store.watch_listing(&dollars, &listing_of("ONE")).unwrap();
    assert_eq!(id, dollars.id);
    // A refusal leaves nothing.
    let refused = store.watch_listing(&dollars, &listing_of("TWO"));
    assert!(refused.is_err());
    assert_eq!(store.links().unwrap().len(), 2);
}
