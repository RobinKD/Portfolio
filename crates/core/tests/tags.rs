//! Tags, and notes on accounts and assets: storage and backups. Everything is fictitious.
#![cfg(test)]

use std::cell::Cell;

use jiff::Timestamp;
use portfolio_core::{
    Backup, Clock, Error, MAX_NOTE, MAX_TAG_NAME, MAX_TAGS, MAX_TAGS_PER_RECORD, NoteTarget, Scope,
    Store, Tag, TagId, TagName, TagTarget,
    exchange::{Choices, Format, ImportFile, Layout},
};
use rusqlite::Connection;
use tempfile::TempDir;

/// A file of version 7 of the schema.
const VERSION_7: [&str; 12] = [
    "PRAGMA foreign_keys = OFF",
    include_str!("../src/schema.sql"),
    include_str!("../src/schema_2.sql"),
    include_str!("../src/schema_3.sql"),
    include_str!("../src/schema_4.sql"),
    include_str!("../src/schema_5.sql"),
    include_str!("../src/schema_6.sql"),
    include_str!("../src/schema_7.sql"),
    include_str!("files/written-by-schema-4.sql"),
    include_str!("files/written-by-schema-5.sql"),
    include_str!("files/written-by-schema-6.sql"),
    include_str!("files/written-by-schema-7.sql"),
];

fn clock() -> Clock {
    let seconds = Cell::new(1_800_000_000);
    Box::new(move || {
        seconds.set(seconds.get() + 1);
        Timestamp::from_second(seconds.get()).unwrap()
    })
}

/// A portfolio with accounts, assets, transactions and income.
fn portfolio(folder: &TempDir) -> Store {
    let path = folder.path().join("portfolio.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(&VERSION_7.join(";\n")).unwrap();
    db.pragma_update(None, "user_version", 7).unwrap();
    drop(db);
    Store::open(&path, clock()).unwrap()
}

fn add(store: &mut Store, name: &str) -> TagId {
    let name = TagName::new(name).unwrap();
    let id = TagId::random();
    store.add_tag(&Tag { id, name }).unwrap();
    id
}

/// The name of each tag with its number of assets, transactions and income.
fn uses(store: &Store) -> Vec<(String, [usize; 3])> {
    let tags = store.tags().unwrap().into_iter();
    tags.map(|it| {
        let counts = [it.assets, it.transactions, it.incomes];
        (it.tag.name.as_str().to_owned(), counts)
    })
    .collect()
}

/// One of each: an asset with a transaction, the transaction and an income.
fn targets(store: &Store) -> [TagTarget; 3] {
    let trade = store.transactions(Scope::Portfolio).unwrap().remove(0);
    let income = store.incomes(Scope::Portfolio).unwrap().remove(0);
    [
        TagTarget::Asset(trade.asset),
        TagTarget::Transaction(trade.id),
        TagTarget::Income(income.id),
    ]
}

#[test]
fn names_are_cleaned_and_limited() {
    let name = |text: &str| TagName::new(text).map(|name| name.as_str().to_owned());
    assert_eq!(name("  Long \t term\n").unwrap(), "Long term");
    // Direction and control characters would change how the rest of the line looks.
    assert_eq!(name("a\u{202e}b\u{0}c\u{2066}").unwrap(), "abc");
    for kept in ["👩\u{200d}🚀", "טווח ארוך", "می\u{200c}خواهم", "é"] {
        assert_eq!(name(kept).unwrap(), kept);
    }
    for empty in ["", "  ", "\u{200d}", "\u{202e}"] {
        assert!(matches!(name(empty), Err(Error::EmptyName)), "{empty:?}");
    }
    assert!(name(&"é".repeat(MAX_TAG_NAME)).is_ok());
    for refused in ["é".repeat(MAX_TAG_NAME + 1), "a;b".to_owned()] {
        assert!(matches!(name(&refused), Err(Error::InvalidTag)));
    }
}

#[test]
fn tags_are_created_renamed_joined_and_deleted_with_their_records() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, trade, income] = targets(&store);
    let (home, risk) = (add(&mut store, "Home"), add(&mut store, "Risk"));
    let same = |id, name| Tag {
        id,
        name: TagName::new(name).unwrap(),
    };
    let taken = store.add_tag(&same(TagId::random(), " hOME "));
    assert!(matches!(taken, Err(Error::TagNameTaken)));
    let taken = store.rename_tag(&same(risk, "home"));
    assert!(matches!(taken, Err(Error::TagNameTaken)));
    // Only the case of its own name.
    store.rename_tag(&same(home, "HOME")).unwrap();

    store.set_tags(asset, &[home, risk]).unwrap();
    store.set_tags(trade, &[home]).unwrap();
    store.set_tags(income, &[risk, risk]).unwrap();
    let expected = [("HOME".into(), [1, 1, 0]), ("Risk".into(), [1, 0, 1])];
    assert_eq!(uses(&store), expected);

    store.join_tags(home, risk).unwrap();
    assert_eq!(uses(&store), [("Risk".into(), [1, 1, 1])]);
    assert!(matches!(store.tag(home), Err(Error::NotFound(_))));
    assert!(store.set_tags(asset, &[home]).is_err());
    assert!(store.join_tags(risk, home).is_err());
    // A tag that came with the other one is taken away like it.
    store.set_tags(trade, &[]).unwrap();
    assert_eq!(uses(&store), [("Risk".into(), [1, 0, 1])]);

    store.delete_tag(risk).unwrap();
    assert!(store.tags().unwrap().is_empty());
    assert_eq!(store.tags_by_record().unwrap(), Default::default());
    // The name is free again, and brings nothing back.
    add(&mut store, "Risk");
    assert_eq!(uses(&store), [("Risk".into(), [0, 0, 0])]);
}

