//! Files of other applications, and our own, brought into a portfolio.
#![cfg(test)]

mod common;
#[path = "common/costs.rs"]
mod costs;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/received.rs"]
mod received;
#[path = "common/short.rs"]
mod short;

use std::{collections::BTreeMap, time::Instant};

use jiff::ToSpan;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item};
use portfolio_core::{
    AutomaticBackups, Clock, Error, MAX_TAG_NAME, MAX_TAGS, MAX_TAGS_PER_RECORD, NoteTarget,
    Period, Reason, Scope, Store, Tag, TagId, TagName, TagTarget,
    domain::{AccountId, Amount, AssetKind, Currency, IncomeKind, ItemKind, Name, Transaction},
    exchange::{
        Choices, DateOrder, DecimalSign, Detected, EventKind, Field, Format, ImportFile, Layout,
        Meaning, Plan, ShownRow, Target,
    },
};
use received::{dividend, interest};
use short::{buy_back, short_sell};

/// Two years later than [`clock`]: after the dates of the files below.
fn later() -> Clock {
    let clock = clock();
    Box::new(move || clock().checked_add((24 * 731).hours()).unwrap())
}

fn empty() -> Store {
    Store::open_in_memory(later()).unwrap()
}

fn read(text: &str) -> ImportFile {
    ImportFile::read(text.as_bytes(), Layout::default()).unwrap()
}

/// What the file suggests, with what the tests below would choose for the rest.
fn choices(file: &ImportFile) -> Choices {
    Choices {
        account_name: Some("Broker".to_owned()),
        currency: Some(Currency::Eur),
        default_asset_kind: Some(AssetKind::Stock),
        ..file.proposed_choices()
    }
}

/// The status of every row, with the reason of the refused ones.
fn statuses(plan: &Plan) -> Vec<String> {
    let rows = plan.rows(None, 0, usize::MAX);
    rows.iter().map(status).collect()
}

fn status(row: &ShownRow) -> String {
    let Some(refusal) = row.refusal else {
        return row.status.to_owned();
    };
    let field = refusal.field.map_or("", Field::code);
    format!("{} {field}", refusal.cause.code())
        .trim()
        .to_owned()
}

/// Plans a table with the choices above.
fn plan(store: &Store, text: &str) -> Plan {
    let file = read(text);
    store.plan_import(&file, &choices(&file)).unwrap()
}

/// Imports a table and returns what the portfolio has afterwards.
fn import(text: &str) -> Vec<Transaction> {
    let mut store = empty();
    let plan = plan(&store, text);
    assert!(
        statuses(&plan).iter().all(|status| status == "add"),
        "{:?}",
        statuses(&plan)
    );
    store.import(&plan).unwrap();
    store.transactions(Scope::Portfolio).unwrap()
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }

    fn one_of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[usize::try_from(self.roll(all.len() as u64)).unwrap()]
    }

    /// Above zero, with up to nine decimals and zeros at its end.
    fn amount(&mut self) -> String {
        let decimals = usize::try_from(self.roll(10)).unwrap();
        let fraction = format!("{:09}", self.roll(1_000_000_000));
        format!("{}.{}", self.roll(5000) + 1, &fraction[..decimals])
            .trim_end_matches('.')
            .to_owned()
    }

    fn day(&mut self) -> String {
        format!(
            "20{}-{:02}-{:02}",
            20 + self.roll(5),
            self.roll(12) + 1,
            self.roll(28) + 1
        )
    }
}

const TEXTS: [&str; 10] = [
    "Plain",
    "=1+1",
    "'quoted",
    "a;b,c|",
    "\"x\"",
    "two\nlines",
    "\u{e9}t\u{e9} \u{20ac}",
    "-5",
    "0012",
    "'=x",
];

/// A portfolio with everything a file can hold.
fn random_portfolio(seed: u64) -> Store {
    let mut dice = Dice(seed);
    let mut store = empty();
    // The same names twice: only their identifiers tell them apart.
    let accounts = ["Broker", "=Bank;", "Broker"].map(account);
    accounts
        .iter()
        .for_each(|account| store.add_account(account).unwrap());
    let assets = [
        ("World, \"A\"", Currency::Eur),
        ("-Share", Currency::Usd),
        ("-Share", Currency::Eur),
    ];
    let mut assets = assets.map(|(name, currency)| asset(name, currency));
    assets[1].symbol = Some(Name::new("@SHR").unwrap());
    assets[2].symbol = None;
    assets
        .iter()
        .for_each(|asset| store.add_asset(asset).unwrap());
    for day in ["2021-03-01", "2023-06-15"] {
        let numerator = u32::try_from(dice.roll(5) + 1).unwrap();
        store
            .set_split(&split(&assets[0], day, numerator, 3))
            .unwrap();
    }
    for _ in 0..30 {
        let (account, asset) = (dice.one_of(&accounts), dice.one_of(&assets));
        let mut trade = buy(account, asset, &dice.day(), &dice.amount(), &dice.amount());
        if dice.roll(3) == 0 {
            let make = dice.one_of(&[sell, short_sell, buy_back]);
            trade = make(account, asset, &dice.day(), "0.5", &dice.amount());
        }
        trade.fee = Amount::new(dec(&dice.amount())).unwrap();
        trade.fee_currency = *dice.one_of(&[Currency::Eur, Currency::Usd]);
        trade.price_currency = *dice.one_of(&[Currency::Eur, Currency::Usd]);
        trade.time = (dice.roll(2) == 0).then(|| "00:00".parse().unwrap());
        trade.note = Some((*dice.one_of(&TEXTS)).to_owned());
        // Some would sell more than held.
        let _ = store.add_transaction(&trade);
    }
    for _ in 0..10 {
        let account = dice.one_of(&accounts);
        let gross = dice.amount();
        let mut paid = dividend(account, dice.one_of(&assets), &dice.day(), &gross, "0.10");
        if dice.roll(2) == 0 {
            paid = interest(account, &dice.day(), &gross, "0");
        } else if dice.roll(3) == 0 {
            let asset = dice.one_of(&assets).id;
            let kinds = [
                IncomeKind::BorrowFee(asset),
                IncomeKind::OwedDividend(asset),
            ];
            paid = costs::paid(account, *dice.one_of(&kinds), &dice.day(), &gross);
        }
        paid.note = Some((*dice.one_of(&TEXTS)).to_owned());
        store.add_income(&paid).unwrap();
        let kind = *dice.one_of(&["balance", "deposit", "withdrawal"]);
        let sign = if kind == "balance" { "-" } else { "" };
        let amount = format!("{sign}{} USD", dice.amount());
        // Two balances cannot have the same day.
        let _ = store.add_cash(&[cash(account, kind, &dice.day(), &amount)]);
    }
    let mut home = item("+Home", ItemKind::RealEstate, Currency::Usd);
    home.note = Some("two\nlines".to_owned());
    add_item(
        &mut store,
        &home,
        &[("2021-01-01", "200000.00"), ("2022-01-01", "210000")],
    );
    add_item(
        &mut store,
        &item("+Home", ItemKind::Loan, Currency::Eur),
        &[("2021-01-01", "9")],
    );
    store
}

