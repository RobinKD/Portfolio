//! Dividends a source reports: what is proposed, and what becomes of an answer.
#![cfg(test)]

mod common;
#[path = "common/costs.rs"]
mod costs;
#[path = "common/received.rs"]
mod received;
#[path = "common/short.rs"]
mod short;

use common::{account, add_holding, buy, clock, date, dec, price, rate, sell, split};
use costs::paid;
use portfolio_core::{
    DividendKey, Error, Period, PriceHistory, ProposedDividend, ReceivedDividend, Recorded, Scope,
    Store, Tag, TagId, TagName, TagTarget,
    domain::{Account, Amount, Asset, Currency, IncomeKind, Listing, Name, Source, Split},
    exchange::{Choices, Format, ImportFile, Layout},
};
use received::{dividend, interest};
use rusqlite::Connection;
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

const TODAY: &str = "2024-06-28";

fn listing(symbol: &str) -> Listing {
    Listing {
        source: Source::Yahoo,
        symbol: Name::new(symbol).unwrap(),
    }
}

/// 10 units bought on 2024-01-02 and linked.
fn linked() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Usd);
    let purchase = buy(&account, &asset, "2024-01-02", "10", "100");
    store.add_transaction(&purchase).unwrap();
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    (store, account, asset)
}

/// Records everything the source would answer, as an update does.
fn update(store: &mut Store, asset: &Asset, dividends: &[(&str, &str)], splits: &[Split]) {
    let amount = |text| Amount::new(dec(text)).unwrap();
    let mut request = store.price_request(asset.id, date(TODAY)).unwrap().unwrap();
    for _ in 0..2 {
        let from = request.from();
        let days = [request.from(), date(TODAY)];
        let dividends = dividends
            .iter()
            .map(|&(day, value)| (date(day), amount(value)));
        let history = PriceHistory {
            closes: days.map(|day| (day, amount("10"))).into(),
            splits: splits.iter().copied().filter(|s| s.date >= from).collect(),
            dividends: dividends.filter(|(day, _)| *day >= from).collect(),
            only_current: None,
        };
        match store.record_prices(&request, &history).unwrap() {
            Recorded::Saved => return,
            Recorded::WholeNeeded => request = request.whole(),
            Recorded::Outdated => panic!("the portfolio did not change"),
        }
    }
    panic!("a whole answer is saved");
}

/// Ex-dividend date, units and gross amount of each.
fn proposed(store: &Store) -> Vec<(String, String, String)> {
    let proposed = store.proposed_dividends().unwrap().into_iter();
    let row = |p: ProposedDividend| {
        let (quantity, gross) = (p.quantity.normalize(), p.gross.normalize());
        (
            p.key.ex_date.to_string(),
            quantity.to_string(),
            gross.to_string(),
        )
    };
    proposed.map(row).collect()
}

fn row(day: &str, quantity: &str, gross: &str) -> (String, String, String) {
    (day.to_owned(), quantity.to_owned(), gross.to_owned())
}

/// The user accepts a proposal as it is, without tax.
fn accept(proposal: &ProposedDividend) -> ReceivedDividend {
    let gross = Amount::new(proposal.gross).unwrap();
    let none = Amount::new(dec("0")).unwrap();
    ReceivedDividend {
        key: proposal.key,
        owed: proposal.owed,
        date: proposal.key.ex_date,
        payment: portfolio_core::domain::Payment::new(gross, none).unwrap(),
        currency: proposal.currency,
        note: None,
    }
}

