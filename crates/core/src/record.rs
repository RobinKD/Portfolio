//! Mapping between domain types and database rows, and the queries all tables share.

use std::{marker::PhantomData, num::NonZeroU32, str::FromStr};

use jiff::{Timestamp, civil::Date};
use rusqlite::{Connection, ErrorCode, Row, Statement, params_from_iter, types::Value};
use rust_decimal::Decimal;

use crate::{
    Error, Result,
    alert::Watched,
    dividend::{DividendAnswer, DividendKey, ReportedDividend},
    domain::{
        Account, Alert, AlertRule, Amount, Asset, AssetId, AssetKind, CashEntry, CashKind,
        Currency, ExchangeRate, Income, IncomeKind, ItemKind, Listing, ManualItem, ManualValue,
        Name, Origin, Payment, Percent, PricePoint, PriceThreshold, Quantity, Rate, Side, Source,
        Split, Sum, Transaction, TransactionKind,
    },
    market::{Link, ReportedSplit},
    stamp::{
        GIVEN_BACK, Stamp, WENT_WITH_PARENT, later, of_fetched, with_digits, with_parent,
        without_digits,
    },
};

/// A type stored as one row of a table.
pub(crate) trait Record: Sized {
    const TABLE: &'static str;
    /// Columns of the values, starting with the primary key.
    const COLUMNS: &'static [&'static str];
    /// Whether a row that the application could not have written is left out alone. Otherwise it
    /// makes the whole file unreadable, because figures would be wrong without it.
    const OPTIONAL: bool = false;

    /// Values in the order of `COLUMNS`.
    fn values(&self) -> Vec<Value>;
    /// Reads and validates a row.
    fn read(fields: &Fields<'_>) -> Result<Self>;
}

/// Inserts a new row.
pub(crate) fn insert<T: Record>(db: &Connection, record: &T, now: &str) -> Result<()> {
    let mut statement = db.prepare(&insertion::<T>(""))?;
    statement.execute(params_from_iter(stamped_values(record, now)))?;
    Ok(())
}

/// Inserts a row or replaces the one with the same key, even if it was deleted.
pub(crate) fn upsert<T: Record>(db: &Connection, record: &T, now: &str) -> Result<()> {
    Upsert::new(db)?.run(record, now)
}

/// [`upsert`] for many rows: preparing the statement takes longer than running it.
pub(crate) struct Upsert<'a, T> {
    statement: Statement<'a>,
    record: PhantomData<T>,
}

impl<'a, T: Record> Upsert<'a, T> {
    pub(crate) fn new(db: &'a Connection) -> Result<Self> {
        let assignments: String = T::COLUMNS
            .iter()
            .map(|column| format!("{column} = excluded.{column}, "))
            .collect();
        let stamp = later(
            "excluded.updated_at",
            &format!("\"{}\".updated_at", T::TABLE),
        );
        let conflict = format!(
            "ON CONFLICT DO UPDATE SET {assignments} updated_at = {stamp}, deleted_at = NULL"
        );
        Ok(Self {
            statement: db.prepare(&insertion::<T>(&conflict))?,
            record: PhantomData,
        })
    }

    pub(crate) fn run(&mut self, record: &T, now: &str) -> Result<()> {
        let values = params_from_iter(stamped_values(record, now));
        self.statement.execute(values)?;
        Ok(())
    }
}

fn insertion<T: Record>(conflict: &str) -> String {
    format!(
        "INSERT INTO \"{}\" ({}, updated_at) VALUES ({}?) {conflict}",
        T::TABLE,
        T::COLUMNS.join(", "),
        "?, ".repeat(T::COLUMNS.len()),
    )
}