/// All results, with the same prices and rates in both portfolios.
fn results(store: &mut Store) -> String {
    for (number, asset) in store.assets().unwrap().iter().enumerate() {
        let close = format!("1{number}.37");
        store
            .set_price(&price(asset, "2020-01-01", &close))
            .unwrap();
    }
    store
        .set_exchange_rate(&rate("2020-01-01", "1.0987"))
        .unwrap();
    let period = Period::new(date("2020-01-01"), date("2025-06-30")).unwrap();
    let performance = store
        .performance(Scope::Portfolio, period, Currency::Eur)
        .unwrap();
    let worth = store
        .net_worth(Scope::Portfolio, date("2025-06-30"), Currency::Eur)
        .unwrap();
    format!("{performance:?} {worth:?}")
}

#[test]
fn an_export_gives_the_same_portfolio_again_exactly() {
    for seed in 0..40 {
        let mut source = random_portfolio(seed);
        let whole = source.export(Format::Json).unwrap();
        let figures = results(&mut source);
        for format in [Format::Csv, Format::CsvFrench, Format::Json] {
            let file = read(&source.export(format).unwrap());
            let mut copy = empty();
            // Nothing to choose: the file tells everything.
            let choices = file.proposed_choices();
            let plan = copy.plan_import(&file, &choices).unwrap();
            assert_eq!(
                plan.counts().keys().copied().collect::<Vec<_>>(),
                ["add"],
                "{seed}"
            );
            copy.import(&plan).unwrap();
            assert_eq!(
                copy.export(Format::Json).unwrap(),
                whole,
                "{seed} {format:?}"
            );
            assert_eq!(results(&mut copy), figures, "{seed} {format:?}");

            // The same file has nothing more to add.
            let again = copy.plan_import(&file, &choices).unwrap();
            assert_eq!(
                again.counts().keys().copied().collect::<Vec<_>>(),
                ["present"]
            );
            assert!(again.new_accounts.is_empty() && again.new_assets.is_empty());
            copy.import(&again).unwrap();
            assert_eq!(copy.export(Format::Json).unwrap(), whole);
        }
    }
}

#[test]
fn an_export_brings_what_has_no_event_and_what_was_deleted() {
    let mut store = empty();
    let (broker, share) = add_holding(&mut store, Currency::Usd);
    let purchase = buy(&broker, &share, "2024-01-02", "1", "10");
    store.add_transaction(&purchase).unwrap();
    store.add_account(&account("Unused")).unwrap();
    let export = store.export(Format::Json).unwrap();
    store.delete_transaction(purchase.id).unwrap();
    store.delete_asset(share.id).unwrap();

    let file = read(&export);
    let plan = store.plan_import(&file, &Choices::default()).unwrap();
    assert_eq!((plan.new_accounts.len(), plan.new_assets.len()), (0, 1));
    store.import(&plan).unwrap();
    assert_eq!(store.export(Format::Json).unwrap(), export);

    // What was changed since stays as it is.
    let changed = Transaction {
        note: Some("mine".to_owned()),
        ..purchase
    };
    store.update_transaction(&changed).unwrap();
    let plan = store.plan_import(&file, &Choices::default()).unwrap();
    assert_eq!(statuses(&plan), ["different"]);
    let mut other = empty();
    let plan = other.plan_import(&file, &Choices::default()).unwrap();
    other.import(&plan).unwrap();
    assert_eq!(other.accounts().unwrap().len(), 2);
}

#[test]
fn tables_of_many_shapes_give_the_same_trades() {
    let expected = |trades: &[Transaction]| {
        let texts = trades.iter().map(|trade| {
            let (quantity, price) = (trade.quantity.get(), trade.unit_price.get());
            let (kind, fee) = (trade.kind.code(), trade.fee.get());
            let numbers = [quantity, price, fee].map(|number| number.normalize().to_string());
            format!("{} {kind} {}", trade.date, numbers.join(" "))
        });
        texts.collect::<Vec<_>>()
    };
    let same = ["2024-01-15 buy 1200 10.5 1.99", "2024-03-02 sell 200 11 0"];
    for text in [
        "Date;Op\u{e9}ration;Libell\u{e9};Qt\u{e9};Cours;Frais\n15/01/2024;Achat;Soci\u{e9}t\u{e9};1 200;10,50 \u{20ac};1,99\n02/03/2024;Vente;Soci\u{e9}t\u{e9};200;11,00 \u{20ac};\n",
        "Date,Type,Symbol,Quantity,Price,Commission\n2024-01-15,BUY,ABC,\"1,200\",10.5,-1.99\n2024-03-02,SELL,ABC,-200,11,0\n",
        "Trade date\tSide\tTicker\tShares\tUnit price\tFees\n01/15/2024\tbuy\tABC\t1200\t$10.50\t$1.99\n03/02/2024\tsell\tABC\t200\t$11.00\t\n",
        "Account 1\nExported 2024-04-01\n\nDate|Type|Name|Quantity|Price|Fee\n\n2024-01-15T09:00:00|Buy|\"A\nB\"|1200|10.50|1.99\n2024-03-02|Sell|\"A\nB\"|200|11|\n",
        // Without a price, it is the total by unit.
        "date;type;isin;quantity;total;fee\n2024-01-15;buy;FR0000000000;1200;-12600;1,99\n2024-03-02;sell;FR0000000000;200;2200;0\n",
    ] {
        assert_eq!(expected(&import(text)), same, "{text}");
    }
    // An older spreadsheet of Western Europe, and one that writes in UTF-16.
    let text = "Date;Type;Libell\u{e9};Qt\u{e9};Cours;Frais\n15/01/2024;Achat;\u{c9}nergie;1200;10,5;1,99\n02/03/2024;Vente;\u{c9}nergie;200;11;\n";
    let western: Vec<u8> = text
        .chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap())
        .collect();
    let utf16 = [0xfeff].into_iter().chain(text.encode_utf16());
    let utf16: Vec<u8> = utf16.flat_map(u16::to_le_bytes).collect();
    for content in [western, utf16] {
        let file = ImportFile::read(&content, Layout::default()).unwrap();
        let mut store = empty();
        store
            .import(&store.plan_import(&file, &choices(&file)).unwrap())
            .unwrap();
        assert_eq!(
            expected(&store.transactions(Scope::Portfolio).unwrap()),
            same
        );
        assert_eq!(store.assets().unwrap()[0].name.as_str(), "\u{c9}nergie");
    }
}