#[test]
fn units_held_the_day_before_get_the_dividend() {
    let (mut store, broker, asset) = linked();
    let other = account("Other");
    store.add_account(&other).unwrap();
    let dividends = [
        // Nothing was held yet.
        ("2024-01-02", "1"),
        ("2024-03-05", "0.333"),
        ("2024-06-05", "0.0004"),
        ("2024-06-10", "0.5"),
        // Still to come.
        ("2024-07-01", "1"),
    ];
    update(&mut store, &asset, &dividends, &[]);
    for transaction in [
        // Too late, and still in time.
        buy(&broker, &asset, "2024-03-05", "5", "100"),
        buy(&other, &asset, "2024-03-04", "2.5", "100"),
        // Sold on the ex-dividend date: the seller still gets it.
        sell(&broker, &asset, "2024-06-10", "15", "100"),
        sell(&other, &asset, "2024-06-09", "2.5", "100"),
    ] {
        store.add_transaction(&transaction).unwrap();
    }
    assert!(proposed(&store).is_sorted_by_key(|(day, ..)| day.clone()));
    let mut of_accounts = Vec::new();
    for account in [&broker, &other] {
        let proposed = store.proposed_dividends().unwrap().into_iter();
        let of_account = proposed.filter(|p| p.key.account == account.id);
        of_accounts.push(
            of_account
                .map(|p| (p.key.ex_date, p.quantity, p.gross, p.adjusted))
                .collect::<Vec<_>>(),
        );
    }
    // 10 x 0.333, 2.5 x 0.333 = 0.8325, and 15 x 0.5. Less than half a cent is not proposed.
    let expected = |day, quantity, gross| (date(day), dec(quantity), dec(gross), false);
    assert_eq!(
        of_accounts,
        [
            vec![
                expected("2024-03-05", "10", "3.33"),
                expected("2024-06-05", "15", "0.01"),
                expected("2024-06-10", "15", "7.5"),
            ],
            vec![expected("2024-03-05", "2.5", "0.83")],
        ]
    );
}

#[test]
fn a_split_since_changes_the_units_like_the_amount() {
    let (mut store, broker, asset) = linked();
    // 1 for each unit of then is 0.25 for one of today. The second is on the day of the split.
    let after = split(&asset, "2024-05-02", 4, 1);
    let dividends = [
        ("2024-03-05", "0.25"),
        ("2024-05-02", "0.25"),
        ("2024-06-05", "0.3"),
    ];
    update(&mut store, &asset, &dividends, &[after]);
    // 10 or 40 units? The user has not said.
    assert_eq!(proposed(&store), []);
    store.apply_reported_split(asset.id, after.date).unwrap();
    let expected = [
        row("2024-03-05", "40", "10"),
        row("2024-05-02", "40", "10"),
        row("2024-06-05", "40", "12"),
    ];
    assert_eq!(proposed(&store), expected);
    let adjusted = store.proposed_dividends().unwrap().into_iter();
    let adjusted: Vec<_> = adjusted.map(|p| p.adjusted).collect();
    assert_eq!(adjusted, [true, true, false]);

    // A purchase corrected later changes what is proposed.
    let more = buy(&broker, &asset, "2024-05-03", "2", "25");
    store.add_transaction(&more).unwrap();
    assert_eq!(proposed(&store)[2], row("2024-06-05", "42", "12.6"));

    // Already counted in the quantities the user entered.
    store.delete_split(asset.id, after.date).unwrap();
    store.ignore_reported_split(asset.id, after.date).unwrap();
    assert_eq!(proposed(&store)[0], row("2024-03-05", "10", "2.5"));
}

#[test]
fn a_new_split_adjusts_the_dividends_known_before() {
    let (mut store, _, asset) = linked();
    update(&mut store, &asset, &[("2024-03-05", "1")], &[]);
    assert_eq!(proposed(&store), [row("2024-03-05", "10", "10")]);
    let new = split(&asset, "2024-06-27", 4, 1);
    update(&mut store, &asset, &[("2024-03-05", "0.25")], &[new]);
    store.apply_reported_split(asset.id, new.date).unwrap();
    assert_eq!(proposed(&store), [row("2024-03-05", "40", "10")]);
}

#[test]
fn a_split_the_source_does_not_know_yet_changes_nothing() {
    let (mut store, _, asset) = linked();
    update(&mut store, &asset, &[("2024-03-05", "1")], &[]);
    // Entered on its day, before the source adjusts its amounts for it.
    let new = split(&asset, "2024-06-28", 4, 1);
    store.set_split(&new).unwrap();
    assert_eq!(proposed(&store), [row("2024-03-05", "10", "10")]);
    update(&mut store, &asset, &[("2024-03-05", "0.25")], &[new]);
    assert_eq!(proposed(&store), [row("2024-03-05", "40", "10")]);
}