/// A form that was open during a synchronisation knows the tags from before it.
#[test]
fn a_change_of_tags_keeps_what_happened_meanwhile() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [a, b, c, d, e] = ["A", "B", "C", "D", "E"].map(|name| add(&mut store, name));
    let of = |store: &Store, target| {
        let tags = store.tags_by_record().unwrap();
        match target {
            TagTarget::Asset(id) => tags.assets.get(&id).cloned(),
            TagTarget::Transaction(id) => tags.transactions.get(&id).cloned(),
            TagTarget::Income(id) => tags.incomes.get(&id).cloned(),
        }
        .unwrap_or_default()
    };
    for target in targets(&store) {
        // One added and one removed elsewhere, one added and one removed here.
        store.set_tags(target, &[b, c]).unwrap();
        store.change_tags(target, &[a, b], &[a, d]).unwrap();
        assert_eq!(of(&store, target), [c, d]);
        // Trying again changes nothing.
        store.change_tags(target, &[a, b], &[a, d]).unwrap();
        assert_eq!(of(&store, target), [c, d]);
    }

    let [asset, trade, income] = targets(&store);
    store.set_tags(asset, &[a, b]).unwrap();
    store.set_tags(trade, &[a]).unwrap();
    store.set_tags(income, &[a]).unwrap();
    store.join_tags(a, b).unwrap();
    // Both are one now, and one of both stays.
    store.change_tags(asset, &[a, b], &[b, c]).unwrap();
    assert_eq!(of(&store, asset), [b, c]);
    store.change_tags(trade, &[a], &[a, c]).unwrap();
    assert_eq!(of(&store, trade), [b, c]);
    store.change_tags(income, &[a], &[]).unwrap();
    assert_eq!(of(&store, income), []);
    // Chosen before the join.
    store.change_tags(income, &[], &[a]).unwrap();
    assert_eq!(of(&store, income), [b]);

    // Deleted: the user is told only if they had just chosen it.
    store.delete_tag(c).unwrap();
    store.change_tags(trade, &[b, c], &[b, c, e]).unwrap();
    assert_eq!(of(&store, trade), [b, e]);
    let gone = store.change_tags(trade, &[b], &[b, c, d]);
    assert!(matches!(gone, Err(Error::NotFound("tag"))));
    assert_eq!(of(&store, trade), [b, e]);
}

