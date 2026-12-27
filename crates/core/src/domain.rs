//! Accounts, assets, transactions and market data.
//!
//! The rules on single values live in the types of the fields ([`Name`], [`Quantity`], [`Amount`],
//! [`Rate`]), so an entity that exists is valid.

use std::{fmt, num::NonZeroU32, str::FromStr};

use jiff::civil::{Date, Time};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{
    Error, Result,
    math::{div, mul},
};

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            #[must_use]
            pub fn random() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
                text.parse().map(Self)
            }
        }
    };
}

id_type!(
    /// Identifies an [`Account`].
    AccountId
);
id_type!(
    /// Identifies an [`Asset`].
    AssetId
);
id_type!(
    /// Identifies a [`Transaction`].
    TransactionId
);

/// An enum stored and exchanged as a fixed text code.
macro_rules! code_enum {
    ($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident = $code:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($(#[$variant_doc])* $variant),+
        }

        impl $name {
            /// Stable text code of the value.
            #[must_use]
            pub const fn code(self) -> &'static str {
                match self {
                    $(Self::$variant => $code),+
                }
            }

            /// Value of a text code, or `None` if it is unknown.
            #[must_use]
            pub fn from_code(code: &str) -> Option<Self> {
                match code {
                    $($code => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

code_enum!(
    /// Supported currencies.
    Currency {
        Eur = "EUR",
        Usd = "USD",
    }
);
code_enum!(
    /// Kind of an asset.
    AssetKind {
        Stock = "stock",
        Etf = "etf",
        Crypto = "crypto",
        Other = "other",
    }
);
code_enum!(
    /// Service that market data can be fetched from.
    Source {
        Yahoo = "yahoo",
        CoinGecko = "coingecko",
    }
);
code_enum!(
    /// Direction of a transaction.
    TransactionKind {
        Buy = "buy",
        Sell = "sell",
    }
);

/// Trimmed text that is not empty: a name or a symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(String);

impl Name {
    /// Trims the text and refuses an empty result.
    pub fn new(text: &str) -> Result<Self> {
        match text.trim() {
            "" => Err(Error::EmptyName),
            trimmed => Ok(Self(trimmed.to_owned())),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

macro_rules! decimal_type {
    ($(#[$doc:meta])* $name:ident, $label:literal, $is_invalid:expr, $error:path) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $name(Decimal);

        impl $name {
            pub fn new(value: Decimal) -> Result<Self> {
                if $is_invalid(value) {
                    return Err($error($label));
                }
                Ok(Self(value))
            }

            #[must_use]
            pub const fn get(self) -> Decimal {
                self.0
            }
        }
    };
}

decimal_type!(
    /// Number of units, greater than zero.
    Quantity,
    "a quantity",
    |value| value <= Decimal::ZERO,
    Error::NotPositive
);
decimal_type!(
    /// Price or fee, zero or more.
    Amount,
    "a price or fee",
    |value| value < Decimal::ZERO,
    Error::Negative
);
decimal_type!(
    /// Exchange rate, greater than zero.
    Rate,
    "an exchange rate",
    |value| value <= Decimal::ZERO,
    Error::NotPositive
);

impl Rate {
    /// The same amount in the other currency.
    pub fn exchange(self, amount: Decimal, from: Currency) -> Result<Decimal> {
        match from {
            Currency::Eur => mul(amount, self.0),
            Currency::Usd => div(amount, self.0),
        }
    }
}

/// Time of a day, to the minute. Its text is always `HH:MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Minute(Time);

impl Minute {
    #[must_use]
    pub const fn get(self) -> Time {
        self.0
    }
}

impl fmt::Display for Minute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0.hour(), self.0.minute())
    }
}

impl FromStr for Minute {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let time = Time::strptime("%H:%M", text).map(Self);
        // Only one text for each time.
        time.ok()
            .filter(|time| time.to_string() == text)
            .ok_or(Error::InvalidTime)
    }
}

/// Place where assets are held, such as a brokerage account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub name: Name,
    pub currency: Currency,
}

/// Something that can be bought and sold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: AssetId,
    pub name: Name,
    pub symbol: Option<Name>,
    pub kind: AssetKind,
    /// Currency of its prices. Each transaction has its own.
    pub currency: Currency,
}

/// Purchase or sale, exactly as it happened: later splits do not change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account: AccountId,
    pub asset: AssetId,
    pub kind: TransactionKind,
    pub date: Date,
    /// Where the user was. Only kept for them: it changes neither the order within a day nor any
    /// result.
    pub time: Option<Minute>,
    /// Units, as counted on that day.
    pub quantity: Quantity,
    /// Price of one unit, without the fee, as the user entered it.
    pub unit_price: Amount,
    pub price_currency: Currency,
    /// Total fee, as the user entered it.
    pub fee: Amount,
    pub fee_currency: Currency,
    pub note: Option<String>,
}

impl Transaction {
    /// Whether one of its amounts must be converted to get results in this currency.
    pub(crate) fn needs_rate(&self, results: Currency) -> bool {
        let amounts = [
            (self.unit_price, self.price_currency),
            (self.fee, self.fee_currency),
        ];
        amounts
            .iter()
            .any(|(amount, currency)| *currency != results && !amount.get().is_zero())
    }
}

/// Split of an asset: `denominator` units become `numerator` units. Identified by asset and date.
///
/// It applies before the transactions of its day. Stored prices are expected to be adjusted for
/// every recorded split, so record a split only once it has taken effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub asset: AssetId,
    /// First day with the new number of units.
    pub date: Date,
    /// Units after the split.
    pub numerator: NonZeroU32,
    /// Units before the split.
    pub denominator: NonZeroU32,
}

/// Who recorded a price or an exchange rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The user. A fetched value never replaces it.
    Manual,
    Fetched,
}

/// What a source calls an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub source: Source,
    /// Symbol or identifier at the source.
    pub symbol: Name,
}

/// Market price of an asset on a day. Identified by asset and date.
///
/// Prices are split-adjusted: a price from before a split is expressed in units of after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PricePoint {
    pub asset: AssetId,
    pub date: Date,
    /// Price of one unit, in the asset's currency.
    pub price: Amount,
    pub origin: Origin,
}

/// Exchange rate of a day. Identified by its date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeRate {
    pub date: Date,
    /// US dollars for one euro.
    pub usd_per_eur: Rate,
    pub origin: Origin,
}
