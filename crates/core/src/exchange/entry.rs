//! One event as named texts, which is how files hold it.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

use crate::domain::{TransactionKind, code_enum};

code_enum!(
    /// What a text of an event means. The codes are the names in the files: they never change.
    Field {
        Date = "date",
        /// Local time, `HH:MM`.
        Time = "time",
        /// An [`EventKind`].
        Kind = "type",
        Account = "account",
        /// Name of the asset, or of the manual item of a value.
        Asset = "asset",
        Symbol = "symbol",
        /// Only read: the portfolio has no field for it.
        Isin = "isin",
        Quantity = "quantity",
        /// Of one unit.
        Price = "price",
        /// Gross amount of an income, amount of a cash entry, or value of a manual item. For a
        /// trade, only read: the total its price comes from if there is none.
        Amount = "amount",
        /// Of the price or the amount.
        Currency = "currency",
        Fee = "fee",
        FeeCurrency = "fee_currency",
        Tax = "tax",
        Note = "note",
        /// Units before a split.
        SplitFrom = "split_from",
        /// Units after a split.
        SplitTo = "split_to",
        AccountCurrency = "account_currency",
        /// Kind of the asset or of the manual item.
        AssetKind = "asset_kind",
        AssetCurrency = "asset_currency",
        Id = "id",
        AccountId = "account_id",
        /// Of the asset or of the manual item.
        AssetId = "asset_id",
        /// Names of the tags of a transaction or an income, with semicolons between them.
        Tags = "tags",
        /// The same for its asset.
        AssetTags = "asset_tags",
    }
);

impl Field {
    /// In the order of the columns of a file.
    pub const ALL: [Self; 25] = [
        Self::Date,
        Self::Time,
        Self::Kind,
        Self::Account,
        Self::Asset,
        Self::Symbol,
        Self::Isin,
        Self::Quantity,
        Self::Price,
        Self::Amount,
        Self::Currency,
        Self::Fee,
        Self::FeeCurrency,
        Self::Tax,
        Self::Note,
        Self::SplitFrom,
        Self::SplitTo,
        Self::AccountCurrency,
        Self::AssetKind,
        Self::AssetCurrency,
        Self::Id,
        Self::AccountId,
        Self::AssetId,
        Self::Tags,
        Self::AssetTags,
    ];

    pub(super) const fn is_tags(self) -> bool {
        matches!(self, Self::Tags | Self::AssetTags)
    }

    pub(super) const fn is_number(self) -> bool {
        matches!(
            self,
            Self::Quantity | Self::Price | Self::Amount | Self::Fee | Self::Tax
        )
    }
}

code_enum!(
    /// What happened, or what is known.
    EventKind {
        Buy = "buy",
        Sell = "sell",
        /// Sale of borrowed units.
        ShortSell = "short_sell",
        /// Purchase that returns borrowed units.
        BuyBack = "buy_back",
        Dividend = "dividend",
        Interest = "interest",
        /// Paid to borrow units.
        BorrowFee = "borrow_fee",
        /// Paid to the lender of units sold short.
        OwedDividend = "owed_dividend",
        Deposit = "deposit",
        Withdrawal = "withdrawal",
        /// Known cash of an account.
        Balance = "balance",
        /// Value of a manual item.
        Value = "value",
        Split = "split",
    }
);

impl EventKind {
    /// Kind of the transaction it records, if it records one.
    pub(super) const fn trade(self) -> Option<TransactionKind> {
        match self {
            Self::Buy => Some(TransactionKind::Buy),
            Self::Sell => Some(TransactionKind::Sell),
            Self::ShortSell => Some(TransactionKind::ShortSell),
            Self::BuyBack => Some(TransactionKind::BuyBack),
            _ => None,
        }
    }

    /// Whether only a version of the application that knows units sold short understands it.
    pub(super) const fn is_short(self) -> bool {
        matches!(
            self,
            Self::ShortSell | Self::BuyBack | Self::BorrowFee | Self::OwedDividend
        )
    }

    pub(super) const fn has_account(self) -> bool {
        !matches!(self, Self::Value | Self::Split)
    }

    /// Whether it can have an asset. That of a value is a manual item.
    pub(super) const fn has_asset(self) -> bool {
        !matches!(self, Self::Deposit | Self::Withdrawal | Self::Balance)
    }
}

/// The texts of one event. A field without text is absent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Entry(BTreeMap<Field, String>);

impl Entry {
    pub(super) fn get(&self, field: Field) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    /// Whether it says which asset it is about, other than by a name.
    pub(super) fn has_asset_code(&self) -> bool {
        let codes = [Field::AssetId, Field::Isin, Field::Symbol];
        codes.iter().any(|field| self.0.contains_key(field))
    }

    /// An empty text leaves the field as it was.
    pub(super) fn set(&mut self, field: Field, text: impl Into<String>) {
        let text = text.into();
        if !text.is_empty() {
            self.0.insert(field, text);
        }
    }

    /// Takes the texts it lacks from what describes its account or asset.
    pub(super) fn complete(&mut self, description: &Self) {
        for (field, text) in &description.0 {
            self.0.entry(*field).or_insert_with(|| text.clone());
        }
    }

    pub(super) fn with(mut self, field: Field, text: impl ToString) -> Self {
        self.set(field, text.to_string());
        self
    }
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(field, text)| (field.code(), text)))
    }
}
