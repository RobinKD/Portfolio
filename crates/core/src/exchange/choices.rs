//! How to understand a file. The user sees all of it and can change it.

use std::{collections::BTreeMap, str::FromStr};

use serde::{Deserialize, Serialize};

use super::{
    DateOrder, DecimalSign,
    entry::{EventKind, Field},
};
use crate::domain::{AccountId, AssetId, AssetKind, Currency, serde_as_text};

/// What an import does with the rows of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    Kind(EventKind),
    /// A purchase, or a sale if its quantity is negative.
    Trade,
    /// A deposit, or a withdrawal if its amount is negative.
    Transfer,
    LeaveOut,
}

impl Meaning {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Kind(kind) => kind.code(),
            Self::Trade => "trade",
            Self::Transfer => "transfer",
            Self::LeaveOut => LEAVE_OUT,
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "trade" => Some(Self::Trade),
            "transfer" => Some(Self::Transfer),
            LEAVE_OUT => Some(Self::LeaveOut),
            code => EventKind::from_code(code).map(Self::Kind),
        }
    }
}

serde_as_text!(
    Meaning,
    |meaning: &Meaning| meaning.code(),
    Meaning::from_code
);

const LEAVE_OUT: &str = "leave_out";
const NEW: &str = "new";

/// Where the rows of an account or asset of the file go. Its text is `new`, `leave_out` or an
/// identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<T> {
    New,
    Existing(T),
    LeaveOut,
}

impl<T: ToString> Target<T> {
    pub(super) fn text(&self) -> String {
        match self {
            Self::New => NEW.to_owned(),
            Self::LeaveOut => LEAVE_OUT.to_owned(),
            Self::Existing(id) => id.to_string(),
        }
    }
}

impl<T: FromStr> Target<T> {
    fn from_text(text: &str) -> Option<Self> {
        match text {
            NEW => Some(Self::New),
            LEAVE_OUT => Some(Self::LeaveOut),
            id => id.parse().ok().map(Self::Existing),
        }
    }
}

serde_as_text!(
    Target<AccountId>,
    |target: &Self| target.text(),
    Self::from_text
);
serde_as_text!(
    Target<AssetId>,
    |target: &Self| target.text(),
    Self::from_text
);

/// What the user chose, or what the file suggests. Whatever is absent is detected, asked, or
/// refuses the rows that need it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choices {
    /// Column of each field.
    pub columns: BTreeMap<Field, usize>,
    pub dates: Option<DateOrder>,
    pub numbers: Option<DecimalSign>,
    /// By the text in the file, as [`KindFound`](super::KindFound) names it.
    pub kinds: BTreeMap<String, Meaning>,
    /// For the rows without a kind.
    pub default_kind: Option<Meaning>,
    /// For the rows without an account.
    pub account: Option<AccountId>,
    /// The same, for an account to create.
    pub account_name: Option<String>,
    /// For the amounts without a currency.
    pub currency: Option<Currency>,
    /// Whether the total of a trade, from which its price is computed, counts the fee.
    pub total_with_fee: bool,
    /// By the key of the account in the file.
    pub accounts: BTreeMap<String, Target<AccountId>>,
    pub assets: BTreeMap<String, Target<AssetId>>,
    /// Kinds of new assets, by the key of the asset in the file.
    pub asset_kinds: BTreeMap<String, AssetKind>,
    /// For the other new assets, unless the file tells.
    pub default_asset_kind: Option<AssetKind>,
    /// Whether to add the rows that the import finds [doubtful](super::Status::Doubtful).
    pub doubtful: bool,
    /// Rows to add or to leave out, whatever the import proposes, by number.
    pub rows: BTreeMap<u32, bool>,
}