/// The README tells to try this file.
#[test]
fn the_documented_example_only_asks_what_it_does_not_tell() {
    let file = read(include_str!("../../../docs/exemples/courtier.csv"));
    let mut store = empty();
    let mut choices = file.proposed_choices();
    let plan = store.plan_import(&file, &choices).unwrap();
    // The row of the totals has no date, so it raises no question.
    assert_eq!(plan.untold, [Field::Account, Field::AssetKind].into());
    choices.account_name = Some("Courtier".to_owned());
    choices.default_asset_kind = Some(AssetKind::Stock);
    choices.kinds = [("virement".to_owned(), Meaning::Transfer)].into();
    let plan = store.plan_import(&file, &choices).unwrap();
    let expected = ["add", "add", "add", "add", "add", "invalid date"];
    assert_eq!(statuses(&plan), expected);
    store.import(&plan).unwrap();
    assert_eq!(store.assets().unwrap().len(), 2);
    assert_eq!(store.cash_entries(Scope::Portfolio).unwrap().len(), 1);
}

#[test]
fn every_refused_row_has_its_line_and_its_reason() {
    let text = "date;type;asset;quantity;price;amount;currency;fee;tax
2024-01-02;buy;Share;10;5;;;;
;buy;Share;10;5;;;;
2024-02-30;buy;Share;10;5;;;;
2024-01-02;swap;Share;10;5;;;;
2024-01-02;;Share;10;5;;;;
2024-01-02;buy;;10;5;;;;
2024-01-02;buy;Share;;5;;;;
2024-01-02;buy;Share;0;5;;;;
2024-01-02;buy;Share;-1;5;;;;
2024-01-02;buy;Share;ten;5;;;;
2024-01-02;buy;Share;1;;;;;
2024-01-02;buy;Share;1;-5;;;;
2024-01-02;buy;Share;1;5;;GBP;;
2024-01-02;buy;Share;1;5 $;;EUR;;
2024-01-02;buy;Share;1000000000;1000000000;;;;
2024-01-02;buy;Share;1;5;;;;;x
2024-01-03;dividend;Share;;;2;;;3
2024-01-03;dividend;Share;;;-2;;;
2024-01-03;deposit;;;;-2;;;
2024-01-03;sell;Share;11;5;;;;
Total;;;;;55;;;
";
    let store = empty();
    let plan = plan(&store, text);
    let expected = [
        "add",
        "missing date",
        "invalid date",
        "invalid type",
        "missing type",
        "missing asset",
        "missing quantity",
        "invalid quantity",
        "sign quantity",
        "invalid quantity",
        "missing price",
        "sign price",
        "invalid currency",
        "invalid currency",
        "too_large",
        "too_many_cells",
        "tax_above_gross",
        "sign amount",
        "sign amount",
        "oversell",
        "invalid date",
    ];
    assert_eq!(statuses(&plan), expected);
    let refused = plan.rows(Some("refused"), 18, 5);
    let numbers: Vec<_> = refused.iter().map(|row| row.number).collect();
    assert_eq!(numbers, [21, 22]);
    assert_eq!(plan.counts()["refused"], 20);
    // Only what the added row needs is created.
    assert_eq!((plan.new_accounts.len(), plan.new_assets.len()), (1, 1));
}

#[test]
fn what_can_be_read_in_two_ways_is_asked() {
    let text = "date;type;symbol;quantity;price
03/04/2024;buy;ABC;1,234;5
04/05/2024;buy;ABC;2;5
";
    let file = read(text);
    let mut store = empty();
    let mut choices = choices(&file);
    let plan = store.plan_import(&file, &choices).unwrap();
    let asked = (Detected::Ambiguous, Detected::Ambiguous);
    assert_eq!((plan.dates, plan.numbers), asked);
    assert_eq!(statuses(&plan), ["ambiguous date", "ambiguous date"]);
    choices.dates = Some(DateOrder::MonthFirst);
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["ambiguous quantity", "add"]);
    choices.numbers = Some(DecimalSign::Point);
    let plan = store.plan_import(&file, &choices).unwrap();
    store.import(&plan).unwrap();
    let trades = store.transactions(Scope::Portfolio).unwrap();
    assert_eq!(trades[0].date, date("2024-03-04"));
    assert_eq!(trades[0].quantity.get(), dec("1234"));

    // These choices, remembered, do not fit a file that tells the contrary.
    let told = "date;type;symbol;quantity;price
03/04/2024;buy;ABC;1,234;5
31/05/2024;buy;ABC;2,5;5
";
    let plan = store.plan_import(&read(told), &choices).unwrap();
    let rows = plan.rows(None, 0, 2);
    let shown = format!("{rows:?}");
    assert!(shown.contains("2024-04-03") && shown.contains("\"1.234\""));
    assert_eq!(statuses(&plan), ["add", "add"]);
}

/// Numbers and their currencies, as they are recorded.
fn money(trade: &Transaction) -> String {
    let (price, fee) = (trade.unit_price.get(), trade.fee.get());
    let (of_price, of_fee) = (trade.price_currency.code(), trade.fee_currency.code());
    format!("{price} {of_price} {fee} {of_fee}")
}