#[test]
fn an_absurd_amount_hides_nothing_else() {
    let (mut store, _, asset) = linked();
    let most = Decimal::MAX.to_string();
    let dividends = [("2024-03-05", most.as_str()), ("2024-06-05", "0.6")];
    update(&mut store, &asset, &dividends, &[]);
    assert_eq!(proposed(&store), [row("2024-06-05", "10", "6")]);
}

#[test]
fn a_confirmed_dividend_counts_and_is_not_proposed_again() {
    let (mut store, broker, asset) = linked();
    let dividends = [("2024-03-05", "0.5"), ("2024-06-05", "0.6")];
    update(&mut store, &asset, &dividends, &[]);
    assert_eq!(store.incomes(Scope::Portfolio).unwrap(), []);
    store
        .set_exchange_rate(&rate("2024-01-02", "1.25"))
        .unwrap();
    let days = Period::new(date("2024-01-02"), date(TODAY)).unwrap();
    let in_euros = |store: &Store| {
        let result = store.performance(Scope::Portfolio, days, Currency::Eur);
        let result = result.unwrap();
        [result.income, result.income_tax]
    };
    assert_eq!(in_euros(&store), [dec("0"); 2]);
    let [first, second] = store.proposed_dividends().unwrap()[..] else {
        panic!("two dividends expected");
    };
    let received = ReceivedDividend {
        owed: false,
        date: date("2024-03-20"),
        payment: dividend(&broker, &asset, TODAY, "5", "0.75").payment,
        note: Some("checked".to_owned()),
        ..accept(&first)
    };
    store
        .confirm_dividends(std::slice::from_ref(&received))
        .unwrap();
    // The interface can ask again if the first answer was lost.
    store
        .confirm_dividends(std::slice::from_ref(&received))
        .unwrap();
    let [income] = &store.incomes(Scope::Portfolio).unwrap()[..] else {
        panic!("one income expected");
    };
    // 4.25 and 0.75 dollars.
    assert_eq!(in_euros(&store), [dec("3.4"), dec("0.6")]);
    assert_eq!(income.kind, IncomeKind::Dividend(asset.id));
    assert_eq!(
        (income.date, income.payment),
        (received.date, received.payment)
    );
    // The same rate as the last one: 15% of 6. Its own dividend is known, so it is not a doubt.
    let left = store.proposed_dividends().unwrap();
    assert_eq!((left[0].key, left.len()), (second.key, 1));
    assert_eq!(
        (left[0].usual_tax, left[0].entered),
        (Some(dec("0.9")), None)
    );

    // Another answer about it comes too late, and nothing of a refused one is saved.
    let other = ReceivedDividend {
        owed: false,
        note: None,
        ..received
    };
    let both = [accept(&second), other];
    assert!(matches!(
        store.confirm_dividends(&both),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.ignore_dividends(&[first.key]),
        Err(Error::NotFound(_))
    ));
    assert_eq!(proposed(&store).len(), 1);

    // Neither what the source reports later nor an edit nor the deletion brings it back.
    update(
        &mut store,
        &asset,
        &[("2024-03-05", "0.7"), dividends[1]],
        &[],
    );
    let mut income = income.clone();
    income.date = date("2024-04-30");
    store.update_income(&income).unwrap();
    assert_eq!(proposed(&store), [row("2024-06-05", "10", "6")]);
    assert_eq!(store.income(income.id).unwrap(), income);
    store.delete_income(income.id).unwrap();
    assert_eq!(proposed(&store), [row("2024-06-05", "10", "6")]);

    store.ignore_dividends(&[second.key]).unwrap();
    store.ignore_dividends(&[second.key]).unwrap();
    assert_eq!(proposed(&store), []);
    assert_eq!(store.incomes(Scope::Portfolio).unwrap(), []);
}

