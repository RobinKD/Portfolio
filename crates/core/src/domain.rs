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
    math::{div, mul, sub},
};

/// Exchanges a type with the interface as its text. `$read` gives `None` for an unknown one.
macro_rules! serde_as_text {
    ($name:ty, $write:expr, $read:expr) => {
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(
                &self,
                to: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                to.collect_str(&$write(self))
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                from: D,
            ) -> std::result::Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(from)?;
                $read(&text).ok_or_else(|| serde::de::Error::custom("unknown value"))
            }
        }
    };
}
pub(crate) use serde_as_text;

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

        serde_as_text!($name, |id: &$name| id.0, |text: &str| text.parse().ok());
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
id_type!(
    /// Identifies an [`Income`].
    IncomeId
);

id_type!(
    /// Identifies a [`CashEntry`].
    CashEntryId
);
id_type!(
    /// Identifies a [`ManualItem`].
    ManualItemId
);
id_type!(
    /// Identifies an [`Alert`].
    AlertId
);

id_type!(
    /// Identifies a [`Tag`](crate::Tag).
    TagId
);

impl IncomeId {
    /// The same on every device, so that a dividend confirmed on two of them is one income.
    pub(crate) fn of_dividend(account: AccountId, asset: AssetId, ex_date: Date) -> Self {
        let day = i32::from(ex_date.year()) * 10_000
            + i32::from(ex_date.month()) * 100
            + i32::from(ex_date.day());
        // Both identifiers are random, so what they are mixed to is too. The day goes to the last
        // bytes, because the version and the variant take some bits of the others.
        let mixed = account.0.as_u128() ^ asset.0.as_u128() ^ u128::from(day.unsigned_abs());
        Self(uuid::Builder::from_custom_bytes(mixed.to_be_bytes()).into_uuid())
    }
}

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

        $crate::domain::serde_as_text!($name, |value: &$name| value.code(), $name::from_code);
    };
}
pub(crate) use code_enum;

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
    /// Kind of a [`ManualItem`], which also tells whether it is owned or owed.
    ItemKind {
        RealEstate = "real_estate",
        Savings = "savings",
        Vehicle = "vehicle",
        OtherAsset = "other_asset",
        Mortgage = "mortgage",
        Loan = "loan",
        OtherDebt = "other_debt",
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
        /// Sale of units borrowed from a broker, which are owed until they are bought back.
        ShortSell = "short_sell",
        /// Purchase that returns borrowed units.
        BuyBack = "buy_back",
    }
);

impl TransactionKind {
    /// Whether it adds units, held or owed, rather than taking some away.
    #[must_use]
    pub const fn opens(self) -> bool {
        matches!(self, Self::Buy | Self::ShortSell)
    }

    /// Whether its amount comes in rather than goes out.
    #[must_use]
    pub const fn is_sale(self) -> bool {
        matches!(self, Self::Sell | Self::ShortSell)
    }
}

code_enum!(
    /// Side of the threshold of an [`Alert`] on which it is reached. The threshold is on both.
    Side {
        Above = "above",
        Below = "below",
    }
);

impl ItemKind {
    /// Whether it is money owed rather than something owned.
    #[must_use]
    pub const fn is_debt(self) -> bool {
        match self {
            Self::RealEstate | Self::Savings | Self::Vehicle | Self::OtherAsset => false,
            Self::Mortgage | Self::Loan | Self::OtherDebt => true,
        }
    }
}

/// Trimmed text that is not empty: a name or a symbol.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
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
    /// Money that goes somewhere, greater than zero.
    Sum,
    "an amount of money",
    |value| value <= Decimal::ZERO,
    Error::NotPositive
);
decimal_type!(
    /// Exchange rate, greater than zero.
    Rate,
    "an exchange rate",
    |value| value <= Decimal::ZERO,
    Error::NotPositive
);

