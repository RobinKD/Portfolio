//! Cash balances and net worth, computed by hand.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/received.rs"]
mod received;

use common::{account, add_holding, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use portfolio_core::{
    CashGap, Error, Missing, NetWorth, OldRates, Period, Scope, Store,
    domain::{Account, AccountId, Amount, Asset, CashEntry, CashKind, Currency, Sum, Transaction},
};
use received::{dividend, interest};
use rust_decimal::Decimal;

/// An account and a share in dollars, with a rate of 1.25 from January and 1.6 from March.
fn portfolio() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Usd);
    for (day, value) in [("2024-01-01", "1.25"), ("2024-03-01", "1.6")] {
        store.set_exchange_rate(&rate(day, value)).unwrap();
    }
    (store, account, share)
}

fn add(store: &mut Store, account: &Account, entries: &[(&str, &str, &str)]) -> Vec<CashEntry> {
    let entries = entries.iter();
    let entries: Vec<_> = entries
        .map(|(kind, day, amount)| cash(account, kind, day, amount))
        .collect();
    store.add_cash(&entries).unwrap();
    entries
}

/// Balances of a day such as `EUR 100`, with `~` before an estimate and `?` for a missing rate.
fn balances(store: &Store, day: &str) -> Vec<String> {
    let balances = store.cash_balances(date(day)).unwrap().into_iter();
    let texts = balances.map(|balance| {
        let amount = balance
            .amount
            .map_or("?".to_owned(), |amount| amount.normalize().to_string());
        let mark = if balance.estimated { "~" } else { "" };
        format!("{} {mark}{amount}", balance.currency.code())
    });
    texts.collect()
}

fn with_fee(mut transaction: Transaction, fee: &str, currency: Currency) -> Transaction {
    transaction.fee = Amount::new(dec(fee)).unwrap();
    transaction.fee_currency = currency;
    transaction
}

#[test]
fn a_deposit_is_above_zero_and_a_balance_can_be_anything() {
    for code in ["deposit", "withdrawal"] {
        for amount in ["0", "-1"] {
            assert!(matches!(
                CashKind::from_code(code, dec(amount)),
                Err(Error::NotPositive(_))
            ));
        }
    }
    let known = CashKind::from_code("balance", dec("-1.50")).unwrap();
    assert_eq!(known, Some(CashKind::Balance(dec("-1.50"))));
    assert_eq!(CashKind::from_code("gift", dec("1")).unwrap(), None);
    assert!(Sum::new(dec("0.01")).is_ok());
}

#[test]
fn nothing_counts_before_a_known_balance() {
    let (mut store, account, share) = portfolio();
    let purchase = buy(&account, &share, "2024-01-05", "10", "20");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&share, "2024-01-05", "20")).unwrap();
    add(
        &mut store,
        &account,
        &[
            ("deposit", "2024-01-03", "1000 EUR"),
            ("withdrawal", "2024-01-20", "1 USD"),
        ],
    );
    let worth = |store: &Store, day| store.net_worth(Scope::Portfolio, date(day), Currency::Eur);
    assert_eq!(balances(&store, "2024-02-01"), [""; 0]);
    assert_eq!(worth(&store, "2024-02-01").unwrap(), None);

    add(
        &mut store,
        &account,
        &[
            ("balance", "2024-01-10", "790 EUR"),
            ("deposit", "2024-01-11", "10 EUR"),
        ],
    );
    assert_eq!(balances(&store, "2024-01-09"), [""; 0]);
    assert_eq!(worth(&store, "2024-01-09").unwrap(), None);
    assert_eq!(balances(&store, "2024-01-10"), ["EUR 790"]);
    assert_eq!(balances(&store, "2024-01-19"), ["EUR 800"]);
    // The dollar goes to the only balance there is: 1 / 1.25.
    assert_eq!(balances(&store, "2024-02-01"), ["EUR ~799.2"]);
}