#[test]
fn two_devices_give_a_confirmed_dividend_the_same_identifier() {
    let ids = [(); 2].map(|()| {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let id = |kind: u32| format!("00000000-0000-400{kind}-8000-000000000001");
        let (mut broker, mut share) = (account("A"), common::asset("S", Currency::Eur));
        (broker.id, share.id) = (id(1).parse().unwrap(), id(2).parse().unwrap());
        store.add_account(&broker).unwrap();
        store.add_asset(&share).unwrap();
        let purchase = buy(&broker, &share, "2024-01-02", "10", "100");
        store.add_transaction(&purchase).unwrap();
        store.link_asset(share.id, &listing("SHR")).unwrap();
        let dividends = [("2024-03-05", "0.5"), ("2024-03-06", "0.5")];
        update(&mut store, &share, &dividends, &[]);
        let received = store.proposed_dividends().unwrap();
        let received: Vec<_> = received.iter().map(accept).collect();
        store.confirm_dividends(&received).unwrap();
        store.incomes(Scope::Portfolio).unwrap()
    });
    assert_eq!(ids[0], ids[1]);
    assert_ne!(ids[0][0].id, ids[0][1].id);
}

#[test]
fn what_is_reported_can_change_until_it_is_confirmed() {
    let (mut store, _, asset) = linked();
    let days = [
        ("2024-03-05", "0.5"),
        ("2024-06-05", "0.6"),
        ("2024-06-26", "0.1"),
    ];
    update(&mut store, &asset, &days, &[]);
    // The next update only asks for the last week. What it no longer reports there is gone.
    update(&mut store, &asset, &[("2024-06-25", "0.2")], &[]);
    let expected = [
        row("2024-03-05", "10", "5"),
        row("2024-06-05", "10", "6"),
        row("2024-06-25", "10", "2"),
    ];
    assert_eq!(proposed(&store), expected);

    // An answer holds for the date the source corrects, but not for the next weekly dividend.
    let last = store.proposed_dividends().unwrap()[2];
    store.ignore_dividends(&[last.key]).unwrap();
    update(&mut store, &asset, &[("2024-06-27", "0.2")], &[]);
    assert_eq!(proposed(&store), expected[..2]);
    let weekly = [("2024-06-25", "0.2"), ("2024-06-27", "0.2")];
    update(&mut store, &asset, &weekly, &[]);
    assert_eq!(proposed(&store)[2], row("2024-06-27", "10", "2"));
}

#[test]
fn the_link_decides_what_is_reported() {
    let (mut store, broker, asset) = linked();
    let dividends = [("2024-03-05", "0.5"), ("2024-06-05", "0.6")];
    update(&mut store, &asset, &dividends, &[]);
    let first = store.proposed_dividends().unwrap()[0];
    store.confirm_dividends(&[accept(&first)]).unwrap();
    // Without a source, what it reported stays, like its prices.
    store.unlink_asset(asset.id).unwrap();
    assert_eq!(proposed(&store).len(), 1);
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    assert_eq!(proposed(&store).len(), 1);
    // Another listing starts again, and the answers still hold.
    store.link_asset(asset.id, &listing("SHR.PA")).unwrap();
    assert_eq!(proposed(&store), []);
    update(
        &mut store,
        &asset,
        &[("2024-03-06", "0.5"), dividends[1]],
        &[],
    );
    assert_eq!(proposed(&store), [row("2024-06-05", "10", "6")]);

    // Amounts in another currency mean nothing any more.
    store.unlink_asset(asset.id).unwrap();
    let mut changed = asset.clone();
    changed.currency = Currency::Eur;
    store.update_asset(&changed).unwrap();
    assert_eq!(proposed(&store), []);

    // Nothing is left of a deleted asset.
    for income in store.incomes(Scope::Portfolio).unwrap() {
        store.delete_income(income.id).unwrap();
    }
    for transaction in store.transactions(Scope::Portfolio).unwrap() {
        store.delete_transaction(transaction.id).unwrap();
    }
    store.delete_asset(asset.id).unwrap();
    store.delete_account(broker.id).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join("copy");
    store.back_up(&copy).unwrap();
    let file = std::fs::File::open(copy).unwrap();
    portfolio_core::Backup::read(file, folder.path()).unwrap();
}