#[test]
fn each_amount_keeps_the_currency_the_file_gives_it() {
    // The default currency is the euro.
    for (text, expected) in [
        (
            "Date;Type;ISIN;Quantit\u{e9};Cours (USD);Frais (EUR)\n15/01/2024;Achat;US0;10;100,50;1,99",
            "100.50 USD 1.99 EUR",
        ),
        // The total is what the account paid.
        (
            "Date;Type;ISIN;Quantit\u{e9};Cours;Devise;Montant;Frais\n15/01/2024;Achat;US0;10;100,50;USD;-920 \u{20ac};1,99 \u{20ac}",
            "100.50 USD 1.99 EUR",
        ),
        (
            "Date;Type;ISIN;Quantit\u{e9};Total $;Frais\n15/01/2024;Achat;US0;10;1005;0",
            "100.5 USD 0 USD",
        ),
    ] {
        assert_eq!(money(&import(text)[0]), expected, "{text}");
    }
    let refused = "date;type;asset;amount;tax;asset_kind;asset_currency
2024-01-15;dividend;Share;10 \u{20ac};1 $;;
2024-01-15;value;Home;10 $;;real_estate;EUR
";
    assert_eq!(statuses(&plan(&empty(), refused)), ["invalid currency"; 2]);
}

#[test]
fn what_is_perhaps_misread_waits_for_the_user() {
    let text = "Date;Type;Titre;Quantit\u{e9};Cours;Montant;Frais;Tax
15/01/2024;Achat;S;10;100;-1 001,99;1,99;
15/01/2024;Achat;S;10;100;1 003,00;;3
15/01/2024;Achat;S;10;100;915,00;1,99;
15/01/2024;Achat;S;10;100 \u{20ac};915 $;1,99;
15/01/2024;Achat;S;10;100;10,00;;
15/01/2024;Achat;S;0,3;0,1;0,03;0;0
15/01/2024;Achat;S;1;1;;;2
15/01/2024;Dividende;S;;;10;1;2
15/01/2024;Achat;S;1;1;;n/a;
02/01/2026;Achat;S;1;1;;;
03/01/2026;Achat;S;1;1;;;
";
    let file = read(text);
    let store = empty();
    let mut choices = choices(&file);
    let found = store.plan_import(&file, &choices).unwrap();
    let expected = [
        "add",
        "unused tax",
        "mismatch amount",
        "add",
        "mismatch amount",
        "add",
        "unused tax",
        "unused fee",
        "invalid fee",
        "add",
        "future date",
    ];
    assert_eq!(statuses(&found), expected);
    assert_eq!(found.counts()["doubtful"], 6);
    assert!(found.rows(Some("doubtful"), 0, 9)[0].is_optional);

    choices.rows = [(4, true), (6, false)].into();
    let some = store.plan_import(&file, &choices).unwrap();
    assert_eq!(some.counts()["doubtful"], 4);
    choices.doubtful = true;
    let all = store.plan_import(&file, &choices).unwrap();
    let expected = [("add", 9), ("left_out", 1), ("refused", 1)];
    assert_eq!(all.counts(), expected.into());
}

#[test]
fn what_was_entered_with_another_date_or_price_waits_for_the_user() {
    let mut store = empty();
    let (broker, share) = add_holding(&mut store, Currency::Eur);
    for (day, price) in [("2024-01-10", "5"), ("2024-02-10", "5")] {
        let trade = buy(&broker, &share, day, "7", price);
        store.add_transaction(&trade).unwrap();
    }
    let paid = dividend(&broker, &share, "2024-03-01", "10", "0");
    store.add_income(&paid).unwrap();
    store
        .add_cash(&[cash(&broker, "deposit", "2024-01-01", "100 EUR")])
        .unwrap();
    store
        .set_split(&split(&share, "2024-06-10", 10, 1))
        .unwrap();
    let text = "date;type;account;symbol;quantity;price;amount;split_from;split_to
2024-01-08;buy;Broker;TEST;7;5;;;
2024-01-11;buy;Broker;TEST;7;5.02;;;
2024-01-10;buy;Broker;TEST;8;5;;;
2024-01-10;buy;Other;TEST;7;5;;;
2024-02-10;buy;Broker;TEST;7;5;;;
2024-02-11;buy;Broker;TEST;7;5;;;
2024-03-15;dividend;Broker;TEST;;;8.5;;
2024-04-15;dividend;Broker;TEST;;;8.5;;
2024-01-02;deposit;Broker;;;;100;;
2024-01-05;deposit;Broker;;;;100;;
2024-06-07;split;;TEST;;;;1;10
2024-06-08;split;;TEST;;;;1;2
";
    let expected = [
        // Only the nearest one can be the one that is there.
        "add",
        "similar date",
        "add",
        "add",
        "duplicate",
        "add",
        "similar date",
        "add",
        "similar date",
        "add",
        "similar date",
        "add",
    ];
    assert_eq!(statuses(&plan(&store, text)), expected);
}

#[test]
fn says_what_the_file_does_not_tell() {
    let store = empty();
    let file = read("When,Security,Number,Price\n2024-01-02,Share,-2,5\n2024-01-01,Share,3,5\n");
    let mut choices = file.proposed_choices();
    let found = [(Field::Asset, 1), (Field::Price, 3)];
    assert_eq!(choices.columns, found.into());
    choices.columns.insert(Field::Date, 0);
    choices.columns.insert(Field::Quantity, 2);
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(plan.untold, [Field::Kind].into());
    choices.default_kind = Some(Meaning::Trade);
    let plan = store.plan_import(&file, &choices).unwrap();
    let untold = [
        Field::Kind,
        Field::Account,
        Field::Currency,
        Field::AssetKind,
    ];
    assert_eq!(plan.untold, untold.into());
    assert_eq!(
        statuses(&plan),
        ["missing asset_kind", "missing asset_kind"]
    );
    choices.default_asset_kind = Some(AssetKind::Etf);
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["missing currency", "missing currency"]);
    choices.currency = Some(Currency::Usd);
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["missing account", "missing account"]);
    choices.account_name = Some(" New\u{202e} ".to_owned());
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["add", "add"]);
    assert_eq!(plan.new_accounts[0].name.as_str(), "New");
    assert_eq!(plan.new_assets[0].kind, AssetKind::Etf);
}

