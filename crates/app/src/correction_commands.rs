//! Commands to change a transaction or a split together with the sales that block it.

use jiff::civil::Date;
use portfolio_core::{
    BlockedSale, Blockers, Edit, NewQuantity, Store,
    domain::{AccountId, Amount, AssetId, Quantity, Split, Transaction, TransactionId},
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    commands::{require_free_day, was_added},
    data::{SplitData, TransactionData, date as parse_date, decimal_text, number, parse},
};

type Result<T> = std::result::Result<T, ApiError>;

/// What the user is saving or deleting, as in the commands for a change alone.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ChangeData {
    Save {
        transaction: TransactionData,
        is_new: bool,
    },
    Delete {
        id: String,
    },
    SaveSplit {
        split: SplitData,
        old_date: Option<String>,
    },
    DeleteSplit {
        asset: String,
        date: String,
    },
    /// Only the sales of a holding, which a merge left with more of them than units.
    Correct {
        account: String,
        asset: String,
    },
}

enum Change {
    Add(Transaction),
    Update(Transaction),
    Delete(TransactionId),
    AddSplit(Split),
    UpdateSplit(Date, Split),
    DeleteSplit(AssetId, Date),
    Correct(AccountId, AssetId),
}

impl TryFrom<ChangeData> for Change {
    type Error = ApiError;

    fn try_from(data: ChangeData) -> Result<Self> {
        Ok(match data {
            ChangeData::Save {
                transaction,
                is_new: true,
            } => Self::Add(transaction.try_into()?),
            ChangeData::Save { transaction, .. } => Self::Update(transaction.try_into()?),
            ChangeData::Delete { id } => Self::Delete(parse(&id, "transaction")?),
            ChangeData::SaveSplit { split, old_date } => match old_date {
                Some(day) => Self::UpdateSplit(parse_date(&day)?, split.try_into()?),
                None => Self::AddSplit(split.try_into()?),
            },
            ChangeData::DeleteSplit { asset, date } => {
                Self::DeleteSplit(parse(&asset, "asset")?, parse_date(&date)?)
            }
            ChangeData::Correct { account, asset } => {
                Self::Correct(parse(&account, "account")?, parse(&asset, "asset")?)
            }
        })
    }
}

impl Change {
    /// `None` if a first try, whose answer was lost, already made it.
    fn edit(&self, store: &Store) -> Result<Option<Edit<'_>>> {
        Ok(Some(match self {
            Self::Add(new) => {
                if was_added(store.transaction(new.id), new)? {
                    return Ok(None);
                }
                Edit::Add(new)
            }
            Self::Update(transaction) => Edit::Update(transaction),
            Self::Delete(id) => Edit::Delete(*id),
            Self::AddSplit(split) => {
                require_free_day(store, split)?;
                Edit::SetSplit(split)
            }
            Self::UpdateSplit(old_date, split) => Edit::UpdateSplit(*old_date, split),
            Self::DeleteSplit(asset, date) => Edit::DeleteSplit(*asset, *date),
            Self::Correct(account, asset) => Edit::Correct(*account, *asset),
        }))
    }
}

/// A sale of more than what is held at that moment.
#[derive(Debug, Serialize, Deserialize)]
pub struct BlockedSaleData {
    sale: TransactionData,
    /// The most it can sell; zero if nothing is left for it.
    held: String,
}

impl From<BlockedSale> for BlockedSaleData {
    fn from(BlockedSale { sale, held }: BlockedSale) -> Self {
        Self {
            sale: sale.into(),
            held: decimal_text(held),
        }
    }
}

impl TryFrom<BlockedSaleData> for BlockedSale {
    type Error = ApiError;

    fn try_from(BlockedSaleData { sale, held }: BlockedSaleData) -> Result<Self> {
        Ok(Self {
            sale: sale.try_into()?,
            held: number(&held, "quantity", Ok)?,
        })
    }
}

#[derive(Debug, Default, Serialize)]
pub struct BlockersData {
    /// What is held, if the entered sale itself is of more than that.
    own: Option<String>,
    sales: Vec<BlockedSaleData>,
}

impl From<Blockers> for BlockersData {
    fn from(Blockers { own, sales }: Blockers) -> Self {
        Self {
            own: own.map(decimal_text),
            sales: sales.into_iter().map(Into::into).collect(),
        }
    }
}

/// The new quantity of a sale; zero deletes it.
#[derive(Debug, Deserialize)]
pub struct NewQuantityData {
    id: String,
    quantity: String,
}

impl TryFrom<NewQuantityData> for NewQuantity {
    type Error = ApiError;

    fn try_from(data: NewQuantityData) -> Result<Self> {
        let quantity = number(&data.quantity, "quantity", Amount::new)?;
        // Only zero is refused here.
        Ok((
            parse(&data.id, "transaction")?,
            Quantity::new(quantity.get()).ok(),
        ))
    }
}

/// The sales that block the change once others have these new quantities. Changes nothing.
#[command(async)]
pub fn blockers(
    portfolio: State<'_, Portfolio>,
    change: ChangeData,
    quantities: Vec<NewQuantityData>,
) -> Result<BlockersData> {
    let change = Change::try_from(change)?;
    let quantities = converted(quantities)?;
    portfolio.with(|store| {
        let Some(edit) = change.edit(store)? else {
            return Ok(BlockersData::default());
        };
        Ok(store.blockers(edit, &quantities)?.into())
    })
}

/// Makes the change and gives the sales their new quantities, all of it or nothing. `shown` is what
/// the user saw of the blockers, without new quantities.
#[command(async)]
pub fn save_with_sales(
    portfolio: State<'_, Portfolio>,
    change: ChangeData,
    shown: Vec<BlockedSaleData>,
    quantities: Vec<NewQuantityData>,
) -> Result<()> {
    let change = Change::try_from(change)?;
    let shown: Vec<BlockedSale> = converted(shown)?;
    let quantities = converted(quantities)?;
    portfolio.with(|store| match change.edit(store)? {
        Some(edit) => Ok(store.edit_with_sales(edit, &shown, &quantities)?),
        None => Ok(()),
    })
}

fn converted<T: TryInto<U, Error = ApiError>, U>(items: Vec<T>) -> Result<Vec<U>> {
    items.into_iter().map(TryInto::try_into).collect()
}