#[test]
fn a_dividend_entered_by_hand_raises_a_doubt() {
    let (mut store, broker, asset) = linked();
    let dividends = [("2024-02-05", "0.5"), ("2024-05-06", "0.6")];
    update(&mut store, &asset, &dividends, &[]);
    let mut of_asset = interest(&broker, "2024-05-08", "5", "1");
    of_asset.kind = IncomeKind::Interest(Some(asset.id));
    store.add_income(&of_asset).unwrap();
    let doubts = |store: &Store| {
        let proposed = store.proposed_dividends().unwrap().into_iter();
        proposed.map(|p| p.entered).collect::<Vec<_>>()
    };
    assert_eq!(doubts(&store), [None, None]);
    // Paid weeks after the ex-dividend date.
    let by_hand = dividend(&broker, &asset, "2024-05-30", "6", "0");
    store.add_income(&by_hand).unwrap();
    assert_eq!(doubts(&store), [None, Some(date("2024-05-30"))]);
    assert_eq!(store.proposed_dividends().unwrap()[1].usual_tax, None);
}

#[test]
fn a_file_from_before_asks_once_for_past_dividends() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("../src/schema_3.sql"),
        include_str!("files/written-by-schema-3.sql"),
        "PRAGMA user_version = 3",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let mut store = Store::open(&path, clock()).unwrap();
    let (&share, _) = store.links().unwrap().first_key_value().unwrap();
    let share = store.asset(share).unwrap();
    store.set_price(&price(&share, "2025-07-10", "1")).unwrap();
    let today = date("2025-12-31");
    let request = store.price_request(share.id, today).unwrap().unwrap();
    // The same request goes back to the first purchase, instead of the last days only.
    assert_eq!(request.from(), date("2025-02-28"));
    let before = store.prices(share.id).unwrap();
    let closes = before.iter().map(|point| (point.date, point.price));
    let history = PriceHistory {
        closes: closes.collect(),
        dividends: [(date("2025-05-12"), Amount::new(dec("0.25")).unwrap())].into(),
        splits: vec![split(&share, "2025-06-16", 4, 1)],
        only_current: None,
    };
    let recorded = store.record_prices(&request, &history).unwrap();
    assert_eq!(recorded, Recorded::Saved);
    assert_eq!(store.prices(share.id).unwrap(), before);
    // 4 and 10 units, before the split of 4 for 1.
    let expected = [row("2025-05-12", "40", "10"), row("2025-05-12", "16", "4")];
    let mut found = proposed(&store);
    found.sort();
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(found, expected);
    drop(store);

    let mut store = Store::open(&path, clock()).unwrap();
    let request = store.price_request(share.id, today).unwrap().unwrap();
    assert!(request.from() > date("2025-12-20"));

    // CoinGecko reports none: its coins are not asked again.
    let coin = Listing {
        source: Source::CoinGecko,
        symbol: Name::new("coin").unwrap(),
    };
    store.link_asset(share.id, &coin).unwrap();
    let request = store.price_request(share.id, today).unwrap().unwrap();
    let recorded = store.record_prices(&request, &history).unwrap();
    assert_eq!(recorded, Recorded::Saved);
    drop(store);
    let raw = Connection::open(&path).unwrap();
    raw.execute("UPDATE market_link SET with_dividends = 0", [])
        .unwrap();
    let store = Store::open(&path, clock()).unwrap();
    let request = store.price_request(share.id, today).unwrap().unwrap();
    assert!(request.from() > date("2025-12-20"));
}