#[test]
fn finds_the_accounts_and_assets_of_the_portfolio() {
    let mut store = empty();
    let (broker, mut share) = add_holding(&mut store, Currency::Eur);
    share.symbol = Some(Name::new("FR0000000001").unwrap());
    store.update_asset(&share).unwrap();
    let mut fund = asset("Fund", Currency::Eur);
    fund.symbol = Some(Name::new("FND").unwrap());
    store.add_asset(&fund).unwrap();
    let text = "date;type;account;isin;symbol;asset;quantity;price
2024-01-01;buy;BROKER;FR0000000001;;Other name;1;5
2024-01-01;buy;broker;;fnd;Anything;1;5
2024-01-01;buy;Broker;;OTHER;Fund;1;5
";
    let file = read(text);
    let mut choices = choices(&file);
    let plan = store.plan_import(&file, &choices).unwrap();
    let targets: Vec<_> = plan
        .assets
        .iter()
        .map(|asset| asset.target.clone())
        .collect();
    let (share, fund) = (share.id.to_string(), fund.id.to_string());
    // The same name with another symbol is another asset.
    assert_eq!(targets, [share.as_str(), &fund, "new"]);
    assert_eq!(plan.accounts.len(), 1);
    assert_eq!(plan.accounts[0].target, broker.id.to_string());
    assert_eq!(statuses(&plan), ["add"; 3]);
    let by_name = "date;type;asset;quantity;price\n2024-01-01;buy;fund;1;5\n";
    assert_eq!(self::plan(&store, by_name).assets[0].target, fund);

    // The user knows better.
    choices
        .assets
        .insert(plan.assets[0].key.clone(), Target::New);
    choices
        .assets
        .insert(plan.assets[1].key.clone(), Target::LeaveOut);
    choices.assets.insert(
        plan.assets[2].key.clone(),
        Target::Existing(fund.parse().unwrap()),
    );
    choices
        .asset_kinds
        .insert(plan.assets[0].key.clone(), AssetKind::Etf);
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["add", "left_out", "add"]);
    let new = &plan.new_assets[0];
    assert_eq!(
        (new.name.as_str(), new.kind),
        ("Other name", AssetKind::Etf)
    );
    assert_eq!(new.symbol.as_ref().map(Name::as_str), Some("FR0000000001"));
    // One that does not exist any more is no choice.
    choices.accounts.insert(
        plan.accounts[0].key.clone(),
        Target::Existing(AccountId::random()),
    );
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(plan.accounts[0].target, broker.id.to_string());
}

#[test]
fn what_looks_the_same_is_left_out_as_many_times_as_it_is_there() {
    let mut store = empty();
    let row = "2024-01-02;buy;Share;1;5\n";
    let text = |times: usize| format!("date;type;asset;quantity;price\n{}", row.repeat(times));
    store.import(&plan(&store, &text(2))).unwrap();
    assert_eq!(statuses(&plan(&store, &text(2))), ["duplicate"; 2]);
    assert_eq!(
        statuses(&plan(&store, &text(3))),
        ["duplicate", "duplicate", "add"]
    );

    let file = read(&text(3));
    let mut choices = choices(&file);
    choices.rows = [(2, true), (4, false)].into();
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["add", "duplicate", "left_out"]);
    let rows = plan.rows(None, 0, 3);
    assert!(rows.iter().all(|row| row.is_optional && row.is_read));
}

#[test]
fn what_an_import_created_is_found_again_under_another_name() {
    let text = "date;type;symbol;quantity;price\n2024-01-02;buy;ABC;1;5\n";
    let mut store = empty();
    let first = plan(&store, text);
    store.import(&first).unwrap();
    let mut asset = store.assets().unwrap().remove(0);
    let created = asset.id.to_string();
    assert_eq!(first.assets[0].created.as_deref(), Some(created.as_str()));
    // As when a source is chosen for it.
    asset.symbol = Some(Name::new("ABC.PA").unwrap());
    store.update_asset(&asset).unwrap();
    assert_eq!(statuses(&plan(&store, text)), ["add"]);
    let file = read(text);
    let mut choices = choices(&file);
    let key = first.assets[0].key.clone();
    choices.assets.insert(key, Target::Existing(asset.id));
    let again = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&again), ["duplicate"]);
    assert_eq!(again.assets[0].created, None);
}

#[test]
fn one_balance_split_or_value_a_day() {
    let mut store = empty();
    let text =
        "date;type;account;asset;amount;currency;split_from;split_to;asset_kind;asset_currency
2024-01-02;balance;Bank;;5;EUR;;;;
2024-01-02;balance;Bank;;6;EUR;;;;
2024-01-02;balance;Bank;;6;USD;;;;
2024-01-02;value;;Home;100;EUR;;;real_estate;EUR
2024-01-02;value;;Home;100;;;;real_estate;EUR
2024-01-02;value;;Home;101;;;;real_estate;EUR
2024-01-03;value;;Home;101;USD;;;real_estate;EUR
2024-01-02;split;;Share;;;1;2;;EUR
2024-01-02;split;;Share;;;1;3;;EUR
2024-01-04;split;;Share;;;0;3;;EUR
";
    let first = plan(&store, text);
    let expected = [
        "add",
        "day_taken",
        "add",
        "add",
        "present",
        "day_taken",
        "invalid currency",
        "add",
        "day_taken",
        "invalid split_from",
    ];
    assert_eq!(statuses(&first), expected);
    store.import(&first).unwrap();
    let again = plan(&store, text);
    let expected = expected.map(|status| if status == "add" { "present" } else { status });
    assert_eq!(statuses(&again), expected);
    assert_eq!(store.manual_items().unwrap().len(), 1);
}

#[test]
fn kinds_can_be_told_and_left_out() {
    let store = empty();
    let text = "date;type;asset;quantity;price;amount
2024-01-02;Ordre;Share;5;1;
2024-01-03;ORDRE;Share;-2;1;
2024-01-04;Virement;;;;100
2024-01-05;virement;;;;-40
2024-01-06;Frais de garde;;;;-1
2024-01-07;Int\u{e9}r\u{ea}ts;Monthly interest;;;1
";
    let file = read(text);
    let mut choices = choices(&file);
    let plan = store.plan_import(&file, &choices).unwrap();
    let found: Vec<_> = plan
        .kinds
        .iter()
        .map(|kind| (kind.key.as_str(), kind.rows))
        .collect();
    assert_eq!(
        found,
        [
            ("ordre", 2),
            ("virement", 2),
            ("frais de garde", 1),
            ("interets", 1)
        ]
    );
    let meanings = [Meaning::Trade, Meaning::Transfer, Meaning::LeaveOut];
    choices.kinds = plan
        .kinds
        .iter()
        .map(|kind| kind.key.clone())
        .zip(meanings)
        .collect();
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(
        statuses(&plan),
        ["add", "add", "add", "add", "left_out", "add"]
    );
    // The label of the interest of an account is no asset.
    assert_eq!(plan.new_assets.len(), 1);
    let mut store = store;
    store.import(&plan).unwrap();
    let kinds: Vec<_> = store.cash_entries(Scope::Portfolio).unwrap();
    let kinds: Vec<_> = kinds.iter().map(|entry| entry.kind.code()).collect();
    assert_eq!(
        kinds,
        [EventKind::Deposit.code(), EventKind::Withdrawal.code()]
    );
}