/// Inserts or updates fetched values in one go. What the user entered or deleted by hand stays, and
/// so does the timestamp of a row that already has these values.
pub(crate) fn upsert_fetched<T: Record>(db: &Connection, records: &[T], now: &str) -> Result<()> {
    let columns = T::COLUMNS.join(", ");
    let list = |table: &str| -> String {
        let columns = T::COLUMNS.iter().map(|column| format!("{table}.{column}"));
        columns.collect::<Vec<_>>().join(", ")
    };
    let table = format!("\"{}\"", T::TABLE);
    let mut statement = db.prepare(&format!(
        "INSERT INTO {table} ({columns}, updated_at) VALUES ({}?)
         ON CONFLICT DO UPDATE SET ({columns}, updated_at, deleted_at)
             = ({}, {}, NULL)
         WHERE {table}.fetched = 1
             AND (({}) IS NOT ({}) OR {table}.deleted_at IS NOT NULL)",
        "?, ".repeat(T::COLUMNS.len()),
        list("excluded"),
        of_fetched("excluded.updated_at", &format!("{table}.updated_at")),
        list(&table),
        list("excluded"),
    ))?;
    for record in records {
        statement.execute(params_from_iter(stamped_values(record, now)))?;
    }
    Ok(())
}

/// Marks a live value as deleted by the user, so that it is not fetched again. The parameters are
/// those of [`tombstone`].
pub(crate) fn delete_by_hand<T: Record>(
    db: &Connection,
    condition: &str,
    values: &[&str],
) -> Result<()> {
    let sql = format!(
        "UPDATE \"{}\" SET fetched = 0 WHERE deleted_at IS NULL AND {condition}",
        T::TABLE
    );
    db.execute(&sql, params_from_iter(values))?;
    require_change::<T>(tombstone::<T>(db, condition, values)?)
}

/// Gives a value entered or deleted by hand back to its source: deleted, but not by hand, so that it
/// can be fetched again. The parameters are those of [`tombstone`].
pub(crate) fn release<T: Record>(db: &Connection, condition: &str, values: &[&str]) -> Result<()> {
    let stamp = with_digits(&format!("({})", later("?1", "updated_at")), GIVEN_BACK);
    let sql = format!(
        "UPDATE \"{}\" SET fetched = 1, deleted_at = {stamp}, updated_at = {stamp}
         WHERE fetched = 0 AND {condition}",
        T::TABLE
    );
    require_change::<T>(db.execute(&sql, params_from_iter(values))?)
}

/// Copies every row of a table, deleted ones included, with its timestamps. A value the application
/// could not have written gives [`Error::Corrupt`].
pub(crate) fn copy_rows<T: Record>(from: &Connection, to: &Connection) -> Result<()> {
    let columns = T::COLUMNS.join(", ");
    let mut source = from.prepare(&format!(
        "SELECT {columns}, updated_at, deleted_at FROM \"{}\"",
        T::TABLE
    ))?;
    let mut target = to.prepare(&format!(
        "INSERT INTO \"{}\" ({columns}, updated_at, deleted_at) VALUES ({}?, ?)",
        T::TABLE,
        "?, ".repeat(T::COLUMNS.len()),
    ))?;
    let mut rows = source.query([])?;
    let mut copy = |row: &Row<'_>| {
        let record: T = read_row(row)?;
        let updated: String = row.get("updated_at")?;
        let deleted: Option<String> = row.get("deleted_at")?;
        for (column, text) in [
            ("updated_at", Some(&updated)),
            ("deleted_at", deleted.as_ref()),
        ] {
            // No clock gives such a time, and SQLite could not count beyond it.
            let is_possible = |time: Timestamp| stamp(time).as_str() < "9000";
            if text.is_some_and(|text| !parse_stamp(text).is_some_and(is_possible)) {
                return Err(Error::Corrupt {
                    table: T::TABLE,
                    column,
                });
            }
        }
        let stamps = [updated.into(), deleted.into()];
        match target.execute(params_from_iter(record.values().into_iter().chain(stamps))) {
            // What it belongs to was left out, or its key has two texts.
            Err(error)
                if T::OPTIONAL
                    && error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => {}
            done => {
                done?;
            }
        }
        Ok(())
    };
    while let Some(row) = rows.next()? {
        if_readable::<T, _>(copy(row))?;
    }
    Ok(())
}