#[test]
fn each_currency_has_its_own_balance() {
    let (mut store, account, share) = portfolio();
    add(
        &mut store,
        &account,
        &[
            ("balance", "2024-01-02", "500 EUR"),
            ("balance", "2024-01-02", "1000 USD"),
            ("withdrawal", "2024-01-04", "100 EUR"),
            // An exchange is a withdrawal and a deposit, at the rate of the broker.
            ("deposit", "2024-01-04", "124.10 USD"),
        ],
    );
    // 10 x 60.5 dollars and a fee of 2 euros.
    let purchase = buy(&account, &share, "2024-01-03", "10", "60.5");
    let purchase = with_fee(purchase, "2", Currency::Eur);
    store.add_transaction(&purchase).unwrap();
    assert_eq!(balances(&store, "2024-01-03"), ["EUR 498", "USD 395"]);
    assert_eq!(balances(&store, "2024-01-04"), ["EUR 398", "USD 519.1"]);

    // 4 x 70 dollars minus 1.5; a dividend of 8 minus 1.2 of tax; interest of 3 minus 0.9.
    let sale = sell(&account, &share, "2024-01-10", "4", "70");
    let sale = with_fee(sale, "1.5", Currency::Usd);
    store.add_transaction(&sale).unwrap();
    for income in [
        dividend(&account, &share, "2024-01-11", "8", "1.2"),
        interest(&account, "2024-01-12", "3", "0.9"),
    ] {
        store.add_income(&income).unwrap();
    }
    assert_eq!(balances(&store, "2024-01-12"), ["EUR 400.1", "USD 804.4"]);
}

#[test]
fn one_balance_takes_the_other_currency_at_the_rate_of_the_day() {
    let (mut store, account, share) = portfolio();
    add(
        &mut store,
        &account,
        &[
            ("balance", "2024-01-02", "1000 EUR"),
            ("balance", "2024-04-01", "50 USD"),
        ],
    );
    // 250 dollars at 1.25, then 160 at 1.6; the fee is in euros.
    let purchase = buy(&account, &share, "2024-02-01", "10", "25");
    store
        .add_transaction(&with_fee(purchase, "1", Currency::Eur))
        .unwrap();
    let sale = sell(&account, &share, "2024-03-05", "5", "32");
    store.add_transaction(&sale).unwrap();
    assert_eq!(balances(&store, "2024-01-31"), ["EUR 1000"]);
    assert_eq!(balances(&store, "2024-02-01"), ["EUR ~799"]);
    assert_eq!(balances(&store, "2024-03-31"), ["EUR ~899"]);

    // On the day dollars get a balance of their own, it already counts the sale of this day.
    let sale = sell(&account, &share, "2024-04-01", "1", "40");
    store.add_transaction(&sale).unwrap();
    let sale = sell(&account, &share, "2024-04-02", "1", "41");
    store.add_transaction(&sale).unwrap();
    assert_eq!(balances(&store, "2024-04-01"), ["EUR ~899", "USD 50"]);
    assert_eq!(balances(&store, "2024-04-02"), ["EUR ~899", "USD 91"]);

    // A new known balance is no estimate.
    add(
        &mut store,
        &account,
        &[("balance", "2024-04-02", "900 EUR")],
    );
    assert_eq!(balances(&store, "2024-04-02"), ["EUR 900", "USD 91"]);
}

#[test]
fn a_known_balance_counts_its_whole_day() {
    let (mut store, account, share) = portfolio();
    let entries = add(
        &mut store,
        &account,
        &[
            ("balance", "2024-01-02", "1000 USD"),
            ("balance", "2024-01-10", "345.67 USD"),
            ("deposit", "2024-01-10", "5 USD"),
        ],
    );
    for (day, units) in [
        ("2024-01-02", "1"),
        ("2024-01-10", "6"),
        ("2024-01-11", "2"),
    ] {
        let purchase = buy(&account, &share, day, units, "100");
        store.add_transaction(&purchase).unwrap();
    }
    assert_eq!(balances(&store, "2024-01-09"), ["USD 1000"]);
    assert_eq!(balances(&store, "2024-01-10"), ["USD 345.67"]);
    assert_eq!(balances(&store, "2024-01-11"), ["USD 145.67"]);

    // 1000 - 600 + 5 without it, whether it is recorded or not.
    let gap = CashGap {
        computed: dec("405"),
        difference: dec("-59.33"),
        estimated: false,
    };
    assert_eq!(store.cash_gap(&entries[1]).unwrap(), Some(gap));
    let same = cash(&account, "balance", "2024-01-10", "345.67 USD");
    assert_eq!(store.cash_gap(&same).unwrap(), Some(gap));
    // Nothing to compare the first one with, nor a deposit.
    for entry in [
        &entries[0],
        &entries[2],
        &cash(&account, "balance", "2024-01-12", "1 EUR"),
    ] {
        assert_eq!(store.cash_gap(entry).unwrap(), None);
    }
}