#[test]
fn sales_need_their_units_with_what_is_there() {
    let mut store = empty();
    let (broker, share) = add_holding(&mut store, Currency::Eur);
    store
        .add_transaction(&buy(&broker, &share, "2024-01-01", "10", "1"))
        .unwrap();
    store
        .add_transaction(&sell(&broker, &share, "2024-06-01", "8", "1"))
        .unwrap();
    let header = "date;type;account;symbol;quantity;price;split_from;split_to\n";
    let planned = |rows: &str| statuses(&plan(&store, &format!("{header}{rows}")));
    // The later sale of the portfolio needs the units too.
    assert_eq!(planned("2024-03-01;sell;Broker;TEST;3;1;;\n"), ["oversell"]);
    assert_eq!(planned("2024-03-01;sell;Broker;TEST;2;1;;\n"), ["add"]);
    let rows = "2024-03-01;sell;Broker;TEST;2;1;;\n2024-03-02;sell;Broker;TEST;1;1;;\n2024-02-01;buy;Broker;TEST;1;1;;\n";
    assert_eq!(planned(rows), ["add"; 3]);
    // So does a split that leaves fewer units.
    assert_eq!(planned("2024-03-01;split;;TEST;;;2;1\n"), ["oversell"]);
    assert_eq!(planned("2024-03-01;split;;TEST;;;1;2\n"), ["add"]);
    assert_eq!(planned("2024-03-01;sell;Other;TEST;1;1;;\n"), ["oversell"]);
}

#[test]
fn the_price_of_a_total_is_exact_or_has_fifteen_digits() {
    let price = |quantity: &str, total: &str, fee: &str, with_fee: bool| {
        let file = read(&format!(
            "date;type;asset;quantity;amount;fee\n2024-01-02;buy;S;{quantity};{total};{fee}\n"
        ));
        let mut choices = choices(&file);
        choices.total_with_fee = with_fee;
        let mut store = empty();
        store
            .import(&store.plan_import(&file, &choices).unwrap())
            .unwrap();
        store.transactions(Scope::Portfolio).unwrap()[0]
            .unit_price
            .get()
            .normalize()
            .to_string()
    };
    assert_eq!(price("8", "100", "1", false), "12.5");
    assert_eq!(price("8", "101", "1", true), "12.5");
    assert_eq!(price("3", "100", "0", false), "33.3333333333333");
    assert_eq!(price("7", "0.01", "0", false), "0.00142857142857143");
    // A net amount is what was paid, with the fee.
    let net =
        import("Date;Type;Titre;Quantit\u{e9};Montant net;Frais\n15/01/2024;Achat;S;8;101;1\n");
    assert_eq!(money(&net[0]), "12.5 EUR 1 EUR");
}

#[test]
fn an_import_makes_a_backup_and_refuses_an_outdated_plan() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut store = Store::open(&path, later()).unwrap();
    let text = "date;type;asset;quantity;price\n2024-01-02;buy;Share;1;5\n";
    let outdated = plan(&store, text);
    store.add_account(&account("Meanwhile")).unwrap();
    assert!(matches!(store.import(&outdated), Err(Error::Outdated)));
    let backups = || AutomaticBackups::of(&path).list().unwrap();
    assert!(backups().is_empty());
    let current = plan(&store, text);
    // Prices are no part of what the plan depends on.
    store.set_exchange_rate(&rate("2024-01-02", "1.1")).unwrap();
    store.import(&current).unwrap();
    assert_eq!(backups()[0].reason, Reason::Import);
    assert!(matches!(store.import(&current), Err(Error::Outdated)));
    assert_eq!(store.transactions(Scope::Portfolio).unwrap().len(), 1);
}

#[test]
fn ten_thousand_rows_take_little_time() {
    let mut text = String::from("date;type;symbol;quantity;price;fee\n");
    for number in 0..10_000 {
        let kind = if number % 4 == 3 { "sell" } else { "buy" };
        let (month, day) = (number / 28 % 12 + 1, number % 28 + 1);
        let year = 1990 + number / 336;
        text += &format!(
            "{day:02}/{month:02}/{year};{kind};S{};1;{number},5;1\n",
            number / 4 % 200
        );
    }
    let start = Instant::now();
    let mut store = empty();
    let first = plan(&store, &text);
    assert_eq!(first.counts(), [("add", 10_000)].into());
    store.import(&first).unwrap();
    let again = plan(&store, &text);
    assert_eq!(again.counts(), [("duplicate", 10_000)].into());
    assert!(start.elapsed().as_secs() < 60);

    // Every row can be at fault for a sale of the portfolio.
    let mut store = empty();
    let (broker, share) = add_holding(&mut store, Currency::Eur);
    store
        .add_transaction(&buy(&broker, &share, "1980-01-01", "10000", "1"))
        .unwrap();
    store
        .add_transaction(&sell(&broker, &share, "2024-06-01", "10000", "1"))
        .unwrap();
    let mut text = String::from("date;type;symbol;quantity;price\n");
    text += &"2020-01-01;sell;TEST;1;1\n".repeat(5000);
    let start = Instant::now();
    assert_eq!(plan(&store, &text).counts(), [("refused", 5000)].into());
    assert!(start.elapsed().as_secs() < 60);
}