/// Text of a time in the database: fixed width, so that it sorts as text.
pub(crate) fn stamp(time: Timestamp) -> String {
    format!("{time:.6}")
}

/// Reads the time of a [`Stamp`], if the text is one.
pub(crate) fn parse_stamp(text: &str) -> Option<Timestamp> {
    Stamp::parse(text).map(|stamp| stamp.time)
}

/// Replaces the live row with the same `id`.
pub(crate) fn update<T: Record>(db: &Connection, record: &T, now: &str) -> Result<()> {
    let sql = format!(
        "UPDATE \"{}\" SET ({}, updated_at) = ({}{}) WHERE id = ?1 AND deleted_at IS NULL",
        T::TABLE,
        T::COLUMNS.join(", "),
        "?, ".repeat(T::COLUMNS.len()),
        later(&format!("?{}", T::COLUMNS.len() + 1), "updated_at"),
    );
    require_change::<T>(db.execute(&sql, params_from_iter(stamped_values(record, now)))?)
}

fn stamped_values<T: Record>(record: &T, now: &str) -> impl Iterator<Item = Value> {
    record
        .values()
        .into_iter()
        .chain([Value::from(now.to_owned())])
}

/// Marks the live rows matching the condition as deleted and returns their number. Its parameters
/// start at `?2`; `values` starts with the timestamp.
pub(crate) fn tombstone<T: Record>(
    db: &Connection,
    condition: &str,
    values: &[&str],
) -> Result<usize> {
    delete_as::<T>(db, &later("?1", "updated_at"), condition, values)
}

/// Like [`tombstone`], for what a source does not give any more.
pub(crate) fn tombstone_fetched<T: Record>(
    db: &Connection,
    condition: &str,
    values: &[&str],
) -> Result<()> {
    let condition = format!("fetched = 1 AND {condition}");
    delete_as::<T>(db, &of_fetched("?1", "updated_at"), &condition, values)?;
    Ok(())
}

/// Deletes what goes with the account, asset or item it belongs to: a merge that keeps this one also
/// keeps it. The parameters of the condition start at `?1`.
pub(crate) fn tombstone_with_parent<T: Record>(
    db: &Connection,
    condition: &str,
    parent: &str,
) -> Result<()> {
    delete_as::<T>(db, &with_parent("updated_at"), condition, &[parent])?;
    Ok(())
}

/// Undoes [`tombstone_with_parent`] when the user records again what the rows belong to. Otherwise
/// they would stay away until the next merge, which brings them back.
pub(crate) fn bring_back_with_parent<T: Record>(
    db: &Connection,
    condition: &str,
    parent: &str,
) -> Result<usize> {
    let sql = format!(
        "UPDATE \"{}\" SET deleted_at = NULL, updated_at = {}
         WHERE {WENT_WITH_PARENT} AND {condition}",
        T::TABLE,
        without_digits("updated_at"),
    );
    Ok(db.execute(&sql, [parent])?)
}

fn delete_as<T: Record>(
    db: &Connection,
    stamp: &str,
    condition: &str,
    values: &[&str],
) -> Result<usize> {
    let sql = format!(
        "UPDATE \"{}\" SET deleted_at = {stamp}, updated_at = {stamp}
         WHERE deleted_at IS NULL AND {condition}",
        T::TABLE
    );
    Ok(db.execute(&sql, params_from_iter(values))?)
}

/// Turns "no row changed" into [`Error::NotFound`].
pub(crate) fn require_change<T: Record>(changed_rows: usize) -> Result<()> {
    if changed_rows == 0 {
        Err(Error::NotFound(T::TABLE))
    } else {
        Ok(())
    }
}

/// Reads the live rows matching `condition`, which may end with an `ORDER BY` clause.
pub(crate) fn select<T: Record>(
    db: &Connection,
    condition: &str,
    values: &[&str],
) -> Result<Vec<T>> {
    select_rows(db, &selection::<T>(condition), values)
}