#[test]
fn a_balance_can_be_negative() {
    let (mut store, account, share) = portfolio();
    add(
        &mut store,
        &account,
        &[("balance", "2024-01-02", "-20.5 USD")],
    );
    let purchase = buy(&account, &share, "2024-01-03", "1", "100");
    store.add_transaction(&purchase).unwrap();
    store
        .set_price(&price(&share, "2024-01-03", "110"))
        .unwrap();
    assert_eq!(balances(&store, "2024-01-03"), ["USD -120.5"]);
    let worth = store.net_worth(Scope::Portfolio, date("2024-01-03"), Currency::Eur);
    // 110 / 1.25 - 120.5 / 1.25
    let expected = NetWorth {
        currency: Currency::Eur,
        holdings: dec("88"),
        cash: dec("-96.4"),
        estimated: false,
        manual_assets: dec("0"),
        debts: dec("0"),
        total: dec("-8.4"),
        short_exchange: Decimal::ZERO,
        old_rates: OldRates::new(),
    };
    assert_eq!(worth.unwrap(), Some(expected));
}

#[test]
fn the_net_worth_follows_prices_rates_and_cash() {
    let (mut store, account, share) = portfolio();
    let savings = common::account("Savings");
    store.add_account(&savings).unwrap();
    let purchase = buy(&account, &share, "2024-02-27", "10", "20");
    store.add_transaction(&purchase).unwrap();
    // Prices count the split from the start, units only from its day.
    store.set_split(&split(&share, "2024-03-01", 2, 1)).unwrap();
    for (day, value) in [("2024-02-27", "10"), ("2024-03-02", "12")] {
        store.set_price(&price(&share, day, value)).unwrap();
    }
    let period = Period::new(date("2024-02-27"), date("2024-03-02")).unwrap();
    let before = store.series(Scope::Portfolio, period, Currency::Eur);
    add(&mut store, &account, &[("balance", "2024-02-28", "40 USD")]);
    add(&mut store, &savings, &[("balance", "2024-03-01", "7 EUR")]);

    let series = |scope| {
        let input = store.series_input(scope, period, period, Currency::Eur);
        let points = input.unwrap().compute_net_worth().unwrap().points;
        let totals = points.into_iter().map(|(_, worth)| worth.unwrap().total);
        totals.collect::<Vec<_>>()
    };
    // 200 / 1.25, then with 40 / 1.25; 200 / 1.6 and 40 / 1.6 with 7; 240 / 1.6.
    let whole = ["160", "192", "192", "157", "182"].map(dec);
    assert_eq!(series(Scope::Portfolio), whole);
    let of_account = ["160", "192", "192", "150", "175"].map(dec);
    assert_eq!(series(Scope::Account(account.id)), of_account);
    assert_eq!(
        series(Scope::Account(savings.id)),
        ["0", "0", "0", "7", "7"].map(dec)
    );
    let holding = Scope::Holding(account.id, share.id);
    assert_eq!(
        series(holding),
        ["160", "160", "160", "125", "150"].map(dec)
    );
    let day = date("2024-03-02");
    assert_eq!(store.net_worth(holding, day, Currency::Eur).unwrap(), None);
    // The results of the holdings do not change.
    let after = store.series(Scope::Portfolio, period, Currency::Eur);
    assert_eq!(after.unwrap(), before.unwrap());
}