#[test]
fn a_change_of_tags_respects_the_limit() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, ..] = targets(&store);
    let tags: Vec<_> = (0..=MAX_TAGS_PER_RECORD)
        .map(|number| add(&mut store, &number.to_string()))
        .collect();
    store.set_tags(asset, &tags[1..]).unwrap();
    let refused = store.change_tags(asset, &[], &tags[..1]);
    assert!(matches!(refused, Err(Error::TooManyTags)));
    store.change_tags(asset, &tags[1..2], &tags[..1]).unwrap();
    assert_eq!(
        uses(&store)[..2],
        [("0".into(), [1, 0, 0]), ("1".into(), [0; 3])]
    );
}

#[test]
fn deleted_records_keep_no_tag_nor_note() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, trade, income] = targets(&store);
    let tag = add(&mut store, "Risk");
    for target in [asset, trade, income] {
        store.set_tags(target, &[tag]).unwrap();
    }
    let TagTarget::Asset(asset) = asset else {
        unreachable!()
    };
    let account = store.transactions(Scope::Portfolio).unwrap()[0].account;
    let targets = [NoteTarget::Asset(asset), NoteTarget::Account(account)];
    for target in targets {
        store.set_note(target, "  Two\nlines ").unwrap();
    }
    let notes = store.notes().unwrap();
    assert_eq!(
        (&notes.accounts[&account], &notes.assets[&asset]),
        (&"Two\nlines".into(), &"Two\nlines".into())
    );
    let long = "é".repeat(MAX_NOTE + 1);
    assert!(matches!(
        store.set_note(targets[0], &long),
        Err(Error::NoteTooLong)
    ));
    assert_eq!(store.notes().unwrap(), notes);
    store.set_note(targets[0], " ").unwrap();
    assert!(store.notes().unwrap().assets.is_empty());
    store.set_note(targets[0], "Back").unwrap();

    for income in store.incomes(Scope::Portfolio).unwrap() {
        store.delete_income(income.id).unwrap();
    }
    assert_eq!(uses(&store), [("Risk".into(), [1, 1, 0])]);
    let mut trades = store.transactions(Scope::Portfolio).unwrap();
    // The sales first.
    trades.reverse();
    for trade in trades {
        store.delete_transaction(trade.id).unwrap();
    }
    assert_eq!(uses(&store), [("Risk".into(), [1, 0, 0])]);
    store.delete_asset(asset).unwrap();
    assert_eq!(uses(&store), [("Risk".into(), [0, 0, 0])]);
    assert!(store.notes().unwrap().assets.is_empty());
    assert!(store.set_tags(TagTarget::Asset(asset), &[tag]).is_err());
    assert!(store.set_note(targets[0], "Late").is_err());
    for entry in store.cash_entries(Scope::Account(account)).unwrap() {
        store.delete_cash(entry.id).unwrap();
    }
    store.delete_account(account).unwrap();
    assert!(store.notes().unwrap().accounts.is_empty());
}

/// A merge brings them back too: without this, they would only show after the next one.
#[test]
fn what_is_imported_again_has_its_tags_and_notes_again() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, trade, income] = targets(&store);
    let (kept, removed) = (add(&mut store, "Kept"), add(&mut store, "Removed"));
    for target in [asset, trade, income] {
        store.set_tags(target, &[kept, removed]).unwrap();
        store.set_tags(target, &[kept]).unwrap();
    }
    let TagTarget::Asset(asset) = asset else {
        unreachable!()
    };
    store.set_note(NoteTarget::Asset(asset), "Note").unwrap();
    let file = store.export(Format::Json).unwrap();
    let before = (store.tags_by_record().unwrap(), store.notes().unwrap());

    for income in store.incomes(Scope::Portfolio).unwrap() {
        store.delete_income(income.id).unwrap();
    }
    let mut trades = store.transactions(Scope::Portfolio).unwrap();
    trades.reverse();
    for trade in trades {
        store.delete_transaction(trade.id).unwrap();
    }
    store.delete_asset(asset).unwrap();
    assert_eq!(store.tags_by_record().unwrap(), Default::default());

    let file = ImportFile::read(file.as_bytes(), Layout::default()).unwrap();
    let plan = store.plan_import(&file, &Choices::default()).unwrap();
    store.import(&plan).unwrap();
    let after = (store.tags_by_record().unwrap(), store.notes().unwrap());
    assert_eq!(after, before);

    // With the tags that the file has besides, up to the limit.
    let TagTarget::Income(income) = income else {
        unreachable!()
    };
    let tags: Vec<_> = (0..MAX_TAGS_PER_RECORD)
        .map(|number| add(&mut store, &number.to_string()))
        .collect();
    store
        .set_tags(TagTarget::Income(income), &tags[1..])
        .unwrap();
    store.delete_income(income).unwrap();
    let plan = store.plan_import(&file, &Choices::default()).unwrap();
    store.import(&plan).unwrap();
    let after = store
        .tags_by_record()
        .unwrap()
        .incomes
        .remove(&income)
        .unwrap();
    assert!(after.contains(&kept) && after.len() == MAX_TAGS_PER_RECORD);
    // One that fits, and one that does not.
    store.set_tags(TagTarget::Income(income), &tags).unwrap();
    store.delete_income(income).unwrap();
    let plan = store.plan_import(&file, &Choices::default()).unwrap();
    store.import(&plan).unwrap();
    let after = store
        .tags_by_record()
        .unwrap()
        .incomes
        .remove(&income)
        .unwrap();
    assert!(!after.contains(&kept) && after.len() == MAX_TAGS_PER_RECORD);
}