/// Reads the rows of a query for the columns of a type.
pub(crate) fn select_rows<T: Record>(
    db: &Connection,
    sql: &str,
    values: &[&str],
) -> Result<Vec<T>> {
    db.prepare(sql)?
        .query_and_then(params_from_iter(values), |row| {
            if_readable::<T, _>(read_row(row))
        })?
        .filter_map(Result::transpose)
        .collect()
}

/// Nothing instead of an error about a row that can be [left out](Record::OPTIONAL).
pub(crate) fn if_readable<T: Record, R>(read: Result<R>) -> Result<Option<R>> {
    match read {
        Err(error) if T::OPTIONAL && error.is_malformed() => Ok(None),
        read => read.map(Some),
    }
}

/// Reads the first live row matching `condition` for each set of values.
pub(crate) fn select_first_of_each<T: Record, const N: usize>(
    db: &Connection,
    condition: &str,
    sets: impl IntoIterator<Item = [String; N]>,
) -> Result<Vec<Option<T>>> {
    let mut statement = db.prepare(&selection::<T>(condition))?;
    let mut first = |values| {
        let mut rows = statement.query_and_then(params_from_iter(values), read_row)?;
        rows.next().transpose()
    };
    sets.into_iter().map(&mut first).collect()
}

fn selection<T: Record>(condition: &str) -> String {
    format!(
        "SELECT {} FROM \"{}\" WHERE deleted_at IS NULL AND {condition}",
        T::COLUMNS.join(", "),
        T::TABLE
    )
}

pub(crate) fn read_row<T: Record>(row: &Row<'_>) -> Result<T> {
    T::read(&Fields {
        row,
        table: T::TABLE,
        columns: T::COLUMNS,
    })
}

/// Reads the live row with this `id`.
pub(crate) fn select_id<T: Record>(db: &Connection, id: &str) -> Result<T> {
    select(db, "id = ?1", &[id])?
        .into_iter()
        .next()
        .ok_or(Error::NotFound(T::TABLE))
}

/// The columns of a row, read by position. A value the application could not have written gives
/// [`Error::Corrupt`].
pub(crate) struct Fields<'a> {
    row: &'a Row<'a>,
    table: &'static str,
    columns: &'static [&'static str],
}

impl Fields<'_> {
    fn corrupt(&self, index: usize) -> Error {
        let column = self.columns.get(index).copied().unwrap_or("?");
        Error::Corrupt {
            table: self.table,
            column,
        }
    }

    pub(crate) fn get<T>(&self, index: usize, parse: impl FnOnce(&str) -> Option<T>) -> Result<T> {
        let text: String = self.row.get(index)?;
        parse(&text).ok_or_else(|| self.corrupt(index))
    }

    /// Like [`get`](Self::get), or `None` without a value.
    pub(crate) fn optional<T>(
        &self,
        index: usize,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> Result<Option<T>> {
        let text: Option<String> = self.row.get(index)?;
        text.map(|text| parse(&text).ok_or_else(|| self.corrupt(index)))
            .transpose()
    }

    pub(crate) fn id<T: FromStr>(&self, index: usize) -> Result<T> {
        self.get(index, |text| text.parse().ok())
    }

    fn date(&self, index: usize) -> Result<Date> {
        // Dates are compared as text, so only their canonical form is valid.
        self.get(index, |text| {
            text.parse()
                .ok()
                .filter(|date: &Date| date.to_string() == text)
        })
    }

    fn decimal<T>(&self, index: usize, new: fn(Decimal) -> Result<T>) -> Result<T> {
        self.get(index, |text| new(Decimal::from_str_exact(text).ok()?).ok())
    }

    fn flag(&self, index: usize) -> Result<bool> {
        match self.row.get(index)? {
            0_i64 => Ok(false),
            1 => Ok(true),
            _ => Err(self.corrupt(index)),
        }
    }

    fn origin(&self, index: usize) -> Result<Origin> {
        let fetched = self.flag(index)?;
        Ok(if fetched {
            Origin::Fetched
        } else {
            Origin::Manual
        })
    }

    fn split_part(&self, index: usize) -> Result<NonZeroU32> {
        let value: i64 = self.row.get(index)?;
        let part = u32::try_from(value).ok().and_then(NonZeroU32::new);
        part.ok_or_else(|| self.corrupt(index))
    }
}

