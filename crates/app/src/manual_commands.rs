//! Commands of the things without a market price, and of the debts.

use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Period, Store,
    domain::{Amount, ItemKind, ManualItem, ManualItemId, ManualValue, Name},
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency, date, decimal_text, filled, number, parse},
    evolution::{Old, SeriesData, Visible, window},
    overview::{PeriodChoice, period_of},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Something owned or owed. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
pub struct ManualItemData {
    id: String,
    name: String,
    kind: String,
    /// Follows from the kind. Not read.
    #[serde(skip_deserializing)]
    debt: bool,
    currency: String,
    note: Option<String>,
    /// The value that applies today, or `None` before the first one. Not read.
    #[serde(skip_deserializing)]
    current: Option<CurrentValue>,
}

/// What an item is worth, or what is still owed, at the close of a day.
#[derive(Debug, Serialize, Deserialize)]
pub struct ManualValueData {
    date: String,
    amount: String,
}

#[derive(Debug, Serialize)]
pub struct CurrentValue {
    #[serde(flatten)]
    value: ManualValueData,
    /// Zero: sold or repaid.
    ended: bool,
    old: bool,
}

/// An item that counts with a value from long before.
#[derive(Debug, Serialize)]
pub struct OldItem {
    item: String,
    /// Day of the value.
    date: String,
}

impl From<ManualValue> for ManualValueData {
    fn from(value: ManualValue) -> Self {
        Self {
            date: value.date.to_string(),
            amount: decimal_text(value.amount.get()),
        }
    }
}

impl ManualItemData {
    pub fn new(item: ManualItem, current: Option<CurrentValue>) -> Self {
        Self {
            id: item.id.to_string(),
            name: item.name.as_str().to_owned(),
            kind: item.kind.code().to_owned(),
            debt: item.kind.is_debt(),
            currency: item.currency.code().to_owned(),
            note: item.note,
            current,
        }
    }
}

impl TryFrom<ManualItemData> for ManualItem {
    type Error = ApiError;

    fn try_from(data: ManualItemData) -> Result<Self> {
        Ok(Self {
            id: parse(&data.id, "item")?,
            name: Name::new(&data.name)?,
            kind: ItemKind::from_code(&data.kind).ok_or(ApiError::Invalid { field: "kind" })?,
            currency: currency(&data.currency)?,
            note: filled(data.note),
        })
    }
}

impl ManualValueData {
    fn read(&self) -> Result<(Date, Amount)> {
        let amount = number(&self.amount, "amount", Amount::new)?;
        Ok((date(&self.date)?, amount))
    }
}

/// Whether a value is more than a year old. What is sold or repaid stays so.
fn is_old(value: &ManualValue, day: Date) -> bool {
    !value.amount.get().is_zero() && value.date < day.saturating_sub(1.year())
}

/// The items whose value of this day is old, from the oldest value.
pub fn old_items(store: &Store, day: Date) -> Result<Vec<OldItem>> {
    let mut old = Vec::new();
    for item in store.manual_items()? {
        let value = store.manual_value_on(item.id, day)?;
        old.extend(value.filter(|value| is_old(value, day)));
    }
    old.sort_by_key(|value| value.date);
    let old = old.into_iter().map(|value| OldItem {
        item: value.item.to_string(),
        date: value.date.to_string(),
    });
    Ok(old.collect())
}

/// The first day an item has a value.
pub fn first_value(store: &Store) -> Result<Option<Date>> {
    let mut first = None;
    for item in store.manual_items()? {
        let values = store.manual_values(item.id)?;
        first = first
            .into_iter()
            .chain(values.first().map(|value| value.date))
            .min();
    }
    Ok(first)
}

/// All items by name, with their value of today.
#[command(async)]
pub fn manual_items(portfolio: State<'_, Portfolio>) -> Result<Vec<ManualItemData>> {
    let today = portfolio.today();
    portfolio.with(|store| {
        let items = store.manual_items()?.into_iter().map(|item| {
            let current = store.manual_value_on(item.id, today)?;
            let current = current.map(|value| CurrentValue {
                ended: value.amount.get().is_zero(),
                old: is_old(&value, today),
                value: value.into(),
            });
            Ok(ManualItemData::new(item, current))
        });
        items.collect()
    })
}

/// Records a new item with its first value, both of them or none.
#[command(async)]
pub fn add_manual_item(
    portfolio: State<'_, Portfolio>,
    item: ManualItemData,
    value: ManualValueData,
) -> Result<()> {
    let item = ManualItem::try_from(item)?;
    let first = value.read()?;
    portfolio.with(|store| {
        // A first try whose answer was lost saved both.
        let is_same = match store.manual_item(item.id) {
            Ok(existing) => {
                let value = store.manual_value_on(item.id, first.0)?;
                existing == item && value.is_some_and(|value| (value.date, value.amount) == first)
            }
            Err(portfolio_core::Error::NotFound(_)) => {
                return Ok(store.add_manual_item(&item, first)?);
            }
            Err(error) => return Err(error.into()),
        };
        is_same.then_some(()).ok_or(ApiError::IdTaken)
    })
}

/// Its values keep their numbers, even if the currency changes.
#[command(async)]
pub fn update_manual_item(portfolio: State<'_, Portfolio>, item: ManualItemData) -> Result<()> {
    let item = ManualItem::try_from(item)?;
    portfolio.with(|store| Ok(store.update_manual_item(&item)?))
}

#[command(async)]
pub fn delete_manual_item(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "item")?;
    portfolio.with(|store| Ok(store.delete_manual_item(id)?))
}

/// By date.
#[command(async)]
pub fn manual_values(portfolio: State<'_, Portfolio>, item: &str) -> Result<Vec<ManualValueData>> {
    let item = parse(item, "item")?;
    let values = portfolio.with(|store| Ok(store.manual_values(item)?))?;
    Ok(values.into_iter().map(Into::into).collect())
}

/// Records a value, replacing the one of the same day.
#[command(async)]
pub fn set_manual_value(
    portfolio: State<'_, Portfolio>,
    item: &str,
    value: ManualValueData,
) -> Result<()> {
    let item = parse(item, "item")?;
    let (date, amount) = value.read()?;
    let value = ManualValue { item, date, amount };
    portfolio.with(|store| Ok(store.set_manual_value(&value)?))
}

#[command(async)]
pub fn delete_manual_value(portfolio: State<'_, Portfolio>, item: &str, date: &str) -> Result<()> {
    let (item, date) = (parse(item, "item")?, self::date(date)?);
    portfolio.with(|store| Ok(store.delete_manual_value(item, date)?))
}

/// Evolution of the value of an item, in its currency.
#[command(async)]
pub fn manual_evolution(
    portfolio: State<'_, Portfolio>,
    item: &str,
    period: PeriodChoice,
    visible: Option<Visible>,
) -> Result<SeriesData<String>> {
    let item: ManualItemId = parse(item, "item")?;
    let today = portfolio.today();
    portfolio.with(|store| {
        let first = store.manual_values(item)?.first().map(|value| value.date);
        let period: Period = period_of(&period, today, first)?;
        let series = store.manual_series(item, period, window(visible.as_ref(), period)?)?;
        Ok(SeriesData::new(
            series,
            false,
            Vec::new(),
            Old::Marked,
            |amount| decimal_text(amount.get()),
        ))
    })
}