#[test]
fn missing_data_is_named_and_never_replaced() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Eur);
    let savings = common::account("Savings");
    store.add_account(&savings).unwrap();
    add(
        &mut store,
        &account,
        &[("balance", "2024-01-02", "500 EUR")],
    );
    add(&mut store, &savings, &[("balance", "2024-01-02", "5 USD")]);
    let mut purchase = buy(&account, &share, "2024-01-04", "1", "100");
    purchase.price_currency = Currency::Usd;
    store.add_transaction(&purchase).unwrap();
    store
        .set_exchange_rate(&rate("2024-01-06", "1.25"))
        .unwrap();

    let texts = balances(&store, "2024-01-20");
    let mut sorted = texts.clone();
    sorted.sort();
    assert_eq!(sorted, ["EUR ~?", "USD 5"]);
    let day = date("2024-01-20");
    let Err(Error::MissingData(missing)) = store.net_worth(Scope::Portfolio, day, Currency::Eur)
    else {
        panic!("a rate and a price are missing");
    };
    let expected = [
        Missing::Price {
            asset: share.id,
            date: day,
        },
        Missing::ExchangeRate {
            date: date("2024-01-04"),
        },
    ];
    assert_eq!(missing, expected);
    // The other account is known: 5 / 1.25.
    let other = store.net_worth(Scope::Account(savings.id), day, Currency::Eur);
    assert_eq!(other.unwrap().unwrap().total, dec("4"));
    // Without a rate for the balance itself.
    let early = date("2024-01-03");
    let Err(Error::MissingData(missing)) = store.net_worth(Scope::Portfolio, early, Currency::Eur)
    else {
        panic!("a rate is missing");
    };
    assert_eq!(missing, [Missing::ExchangeRate { date: early }]);

    // A known balance no longer needs what came before it.
    let known = add(
        &mut store,
        &account,
        &[("balance", "2024-01-05", "410 EUR")],
    );
    assert_eq!(store.cash_gap(&known[0]).unwrap(), None);
    store.set_price(&price(&share, "2024-01-05", "90")).unwrap();
    let worth = store.net_worth(Scope::Portfolio, day, Currency::Eur);
    assert_eq!(worth.unwrap().unwrap().total, dec("504"));
}

#[test]
fn rates_are_asked_for_the_cash_that_counts() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let account = account("Broker");
    store.add_account(&account).unwrap();
    let today = date("2024-06-01");
    let from = |store: &Store, displayed| {
        let request = store.rate_request(displayed, today).unwrap();
        request.map(|request| request.from.to_string())
    };
    add(&mut store, &account, &[("deposit", "2024-01-20", "9 USD")]);
    assert_eq!(from(&store, Currency::Eur), None);
    add(&mut store, &account, &[("balance", "2024-02-20", "9 EUR")]);
    assert_eq!(from(&store, Currency::Eur), None);
    assert_eq!(from(&store, Currency::Usd).unwrap(), "2024-02-10");
    // Converted to count in the balance in euros.
    add(
        &mut store,
        &account,
        &[("withdrawal", "2024-03-20", "3 USD")],
    );
    assert_eq!(from(&store, Currency::Eur).unwrap(), "2024-03-10");
}

#[test]
fn entries_are_changed_deleted_and_protect_their_account() {
    let (mut store, account, _) = portfolio();
    let mut entries = add(
        &mut store,
        &account,
        &[
            ("balance", "2024-01-02", "100 EUR"),
            ("balance", "2024-01-03", "90 EUR"),
        ],
    );
    let scope = Scope::Account(account.id);
    assert_eq!(store.cash_entries(scope).unwrap(), entries);
    let in_use = store.delete_account(account.id);
    assert!(matches!(in_use, Err(Error::InUse("account"))));

    // One known balance for each day and currency, and nothing is saved of a refused transfer.
    let taken = cash(&account, "balance", "2024-01-03", "1 EUR");
    let deposit = cash(&account, "deposit", "2024-01-03", "1 EUR");
    let error = store.add_cash(&[deposit.clone(), taken]).unwrap_err();
    assert!(matches!(error, Error::BalanceTaken(day) if day == date("2024-01-03")));
    entries[0].date = date("2024-01-03");
    let error = store.update_cash(&entries[0]).unwrap_err();
    assert!(matches!(error, Error::BalanceTaken(_)));
    assert_eq!(store.cash_entries(scope).unwrap().len(), 2);
    entries[0].currency = Currency::Usd;
    entries[0].note = Some("statement".to_owned());
    store.update_cash(&entries[0]).unwrap();
    assert_eq!(store.cash_entry(entries[0].id).unwrap(), entries[0]);

    let unknown = CashEntry {
        account: AccountId::random(),
        ..deposit
    };
    let error = store.add_cash(&[unknown]).unwrap_err();
    assert!(matches!(error, Error::NotFound("account")));
    for entry in &entries {
        store.delete_cash(entry.id).unwrap();
        let again = store.delete_cash(entry.id);
        assert!(matches!(again, Err(Error::NotFound(_))));
        let update = store.update_cash(entry);
        assert!(matches!(update, Err(Error::NotFound(_))));
    }
    assert_eq!(balances(&store, "2024-02-01"), [""; 0]);
    store.delete_account(account.id).unwrap();
}