#[test]
fn whatever_a_table_says_what_is_planned_can_be_recorded() {
    const CELLS: [&str; 24] = [
        "",
        "",
        "",
        "2024-01-02",
        "03/04/2024",
        "31.12.2023",
        "buy",
        "sell",
        "split",
        "balance",
        "value",
        "dividend",
        "1",
        "1",
        "-3",
        "2,5",
        "1 000 000 000 000 000",
        "0.0000000000000001",
        "99999999999999.99999999999999",
        "EUR",
        "real_estate",
        "stock",
        "A\nB",
        "\u{202e}'=x",
    ];
    const KINDS: [&str; 8] = [
        "buy", "buy", "sell", "split", "trade", "value", "interest", "balance",
    ];
    let header: Vec<_> = Field::ALL.iter().map(|field| field.code()).collect();
    let mut dice = Dice(7);
    let mut added = 0;
    for _ in 0..200 {
        let mut store = empty();
        let mut text = header.join(";");
        for _ in 0..60 {
            let mut cell = |field: &Field| match field {
                Field::Date => format!("2024-01-{:02}", dice.roll(28) + 1),
                Field::Kind => (*dice.one_of(&KINDS)).to_owned(),
                _ if dice.roll(4) == 0 => (*dice.one_of(&CELLS)).to_owned(),
                Field::Account | Field::Symbol => (*dice.one_of(&["A", "B"])).to_owned(),
                Field::Quantity | Field::Price | Field::Amount => dice.amount(),
                Field::SplitFrom | Field::SplitTo => (dice.roll(4) + 1).to_string(),
                Field::AssetKind => "stock".to_owned(),
                _ => String::new(),
            };
            let cells = Field::ALL.map(|field| format!("\"{}\"", cell(&field)));
            text += &format!("\n{}", cells.join(";"));
        }
        let file = read(&text);
        let mut choices = choices(&file);
        choices.numbers = Some(DecimalSign::Point);
        choices.kinds = [("trade".to_owned(), Meaning::Trade)].into();
        choices.columns.remove(&Field::Id);
        choices.doubtful = true;
        let plan = store.plan_import(&file, &choices).unwrap();
        store.import(&plan).unwrap();
        added += plan.counts().get("add").copied().unwrap_or_default();
        results(&mut store);
    }
    assert!(added > 500, "{added}");
}

#[test]
fn a_file_adds_no_uncovered_sale_to_a_portfolio_that_has_one() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut store = Store::open(&path, later()).unwrap();
    let (broker, share) = add_holding(&mut store, Currency::Eur);
    let other = account("Other");
    store.add_account(&other).unwrap();
    store
        .add_transaction(&buy(&broker, &share, "2024-02-01", "5", "1"))
        .unwrap();
    let sale = sell(&broker, &share, "2024-02-02", "5", "1");
    store.add_transaction(&sale).unwrap();
    // What a merge can leave.
    let raw = rusqlite::Connection::open(&path).unwrap();
    let sql = "UPDATE \"transaction\" SET quantity = '8' WHERE kind = 'sell'";
    raw.execute(sql, []).unwrap();

    let table = "date,type,account,asset,quantity,price,currency
2024-02-03,sell,Broker,Share,1,1,EUR
2024-02-03,sell,Other,Share,1,1,EUR
2024-02-04,buy,Broker,Share,2,1,EUR
2024-02-05,sell,Broker,Share,2,1,EUR
";
    let first = plan(&store, table);
    assert_eq!(statuses(&first), ["oversell", "oversell", "add", "add"]);
    store.import(&first).unwrap();

    // What it lacks can come from a file too.
    let second = plan(
        &store,
        "date,type,account,asset,quantity,price,currency
2024-02-01,buy,Broker,Share,3,1,EUR
",
    );
    store.import(&second).unwrap();
    assert_eq!(
        store
            .held_quantity(broker.id, share.id, date("2024-02-06"))
            .unwrap(),
        dec("0")
    );
}

#[test]
fn short_sales_have_words_and_need_what_they_close() {
    // A broker writes what leaves below zero.
    let text = "Date;Op\u{e9}ration;Titre;Quantit\u{e9};Cours;Montant;Frais\n\
        2024-01-10;Vente \u{e0} d\u{e9}couvert;S;-10;100;;2\n\
        2024-01-20;Rachat \u{e0} d\u{e9}couvert;S;4;;-322;2\n\
        2024-01-25;Frais d'emprunt;S;;;-3,50;\n\
        2024-01-26;Dividende d\u{fb};S;;;-5;\n";
    let file = read(text);
    let mut choices = choices(&file);
    choices.total_with_fee = true;
    let mut store = empty();
    let plan = store.plan_import(&file, &choices).unwrap();
    assert_eq!(statuses(&plan), ["add"; 4]);
    store.import(&plan).unwrap();
    let trades = store.transactions(Scope::Portfolio).unwrap();
    let trades = trades.iter().map(|trade| {
        let numbers = [trade.quantity.get(), trade.unit_price.get()];
        (trade.kind.code(), numbers.map(|number| number.normalize()))
    });
    let expected = [
        ("short_sell", ["10", "100"].map(dec)),
        ("buy_back", ["4", "80"].map(dec)),
    ];
    assert_eq!(trades.collect::<Vec<_>>(), expected);
    let costs = store.incomes(Scope::Portfolio).unwrap();
    let costs = costs
        .iter()
        .map(|cost| (cost.kind.code(), cost.payment.gross().get()));
    let expected = [("borrow_fee", dec("3.5")), ("owed_dividend", dec("5"))];
    assert_eq!(costs.collect::<Vec<_>>(), expected);

    // Six are still owed. The second row of each is refused for its reason.
    let header = "date;type;account;asset;currency;quantity;price\n";
    let planned = |rows: &str| {
        let file = read(&format!("{header}{rows}"));
        let choices = file.proposed_choices();
        statuses(&store.plan_import(&file, &choices).unwrap())
    };
    let first = "2024-02-01;buy to cover;Broker;S;EUR;2;80\n";
    for (row, status) in [
        ("2024-02-02;buy back;Broker;S;EUR;5;80\n", "over_buy_back"),
        ("2024-02-02;buy;Broker;S;EUR;1;80\n", "held_and_short"),
        ("2024-02-02;sell;Broker;S;EUR;1;80\n", "oversell"),
        ("2024-02-02;buy back;Broker;S;EUR;4;80\n", "add"),
        ("2024-02-02;sell short;Broker;S;EUR;1;80\n", "add"),
    ] {
        assert_eq!(planned(&format!("{first}{row}")), ["add", status], "{row}");
    }
    // Bought before the short sale of the portfolio: it is the purchase that cannot be.
    let early = "2024-01-05;buy;Broker;S;EUR;1;80\n";
    assert_eq!(planned(early), ["held_and_short"]);
}