#[test]
fn an_imported_dividend_was_already_confirmed() {
    let (mut store, broker, asset) = linked();
    let dividends = [("2024-03-05", "0.5")];
    update(&mut store, &asset, &dividends, &[]);
    let confirmed = accept(&store.proposed_dividends().unwrap()[0]);
    store
        .confirm_dividends(std::slice::from_ref(&confirmed))
        .unwrap();

    // The file has no links, and no answers.
    let export = store.export(Format::Json).unwrap();
    let file = ImportFile::read(export.as_bytes(), Layout::default()).unwrap();
    let mut copy = Store::open_in_memory(clock()).unwrap();
    let plan = copy.plan_import(&file, &Choices::default()).unwrap();
    copy.import(&plan).unwrap();
    copy.link_asset(asset.id, &listing("SHR")).unwrap();
    update(&mut copy, &asset, &dividends, &[]);
    assert_eq!(proposed(&copy), []);

    // Deleted without an answer, it is proposed again and can be confirmed again.
    let income = copy.incomes(Scope::Account(broker.id)).unwrap()[0].id;
    let (id, name) = (TagId::random(), TagName::new("Fund").unwrap());
    copy.add_tag(&Tag { id, name }).unwrap();
    copy.set_tags(TagTarget::Income(income), &[id]).unwrap();
    copy.delete_income(income).unwrap();
    assert!(copy.tags_by_record().unwrap().incomes.is_empty());
    assert_eq!(proposed(&copy).len(), 1);
    copy.confirm_dividends(&[confirmed]).unwrap();
    assert_eq!(copy.incomes(Scope::Portfolio).unwrap().len(), 1);
    // With the tags it had.
    assert_eq!(copy.tags_by_record().unwrap().incomes[&income], [id]);
}

#[test]
fn a_dividend_never_proposed_cannot_be_confirmed() {
    let (mut store, broker, asset) = linked();
    let key = DividendKey {
        account: broker.id,
        asset: asset.id,
        ex_date: date("2024-03-05"),
    };
    let received = ReceivedDividend {
        owed: false,
        key,
        date: key.ex_date,
        payment: dividend(&broker, &asset, TODAY, "5", "0").payment,
        currency: Currency::Usd,
        note: None,
    };
    assert!(matches!(
        store.confirm_dividends(&[received]),
        Err(Error::NotFound("reported_dividend"))
    ));
    assert!(matches!(
        store.ignore_dividends(&[key]),
        Err(Error::NotFound("reported_dividend"))
    ));
}

#[test]
fn a_dividend_of_units_sold_short_is_owed() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Usd);
    let sale = short_sell(&account, &asset, "2024-01-02", "10", "100");
    store.add_transaction(&sale).unwrap();
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    let back = buy_back(&account, &asset, "2024-04-10", "10", "100");
    store.add_transaction(&back).unwrap();
    // The first day of the sale is too late to be owed it, and nothing is owed any more in May.
    let dividends = [
        ("2024-01-02", "1"),
        ("2024-02-05", "0.5"),
        ("2024-03-05", "0.6"),
        ("2024-05-06", "0.5"),
    ];
    update(&mut store, &asset, &dividends, &[]);
    let expected = [row("2024-02-05", "10", "5"), row("2024-03-05", "10", "6")];
    assert_eq!(proposed(&store), expected);
    let proposals = store.proposed_dividends().unwrap();
    assert!(proposals.iter().all(|proposal| proposal.owed));

    // It is recorded as what it is: a cost, not an income.
    let mut wrong = accept(&proposals[0]);
    wrong.owed = false;
    let refused = store.confirm_dividends(&[wrong]);
    assert!(matches!(refused, Err(Error::NotFound(_))));
    store.confirm_dividends(&[accept(&proposals[0])]).unwrap();
    let incomes = store.incomes(Scope::Portfolio).unwrap();
    assert_eq!(incomes[0].kind, IncomeKind::OwedDividend(asset.id));
    assert_eq!(proposed(&store), expected[1..]);

    // One entered by hand is recognised, but not a dividend received or a borrowing fee.
    for (kind, found) in [
        (IncomeKind::BorrowFee(asset.id), false),
        (IncomeKind::Dividend(asset.id), false),
        (IncomeKind::OwedDividend(asset.id), true),
    ] {
        let entered = paid(&account, kind, "2024-03-07", "6");
        store.add_income(&entered).unwrap();
        let proposal = store.proposed_dividends().unwrap().remove(0);
        assert_eq!(proposal.entered.is_some(), found, "{kind:?}");
    }
}