#[test]
fn a_record_and_a_portfolio_have_a_limited_number_of_tags() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, ..] = targets(&store);
    let tags: Vec<_> = (0..MAX_TAGS)
        .map(|number| add(&mut store, &format!("🏷 {number}")))
        .collect();
    let name = TagName::new("one more").unwrap();
    let id = TagId::random();
    assert!(matches!(
        store.add_tag(&Tag { id, name }),
        Err(Error::TooManyTags)
    ));
    store.set_tags(asset, &tags[..50]).unwrap();
    store
        .set_tags(asset, &tags[50..50 + MAX_TAGS_PER_RECORD])
        .unwrap();
    let before = store.tags_by_record().unwrap();
    let refused = store.set_tags(asset, &tags[..=MAX_TAGS_PER_RECORD]);
    assert!(matches!(refused, Err(Error::TooManyTags)));
    assert_eq!(store.tags_by_record().unwrap(), before);
    let TagTarget::Asset(id) = asset else {
        unreachable!()
    };
    assert_eq!(before.assets[&id].len(), MAX_TAGS_PER_RECORD);

    // Two of its tags joined count once.
    store.join_tags(tags[50], tags[51]).unwrap();
    store
        .set_tags(asset, &tags[51..=50 + MAX_TAGS_PER_RECORD])
        .unwrap();
    let after = store.tags_by_record().unwrap();
    assert_eq!(after.assets[&id].len(), MAX_TAGS_PER_RECORD);
}

#[test]
fn an_accent_written_in_two_ways_makes_one_name() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    add(&mut store, "\u{c9}pargne");
    let name = TagName::new("e\u{301}pargne").unwrap();
    // It is kept as it was typed.
    assert_eq!(name.as_str(), "e\u{301}pargne");
    let id = TagId::random();
    let refused = store.add_tag(&Tag { id, name });
    assert!(matches!(refused, Err(Error::TagNameTaken)));
    add(&mut store, "epargne");
}

/// A link that is not deleted, unlike its record or tag, is not something this application writes.
#[test]
fn a_file_made_elsewhere_tags_nothing_that_is_deleted() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, trade, income] = targets(&store);
    let (kept, gone) = (add(&mut store, "Kept"), add(&mut store, "Gone"));
    let backup = |name: &str| {
        Backup::of_database(
            &folder.path().join("portfolio.db"),
            &folder.path().join(name),
        )
        .unwrap()
    };
    for part in ["before", "after"] {
        std::fs::create_dir(folder.path().join(part)).unwrap();
    }
    let before = backup("before");
    for target in [asset, trade, income] {
        store.set_tags(target, &[kept, gone]).unwrap();
    }
    drop(store);
    let db = Connection::open(folder.path().join("portfolio.db")).unwrap();
    let at = "2027-02-01T00:00:00.000000Z";
    db.execute_batch(&format!(
        "UPDATE income SET updated_at = '{at}', deleted_at = '{at}';
         UPDATE tag SET updated_at = '{at}', deleted_at = '{at}' WHERE id = '{gone}';"
    ))
    .unwrap();
    drop(db);
    let foreign = backup("after");

    let copy = folder.path().join("copy.db");
    let restored = Store::restore(&copy, &foreign, clock()).unwrap();
    let merged = folder.path().join("merged.db");
    let mut other = Store::restore(&merged, &before, clock()).unwrap();
    other.merge(&merged, &foreign).unwrap();
    for store in [&restored, &other] {
        assert_eq!(uses(store), [("Kept".into(), [1, 1, 0])]);
        let found = store.tags_by_record().unwrap();
        assert!(found.incomes.is_empty());
        assert!(found.assets.values().all(|tags| *tags == [kept]));
    }
}