fn origin(origin: Origin) -> Value {
    Value::from(origin == Origin::Fetched)
}

fn text(value: impl ToString) -> Value {
    Value::Text(value.to_string())
}

impl Record for Account {
    const TABLE: &'static str = "account";
    const COLUMNS: &'static [&'static str] = &["id", "name", "currency"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.name.as_str()),
            text(self.currency.code()),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            id: fields.id(0)?,
            name: fields.get(1, |text| Name::new(text).ok())?,
            currency: fields.get(2, Currency::from_code)?,
        })
    }
}

impl Record for Asset {
    const TABLE: &'static str = "asset";
    const COLUMNS: &'static [&'static str] = &["id", "name", "symbol", "kind", "currency"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.name.as_str()),
            self.symbol
                .as_ref()
                .map(|symbol| symbol.as_str().to_owned())
                .into(),
            text(self.kind.code()),
            text(self.currency.code()),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let symbol: Option<String> = fields.row.get(2)?;
        Ok(Self {
            id: fields.id(0)?,
            name: fields.get(1, |text| Name::new(text).ok())?,
            symbol: symbol
                .map(|text| Name::new(&text).map_err(|_| fields.corrupt(2)))
                .transpose()?,
            kind: fields.get(3, AssetKind::from_code)?,
            currency: fields.get(4, Currency::from_code)?,
        })
    }
}

impl Record for Transaction {
    const TABLE: &'static str = "transaction";
    const COLUMNS: &'static [&'static str] = &[
        "id",
        "account_id",
        "asset_id",
        "kind",
        "date",
        "time",
        "quantity",
        "unit_price",
        "price_currency",
        "fee",
        "fee_currency",
        "note",
    ];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.account),
            text(self.asset),
            text(self.kind.code()),
            text(self.date),
            self.time.map(|time| time.to_string()).into(),
            text(self.quantity.get()),
            text(self.unit_price.get()),
            text(self.price_currency.code()),
            text(self.fee.get()),
            text(self.fee_currency.code()),
            self.note.clone().into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let time: Option<String> = fields.row.get(5)?;
        Ok(Self {
            id: fields.id(0)?,
            account: fields.id(1)?,
            asset: fields.id(2)?,
            kind: fields.get(3, TransactionKind::from_code)?,
            date: fields.date(4)?,
            time: time.map(|_| fields.id(5)).transpose()?,
            quantity: fields.decimal(6, Quantity::new)?,
            unit_price: fields.decimal(7, Amount::new)?,
            price_currency: fields.get(8, Currency::from_code)?,
            fee: fields.decimal(9, Amount::new)?,
            fee_currency: fields.get(10, Currency::from_code)?,
            note: fields.row.get(11)?,
        })
    }
}

impl Record for Income {
    const TABLE: &'static str = "income";
    const COLUMNS: &'static [&'static str] = &[
        "id",
        "account_id",
        "asset_id",
        "kind",
        "date",
        "gross",
        "tax",
        "currency",
        "note",
    ];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.account),
            self.kind.asset().map(|asset| asset.to_string()).into(),
            text(self.kind.code()),
            text(self.date),
            text(self.payment.gross().get()),
            text(self.payment.tax().get()),
            text(self.currency.code()),
            self.note.clone().into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let asset: Option<String> = fields.row.get(2)?;
        let asset: Option<AssetId> = asset.map(|_| fields.id(2)).transpose()?;
        let (gross, tax) = (
            fields.decimal(5, Amount::new)?,
            fields.decimal(6, Amount::new)?,
        );
        Ok(Self {
            id: fields.id(0)?,
            account: fields.id(1)?,
            kind: fields.get(3, |code| IncomeKind::from_code(code, asset))?,
            date: fields.date(4)?,
            payment: Payment::new(gross, tax).map_err(|_| fields.corrupt(5))?,
            currency: fields.get(7, Currency::from_code)?,
            note: fields.row.get(8)?,
        })
    }
}