decimal_type!(
    /// Percentage, greater than zero.
    Percent,
    "a percentage",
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

/// Purchase or sale, of units held or borrowed, exactly as it happened: later splits do not change
/// it.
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
    /// Quantity times price, without the fee, in the currency of the price. `None` if it is too
    /// large to be written.
    #[must_use]
    pub fn total(&self) -> Option<Decimal> {
        mul(self.quantity.get(), self.unit_price.get()).ok()
    }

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

/// What was paid, and by what. Some of it is paid by the user: see [`is_cost`](Self::is_cost).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncomeKind {
    /// Paid by an asset.
    Dividend(AssetId),
    /// Paid by an asset, or for the money of the account.
    Interest(Option<AssetId>),
    /// Paid by the user to borrow units of an asset.
    BorrowFee(AssetId),
    /// Paid by the user to the lender of the units, who would have received it.
    OwedDividend(AssetId),
}

impl IncomeKind {
    /// Stable text code of the kind.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Dividend(_) => "dividend",
            Self::Interest(_) => "interest",
            Self::BorrowFee(_) => "borrow_fee",
            Self::OwedDividend(_) => "owed_dividend",
        }
    }

    /// `None` if the code is unknown, or without an asset for anything but interest.
    #[must_use]
    pub fn from_code(code: &str, asset: Option<AssetId>) -> Option<Self> {
        match code {
            "dividend" => asset.map(Self::Dividend),
            "interest" => Some(Self::Interest(asset)),
            "borrow_fee" => asset.map(Self::BorrowFee),
            "owed_dividend" => asset.map(Self::OwedDividend),
            _ => None,
        }
    }

    /// Whether the user pays it, because of units sold short.
    #[must_use]
    pub const fn is_cost(self) -> bool {
        matches!(self, Self::BorrowFee(_) | Self::OwedDividend(_))
    }

    #[must_use]
    pub const fn asset(self) -> Option<AssetId> {
        match self {
            Self::Dividend(asset) | Self::BorrowFee(asset) | Self::OwedDividend(asset) => {
                Some(asset)
            }
            Self::Interest(asset) => asset,
        }
    }
}

/// Money received, or paid for a [cost](IncomeKind::is_cost): a gross amount above zero, and the part of it withheld as tax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payment {
    gross: Amount,
    tax: Amount,
}

impl Payment {
    pub fn new(gross: Amount, tax: Amount) -> Result<Self> {
        if gross.get().is_zero() {
            return Err(Error::NotPositive("a gross amount"));
        }
        if tax > gross {
            return Err(Error::TaxAboveGross);
        }
        Ok(Self { gross, tax })
    }

    #[must_use]
    pub const fn gross(self) -> Amount {
        self.gross
    }

    #[must_use]
    pub const fn tax(self) -> Amount {
        self.tax
    }

    /// What is left after the tax.
    pub(crate) fn net(self) -> Result<Decimal> {
        sub(self.gross.get(), self.tax.get())
    }
}

/// A dividend or interest received, or a cost of units sold short, exactly as the user entered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Income {
    pub id: IncomeId,
    pub account: AccountId,
    pub kind: IncomeKind,
    /// Day of the payment. Its exchange rate is the one that converts the amounts.
    pub date: Date,
    pub payment: Payment,
    /// Of the gross amount and the tax.
    pub currency: Currency,
    pub note: Option<String>,
}

/// What the user knows about the cash of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashKind {
    /// What the account held at the close of the day, with everything of that day. It can be
    /// negative, for example with a broker that lends money.
    Balance(Decimal),
    Deposit(Sum),
    Withdrawal(Sum),
}

impl CashKind {
    /// Stable text code of the kind.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Balance(_) => "balance",
            Self::Deposit(_) => "deposit",
            Self::Withdrawal(_) => "withdrawal",
        }
    }

    /// `None` if the code is unknown. Only a balance can be zero or negative.
    pub fn from_code(code: &str, amount: Decimal) -> Result<Option<Self>> {
        Ok(Some(match code {
            "balance" => Self::Balance(amount),
            "deposit" => Self::Deposit(Sum::new(amount)?),
            "withdrawal" => Self::Withdrawal(Sum::new(amount)?),
            _ => return Ok(None),
        }))
    }

    /// The amount as the user entered it: a withdrawal is above zero.
    #[must_use]
    pub const fn amount(self) -> Decimal {
        match self {
            Self::Balance(amount) => amount,
            Self::Deposit(sum) | Self::Withdrawal(sum) => sum.get(),
        }
    }
}