/// Also after a backup: a file can come from anywhere.
#[test]
fn what_is_malformed_hides_only_itself() {
    let folder = TempDir::new().unwrap();
    let mut store = portfolio(&folder);
    let [asset, trade, _] = targets(&store);
    let tag = add(&mut store, "👩\u{200d}🚀 טווח");
    store.set_tags(asset, &[tag]).unwrap();
    store.set_tags(trade, &[tag]).unwrap();
    let TagTarget::Asset(asset) = asset else {
        unreachable!()
    };
    store.set_note(NoteTarget::Asset(asset), "Kept").unwrap();
    let account = store.transactions(Scope::Portfolio).unwrap()[0].account;
    store
        .set_note(NoteTarget::Account(account), "Replaced")
        .unwrap();
    drop(store);
    let path = folder.path().join("portfolio.db");
    let db = Connection::open(&path).unwrap();
    let (at, other) = ("2027-01-01T00:00:00.000000Z", TagId::random());
    let loops = [TagId::random(), TagId::random(), TagId::random()];
    db.execute_batch(&format!(
        "PRAGMA foreign_keys = OFF;
         INSERT INTO tag VALUES ('no id', 'a', NULL, '{at}', NULL), ('{other}', 'a;b', NULL, '{at}', NULL),
             ('{2}', '{3}', NULL, '{at}', NULL), ('{4}', 'time', NULL, 'never', 'never'),
             ('{0}', 'one', '{1}', '{at}', '{at}'), ('{1}', 'two', '{0}', '{at}', '{at}'),
             ('{6}', 'itself', '{6}', '{at}', '{at}');
         INSERT INTO asset_tag VALUES ('{asset}', 'no id', '{at}', NULL), ('{asset}', '{other}', '{at}', NULL),
             ('{asset}', '{0}', '{at}', NULL), ('{asset}', '{6}', '{at}', NULL);
         INSERT INTO asset_note SELECT id, '{5}', '{at}', NULL FROM asset WHERE id <> '{asset}';
         UPDATE account_note SET note = CAST(x'ff' AS TEXT);",
        loops[0],
        loops[1],
        TagId::random(),
        "x".repeat(MAX_TAG_NAME + 1),
        TagId::random(),
        "x".repeat(MAX_NOTE + 1),
        loops[2],
    ))
    .unwrap();
    drop(db);

    let check = |store: &Store| {
        assert_eq!(uses(store), [("👩\u{200d}🚀 טווח".into(), [1, 1, 0])]);
        assert_eq!(store.tags_by_record().unwrap().assets[&asset], [tag]);
        let notes = store.notes().unwrap();
        assert!(notes.accounts.is_empty());
        assert_eq!(
            notes.assets.into_iter().collect::<Vec<_>>(),
            [(asset, "Kept".into())]
        );
    };
    let store = Store::open(&path, clock()).unwrap();
    check(&store);
    drop(store);
    let copy = TempDir::new().unwrap();
    let backup = Backup::of_database(&path, copy.path()).unwrap();
    let restored = copy.path().join("portfolio.db");
    check(&Store::restore(&restored, &backup, clock()).unwrap());
    // From and into a portfolio with them.
    let mut store = Store::open(&path, clock()).unwrap();
    store.merge(&path, &backup).unwrap();
    check(&store);
}