impl Record for CashEntry {
    const TABLE: &'static str = "cash_entry";
    const COLUMNS: &'static [&'static str] = &[
        "id",
        "account_id",
        "kind",
        "date",
        "amount",
        "currency",
        "note",
    ];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.account),
            text(self.kind.code()),
            text(self.date),
            text(self.kind.amount()),
            text(self.currency.code()),
            self.note.clone().into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let amount = fields.decimal(4, Ok)?;
        Ok(Self {
            id: fields.id(0)?,
            account: fields.id(1)?,
            kind: fields.get(2, |code| CashKind::from_code(code, amount).ok()?)?,
            date: fields.date(3)?,
            currency: fields.get(5, Currency::from_code)?,
            note: fields.row.get(6)?,
        })
    }
}

impl Record for ManualItem {
    const TABLE: &'static str = "manual_item";
    const COLUMNS: &'static [&'static str] = &["id", "name", "kind", "currency", "note"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.id),
            text(self.name.as_str()),
            text(self.kind.code()),
            text(self.currency.code()),
            self.note.clone().into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            id: fields.id(0)?,
            name: fields.get(1, |text| Name::new(text).ok())?,
            kind: fields.get(2, ItemKind::from_code)?,
            currency: fields.get(3, Currency::from_code)?,
            note: fields.row.get(4)?,
        })
    }
}

impl Record for ManualValue {
    const TABLE: &'static str = "manual_value";
    const COLUMNS: &'static [&'static str] = &["item_id", "date", "amount"];

    fn values(&self) -> Vec<Value> {
        vec![text(self.item), text(self.date), text(self.amount.get())]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            item: fields.id(0)?,
            date: fields.date(1)?,
            amount: fields.decimal(2, Amount::new)?,
        })
    }
}

impl Record for Split {
    const TABLE: &'static str = "split";
    const COLUMNS: &'static [&'static str] = &["asset_id", "date", "numerator", "denominator"];

    fn values(&self) -> Vec<Value> {
        let (numerator, denominator) = (self.numerator.get(), self.denominator.get());
        vec![
            text(self.asset),
            text(self.date),
            numerator.into(),
            denominator.into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            asset: fields.id(0)?,
            date: fields.date(1)?,
            numerator: fields.split_part(2)?,
            denominator: fields.split_part(3)?,
        })
    }
}

impl Record for PricePoint {
    const TABLE: &'static str = "price";
    const COLUMNS: &'static [&'static str] = &["asset_id", "date", "price", "fetched"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.asset),
            text(self.date),
            text(self.price.get()),
            origin(self.origin),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            asset: fields.id(0)?,
            date: fields.date(1)?,
            price: fields.decimal(2, Amount::new)?,
            origin: fields.origin(3)?,
        })
    }
}

impl Record for ExchangeRate {
    const TABLE: &'static str = "exchange_rate";
    const COLUMNS: &'static [&'static str] = &["date", "usd_per_eur", "fetched"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.date),
            text(self.usd_per_eur.get()),
            origin(self.origin),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            date: fields.date(0)?,
            usd_per_eur: fields.decimal(1, Rate::new)?,
            origin: fields.origin(2)?,
        })
    }
}

impl Record for Link {
    const TABLE: &'static str = "market_link";
    const COLUMNS: &'static [&'static str] = &[
        "asset_id",
        "source",
        "symbol",
        "fetched_since",
        "with_dividends",
    ];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.asset),
            text(self.listing.source.code()),
            text(self.listing.symbol.as_str()),
            self.since.map(|date| date.to_string()).into(),
            self.with_dividends.into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let since: Option<String> = fields.row.get(3)?;
        Ok(Self {
            asset: fields.id(0)?,
            listing: Listing {
                source: fields.get(1, Source::from_code)?,
                symbol: fields.get(2, |text| Name::new(text).ok())?,
            },
            since: since.map(|_| fields.date(3)).transpose()?,
            with_dividends: fields.flag(4)?,
        })
    }
}