/// The names of the tags of every record, by its identifier.
fn tag_names(store: &Store) -> BTreeMap<String, Vec<String>> {
    let names: BTreeMap<_, _> = store
        .tags()
        .unwrap()
        .into_iter()
        .map(|used| (used.tag.id, used.tag.name.as_str().to_owned()))
        .collect();
    let named = |tags: Vec<TagId>| tags.iter().map(|tag| names[tag].clone()).collect();
    let found = store.tags_by_record().unwrap();
    let mut tags = BTreeMap::new();
    tags.extend(
        found
            .assets
            .into_iter()
            .map(|(id, tags)| (id.to_string(), named(tags))),
    );
    let trades = found.transactions.into_iter();
    tags.extend(trades.map(|(id, tags)| (id.to_string(), named(tags))));
    let incomes = found.incomes.into_iter();
    tags.extend(incomes.map(|(id, tags)| (id.to_string(), named(tags))));
    tags
}

/// The text of each row, as the interface gets it.
fn shown_tags(plan: &Plan) -> Vec<String> {
    let rows = serde_json::to_value(plan.rows(None, 0, usize::MAX)).unwrap();
    let texts = rows.as_array().unwrap().iter();
    texts
        .map(|row| row["texts"]["tags"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn add_tag(store: &mut Store, name: &str) -> TagId {
    let id = TagId::random();
    let name = TagName::new(name).unwrap();
    store.add_tag(&Tag { id, name }).unwrap();
    id
}

#[test]
fn tags_come_back_from_every_format() {
    let mut store = empty();
    let (broker, fund) = add_holding(&mut store, Currency::Eur);
    let trade = buy(&broker, &fund, "2024-01-02", "1", "10");
    store.add_transaction(&trade).unwrap();
    let plain = buy(&broker, &fund, "2024-01-03", "1", "10");
    store.add_transaction(&plain).unwrap();
    let paid = dividend(&broker, &fund, "2024-01-04", "1", "0");
    store.add_income(&paid).unwrap();
    let without = store.export(Format::Csv).unwrap();
    // What a spreadsheet would run, take for a separator or cut.
    let names = [
        "=1+1",
        "-a, \"b\"",
        "'quoted",
        "|",
        "👩\u{200d}🚀",
        "טווח ארוך",
        "می\u{200c}خواهم",
    ];
    let mut tags: Vec<_> = names.iter().map(|name| add_tag(&mut store, name)).collect();
    store.set_tags(TagTarget::Asset(fund.id), &tags).unwrap();
    store
        .set_tags(TagTarget::Income(paid.id), &tags[1..3])
        .unwrap();
    tags.extend((0..50).map(|n| add_tag(&mut store, &format!("{n} {}", "x".repeat(50)))));
    store
        .set_tags(TagTarget::Transaction(trade.id), &tags)
        .unwrap();
    // A note of an account or asset stays out of the files.
    store
        .set_note(NoteTarget::Asset(fund.id), "Secret")
        .unwrap();

    let expected = tag_names(&store);
    assert_eq!(expected.len(), 3);
    for format in [Format::Csv, Format::CsvFrench, Format::Json] {
        let text = store.export(format).unwrap();
        assert!(!text.contains("Secret"));
        let mut copy = empty();
        let first = plan(&copy, &text);
        copy.import(&first).unwrap();
        assert_eq!(tag_names(&copy), expected, "{format:?}");
        assert_eq!(copy.tags().unwrap().len(), tags.len());
        // The row shows them before.
        assert!(
            shown_tags(&first)
                .iter()
                .any(|text| text.contains("\u{200d}"))
        );

        // What is already there keeps its own.
        copy.set_tags(TagTarget::Transaction(trade.id), &[])
            .unwrap();
        copy.set_tags(TagTarget::Asset(fund.id), &[]).unwrap();
        let again = plan(&copy, &text);
        copy.import(&again).unwrap();
        assert_eq!(tag_names(&copy).len(), 1);
    }
    // Without any tag, the file is the same as before.
    for tag in tags {
        store.delete_tag(tag).unwrap();
    }
    assert_eq!(store.export(Format::Csv).unwrap(), without);
}

#[test]
fn a_file_with_tags_needs_a_newer_version() {
    let mut store = empty();
    let (_, fund) = add_holding(&mut store, Currency::Eur);
    let version = |store: &Store| {
        let text = store.export(Format::Json).unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        (
            file["version"].clone(),
            file["assets"][0]["asset_tags"].clone(),
        )
    };
    assert_eq!(version(&store), (1.into(), serde_json::Value::Null));
    let tags = [add_tag(&mut store, "Risk"), add_tag(&mut store, "Home")];
    // One that nothing has is not in the file.
    assert_eq!(version(&store).0, 1);
    store.set_tags(TagTarget::Asset(fund.id), &tags).unwrap();
    assert_eq!(version(&store), (3.into(), "Home; Risk".into()));
}

#[test]
fn strange_tags_of_a_file_are_left_out_alone() {
    let mut store = empty();
    let known = add_tag(&mut store, "Risk");
    let many: Vec<_> = (0..150).map(|number| format!("n{number}")).collect();
    let text = format!(
        "date,type,asset,quantity,price,tags\n\
         2024-01-02,buy,World,1,10,\" RISK ;risk;;  ;{};a\u{202e}b\"\n\
         2024-01-03,buy,World,1,10,{}\n",
        "x".repeat(MAX_TAG_NAME + 1),
        many.join(";"),
    );
    let plan = plan(&store, &text);
    assert_eq!(statuses(&plan), ["add", "add"]);
    assert_eq!(shown_tags(&plan)[0], "RISK; ab");
    store.import(&plan).unwrap();
    let found = store.tags_by_record().unwrap().transactions;
    let mut counts: Vec<_> = found.values().map(Vec::len).collect();
    counts.sort_unstable();
    assert_eq!(counts, [2, MAX_TAGS_PER_RECORD]);
    // The one that is there is used, whatever its capitals.
    assert!(found.values().any(|tags| tags.contains(&known)));

    // Those that the portfolio has no room for.
    for number in store.tags().unwrap().len()..MAX_TAGS {
        add_tag(&mut store, &format!("fill {number}"));
    }
    let text = "date,type,asset,quantity,price,tags\n2024-03-05,buy,World,7,20,new;RISK\n";
    let file = read(text);
    let more = store.plan_import(&file, &choices(&file)).unwrap();
    assert_eq!(statuses(&more), ["add"]);
    assert_eq!(shown_tags(&more), ["new; RISK"]);
    store.import(&more).unwrap();
    let used = store.tags().unwrap();
    assert_eq!(used.len(), MAX_TAGS);
    let risk = used.iter().find(|used| used.tag.id == known).unwrap();
    assert_eq!(risk.transactions, 2);
}