/// A known balance, a deposit or a withdrawal of an account, exactly as the user entered it.
///
/// The cash of an account counts from its first known balance on, for each currency. A transfer or
/// a currency exchange is a withdrawal and a deposit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashEntry {
    pub id: CashEntryId,
    pub account: AccountId,
    pub kind: CashKind,
    pub date: Date,
    pub currency: Currency,
    pub note: Option<String>,
}

impl CashEntry {
    pub(crate) const fn is_balance(&self) -> bool {
        matches!(self.kind, CashKind::Balance(_))
    }
}

/// Something without a market price that counts in the net worth, or a debt. It is never part of the
/// results of the holdings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualItem {
    pub id: ManualItemId,
    pub name: Name,
    pub kind: ItemKind,
    /// Of all its values.
    pub currency: Currency,
    pub note: Option<String>,
}

/// What an item is worth at the close of a day, as the user knows it. Identified by item and date.
///
/// It applies until the next one, without any guess in between. Before the first one, the item
/// counts for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManualValue {
    pub item: ManualItemId,
    pub date: Date,
    /// What is still owed, for a debt. Zero once the item is sold or repaid.
    pub amount: Amount,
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

/// Something the user wants to be told once it happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub id: AlertId,
    pub rule: AlertRule,
    /// Not checked for now.
    pub paused: bool,
    pub note: Option<String>,
}

/// When an [`Alert`] is reached. For a percentage, [`Side::Above`] is a rise or a gain of at least
/// as much, and [`Side::Below`] a fall or a loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertRule {
    /// By the latest price of an asset.
    Price {
        asset: AssetId,
        side: Side,
        threshold: PriceThreshold,
    },
    /// By the latest price of an asset, compared with the one of the day before.
    DayChange {
        asset: AssetId,
        side: Side,
        percent: Percent,
    },
    /// By the latest price of an asset, compared with the average cost of the units held or the
    /// average price of those sold short, which gain when it falls.
    Gain {
        asset: AssetId,
        side: Side,
        percent: Percent,
    },
    /// By the market value of all holdings, with the gain of what is sold short, without cash, manual items and debts.
    Value {
        side: Side,
        amount: Sum,
        currency: Currency,
    },
}

impl AlertRule {
    /// Stable text code of the kind.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Price { .. } => "price",
            Self::DayChange { .. } => "day_change",
            Self::Gain { .. } => "gain",
            Self::Value { .. } => "value",
        }
    }

    #[must_use]
    pub const fn side(&self) -> Side {
        match self {
            Self::Price { side, .. }
            | Self::DayChange { side, .. }
            | Self::Gain { side, .. }
            | Self::Value { side, .. } => *side,
        }
    }

    #[must_use]
    pub const fn asset(&self) -> Option<AssetId> {
        match self {
            Self::Price { asset, .. }
            | Self::DayChange { asset, .. }
            | Self::Gain { asset, .. } => Some(*asset),
            Self::Value { .. } => None,
        }
    }

    /// The price, percentage or amount to reach, as it was entered.
    #[must_use]
    pub const fn threshold(&self) -> Decimal {
        match self {
            Self::Price { threshold, .. } => threshold.price.get(),
            Self::DayChange { percent, .. } | Self::Gain { percent, .. } => percent.get(),
            Self::Value { amount, .. } => amount.get(),
        }
    }

    /// The currency of the threshold, unless it is a percentage.
    #[must_use]
    pub const fn currency(&self) -> Option<Currency> {
        match self {
            Self::Price { threshold, .. } => Some(threshold.currency),
            Self::Value { currency, .. } => Some(*currency),
            Self::DayChange { .. } | Self::Gain { .. } => None,
        }
    }
}

/// A price as it was when the user entered it. Prices are adjusted for later splits, so it is too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceThreshold {
    pub price: Sum,
    /// The one of the asset on that day. The alert cannot be checked in another one.
    pub currency: Currency,
    /// Day the price is as of, see [`Store::threshold_day`](crate::Store::threshold_day). A split of
    /// this day is already in it, like in a transaction of the day.
    pub entered_on: Date,
}