impl Record for ReportedSplit {
    const TABLE: &'static str = "reported_split";
    const COLUMNS: &'static [&'static str] =
        &["asset_id", "date", "numerator", "denominator", "ignored"];

    fn values(&self) -> Vec<Value> {
        let mut values = self.split.values();
        values.push(self.ignored.into());
        values
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            split: Split::read(fields)?,
            ignored: fields.flag(4)?,
        })
    }
}

impl Record for ReportedDividend {
    const TABLE: &'static str = "reported_dividend";
    const COLUMNS: &'static [&'static str] = &["asset_id", "date", "amount"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.asset),
            text(self.ex_date),
            text(self.amount.get()),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self {
            asset: fields.id(0)?,
            ex_date: fields.date(1)?,
            amount: fields.decimal(2, Amount::new)?,
        })
    }
}

impl Record for DividendAnswer {
    const TABLE: &'static str = "dividend_answer";
    const COLUMNS: &'static [&'static str] = &["account_id", "asset_id", "date", "income_id"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.dividend.account),
            text(self.dividend.asset),
            text(self.dividend.ex_date),
            self.income.map(|income| income.to_string()).into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let income: Option<String> = fields.row.get(3)?;
        Ok(Self {
            dividend: DividendKey {
                account: fields.id(0)?,
                asset: fields.id(1)?,
                ex_date: fields.date(2)?,
            },
            income: income.map(|_| fields.id(3)).transpose()?,
        })
    }
}

impl Record for Alert {
    const TABLE: &'static str = "alert";
    const COLUMNS: &'static [&'static str] = &[
        "id",
        "kind",
        "side",
        "asset_id",
        "threshold",
        "currency",
        "entered_on",
        "paused",
        "note",
    ];

    fn values(&self) -> Vec<Value> {
        let entered_on = match self.rule {
            AlertRule::Price { threshold, .. } => Some(threshold.entered_on.to_string()),
            _ => None,
        };
        vec![
            text(self.id),
            text(self.rule.code()),
            text(self.rule.side().code()),
            self.rule.asset().map(|asset| asset.to_string()).into(),
            text(self.rule.threshold()),
            self.rule
                .currency()
                .map(|currency| currency.code().to_owned())
                .into(),
            entered_on.into(),
            self.paused.into(),
            self.note.clone().into(),
        ]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        let side = fields.get(2, Side::from_code)?;
        let asset = fields.optional(3, |text| text.parse().ok())?;
        let currency = fields.optional(5, Currency::from_code)?;
        let entered_on: Option<String> = fields.row.get(6)?;
        let entered_on = entered_on.map(|_| fields.date(6)).transpose()?;
        let kind: String = fields.row.get(1)?;
        let rule = match (kind.as_str(), asset, currency, entered_on) {
            ("price", Some(asset), Some(currency), Some(entered_on)) => AlertRule::Price {
                asset,
                side,
                threshold: PriceThreshold {
                    price: fields.decimal(4, Sum::new)?,
                    currency,
                    entered_on,
                },
            },
            ("day_change", Some(asset), None, None) => AlertRule::DayChange {
                asset,
                side,
                percent: fields.decimal(4, Percent::new)?,
            },
            ("gain", Some(asset), None, None) => AlertRule::Gain {
                asset,
                side,
                percent: fields.decimal(4, Percent::new)?,
            },
            ("value", None, Some(currency), None) => AlertRule::Value {
                side,
                amount: fields.decimal(4, Sum::new)?,
                currency,
            },
            _ => return Err(fields.corrupt(1)),
        };
        Ok(Self {
            id: fields.id(0)?,
            rule,
            paused: fields.flag(7)?,
            note: fields.row.get(8)?,
        })
    }
}

impl Record for Watched {
    const TABLE: &'static str = "watched_asset";
    const COLUMNS: &'static [&'static str] = &["asset_id"];

    fn values(&self) -> Vec<Value> {
        vec![text(self.0)]
    }

    fn read(fields: &Fields<'_>) -> Result<Self> {
        Ok(Self(fields.id(0)?))
    }
}
