//! Entities as they cross the boundary to the interface: identifiers, dates and decimals are text,
//! so that JavaScript never rounds an amount.

use std::num::NonZeroU32;

use jiff::civil::Date;
use portfolio_core::{
    AutomaticBackup, CashBalance, CashGap, DividendKey, Error, NoBalance, ProposedDividend,
    ReceivedDividend, Summary, Units,
    domain::{
        Account, Amount, Asset, AssetKind, CashEntry, CashKind, Currency, ExchangeRate, Income,
        IncomeKind, Minute, Name, Origin, Payment, PricePoint, Quantity, Rate, Split, Transaction,
        TransactionKind,
    },
    recent_until,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::ApiError;

type Result<T> = std::result::Result<T, ApiError>;

/// An account. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
pub struct AccountData {
    id: String,
    name: String,
    currency: String,
}

impl From<Account> for AccountData {
    fn from(account: Account) -> Self {
        Self {
            id: account.id.to_string(),
            name: account.name.as_str().to_owned(),
            currency: account.currency.code().to_owned(),
        }
    }
}

impl TryFrom<AccountData> for Account {
    type Error = ApiError;

    fn try_from(data: AccountData) -> Result<Self> {
        Ok(Self {
            id: parse(&data.id, "account")?,
            name: Name::new(&data.name)?,
            currency: currency(&data.currency)?,
        })
    }
}

/// An asset. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
pub struct AssetData {
    id: String,
    name: String,
    symbol: Option<String>,
    kind: String,
    currency: String,
}

impl From<Asset> for AssetData {
    fn from(asset: Asset) -> Self {
        Self {
            id: asset.id.to_string(),
            name: asset.name.as_str().to_owned(),
            symbol: asset.symbol.map(|symbol| symbol.as_str().to_owned()),
            kind: asset.kind.code().to_owned(),
            currency: asset.currency.code().to_owned(),
        }
    }
}

impl TryFrom<AssetData> for Asset {
    type Error = ApiError;

    fn try_from(data: AssetData) -> Result<Self> {
        Ok(Self {
            id: parse(&data.id, "asset")?,
            name: Name::new(&data.name)?,
            symbol: filled(data.symbol).map(|s| Name::new(&s)).transpose()?,
            kind: AssetKind::from_code(&data.kind).ok_or(ApiError::Invalid { field: "kind" })?,
            currency: currency(&data.currency)?,
        })
    }
}

/// A purchase or sale, short or not. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionData {
    id: String,
    account: String,
    asset: String,
    kind: String,
    date: String,
    /// `HH:MM`, where the user was.
    time: Option<String>,
    quantity: String,
    unit_price: String,
    price_currency: String,
    fee: String,
    fee_currency: String,
    note: Option<String>,
}

impl From<Transaction> for TransactionData {
    fn from(transaction: Transaction) -> Self {
        Self {
            id: transaction.id.to_string(),
            account: transaction.account.to_string(),
            asset: transaction.asset.to_string(),
            kind: transaction.kind.code().to_owned(),
            date: transaction.date.to_string(),
            time: transaction.time.map(|time| time.to_string()),
            quantity: decimal_text(transaction.quantity.get()),
            unit_price: decimal_text(transaction.unit_price.get()),
            price_currency: transaction.price_currency.code().to_owned(),
            fee: decimal_text(transaction.fee.get()),
            fee_currency: transaction.fee_currency.code().to_owned(),
            note: transaction.note,
        }
    }
}

impl TryFrom<TransactionData> for Transaction {
    type Error = ApiError;

    fn try_from(data: TransactionData) -> Result<Self> {
        Ok(Self {
            id: parse(&data.id, "transaction")?,
            account: parse(&data.account, "account")?,
            asset: parse(&data.asset, "asset")?,
            kind: TransactionKind::from_code(&data.kind)
                .ok_or(ApiError::Invalid { field: "kind" })?,
            date: date(&data.date)?,
            time: time(data.time)?,
            quantity: number(&data.quantity, "quantity", Quantity::new)?,
            unit_price: number(&data.unit_price, "unit_price", Amount::new)?,
            price_currency: currency(&data.price_currency)?,
            fee: number(&data.fee, "fee", Amount::new)?,
            fee_currency: currency(&data.fee_currency)?,
            note: filled(data.note),
        })
    }
}

/// A transaction to show, with what the interface must not calculate.
#[derive(Debug, Serialize)]
pub struct ListedTransactionData {
    #[serde(flatten)]
    transaction: TransactionData,
    /// Quantity times price, in the currency of the price. `None` if it is too large.
    total: Option<String>,
}

impl From<Transaction> for ListedTransactionData {
    fn from(transaction: Transaction) -> Self {
        Self {
            total: transaction.total().map(decimal_text),
            transaction: transaction.into(),
        }
    }
}

/// Units of one account at the end of a day.
#[derive(Debug, Serialize)]
pub struct UnitsData {
    quantity: String,
    /// They are owed: they were sold short.
    short: bool,
}

impl From<Units> for UnitsData {
    fn from(units: Units) -> Self {
        Self {
            quantity: decimal_text(units.quantity),
            short: units.short,
        }
    }
}

/// A dividend or interest received, or a cost of units sold short. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
pub struct IncomeData {
    id: String,
    account: String,
    asset: Option<String>,
    kind: String,
    date: String,
    gross: String,
    /// Part of the gross amount.
    tax: String,
    currency: String,
    note: Option<String>,
}

impl From<Income> for IncomeData {
    fn from(income: Income) -> Self {
        Self {
            id: income.id.to_string(),
            account: income.account.to_string(),
            asset: income.kind.asset().map(|asset| asset.to_string()),
            kind: income.kind.code().to_owned(),
            date: income.date.to_string(),
            gross: decimal_text(income.payment.gross().get()),
            tax: decimal_text(income.payment.tax().get()),
            currency: income.currency.code().to_owned(),
            note: income.note,
        }
    }
}

impl TryFrom<IncomeData> for Income {
    type Error = ApiError;

    fn try_from(data: IncomeData) -> Result<Self> {
        let asset = filled(data.asset).map(|asset| parse(&asset, "asset"));
        let kind = match (data.kind.as_str(), asset.transpose()?) {
            ("dividend" | "borrow_fee" | "owed_dividend", None) => {
                return Err(ApiError::Invalid { field: "asset" });
            }
            (kind, asset) => IncomeKind::from_code(kind, asset),
        };
        Ok(Self {
            id: parse(&data.id, "income")?,
            account: parse(&data.account, "account")?,
            kind: kind.ok_or(ApiError::Invalid { field: "kind" })?,
            date: date(&data.date)?,
            payment: match kind {
                Some(kind) if kind.is_cost() => cost(&data.gross, &data.tax)?,
                _ => payment(&data.gross, &data.tax)?,
            },
            currency: currency(&data.currency)?,
            note: filled(data.note),
        })
    }
}

/// A known balance, a deposit or a withdrawal. The interface chooses the `id` of a new one.
#[derive(Debug, Serialize, Deserialize)]
pub struct CashEntryData {
    id: String,
    account: String,
    kind: String,
    date: String,
    /// Above zero, except for a balance.
    amount: String,
    currency: String,
    note: Option<String>,
}

impl From<CashEntry> for CashEntryData {
    fn from(entry: CashEntry) -> Self {
        Self {
            id: entry.id.to_string(),
            account: entry.account.to_string(),
            kind: entry.kind.code().to_owned(),
            date: entry.date.to_string(),
            amount: decimal_text(entry.kind.amount()),
            currency: entry.currency.code().to_owned(),
            note: entry.note,
        }
    }
}

impl TryFrom<CashEntryData> for CashEntry {
    type Error = ApiError;

    fn try_from(data: CashEntryData) -> Result<Self> {
        let amount = number(&data.amount, "amount", Ok)?;
        Ok(Self {
            id: parse(&data.id, "cash")?,
            account: parse(&data.account, "account")?,
            kind: CashKind::from_code(&data.kind, amount)?
                .ok_or(ApiError::Invalid { field: "kind" })?,
            date: date(&data.date)?,
            currency: currency(&data.currency)?,
            note: filled(data.note),
        })
    }
}

/// Cash of an account in one currency, at the close of a day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashBalanceData {
    pub account: String,
    currency: &'static str,
    /// `None` if an exchange rate is missing, an amount is too large or two balances are known.
    amount: Option<String>,
    too_large: bool,
    /// Day for which two different balances are known.
    disputed: Option<String>,
    /// Below zero once rounded to cents, unlike what a calculation leaves behind.
    negative: bool,
    /// Amounts in the other currency were converted since the known balance.
    estimated: bool,
    /// Day of the known balance it starts from.
    known: String,
}

impl From<CashBalance> for CashBalanceData {
    fn from(balance: CashBalance) -> Self {
        let too_large = balance.amount == Err(NoBalance::Overflow);
        let disputed = match balance.amount {
            Err(NoBalance::Two(date)) => Some(date.to_string()),
            _ => None,
        };
        let amount = balance.amount.ok();
        Self {
            too_large,
            disputed,
            account: balance.account.to_string(),
            currency: balance.currency.code(),
            negative: amount.is_some_and(|amount| amount.round_dp(2) < Decimal::ZERO),
            amount: amount.map(decimal_text),
            estimated: balance.estimated,
            known: balance.known.to_string(),
        }
    }
}

/// How far a known balance is from the computed one.
#[derive(Debug, Serialize)]
pub struct CashGapData {
    computed: String,
    difference: String,
    estimated: bool,
}

impl From<CashGap> for CashGapData {
    fn from(gap: CashGap) -> Self {
        Self {
            computed: decimal_text(gap.computed),
            difference: decimal_text(gap.difference),
            estimated: gap.estimated,
        }
    }
}

/// Names a reported dividend of one account.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendKeyData {
    account: String,
    asset: String,
    ex_date: String,
}

impl From<DividendKey> for DividendKeyData {
    fn from(key: DividendKey) -> Self {
        Self {
            account: key.account.to_string(),
            asset: key.asset.to_string(),
            ex_date: key.ex_date.to_string(),
        }
    }
}

impl TryFrom<DividendKeyData> for DividendKey {
    type Error = ApiError;

    fn try_from(data: DividendKeyData) -> Result<Self> {
        Ok(Self {
            account: parse(&data.account, "account")?,
            asset: parse(&data.asset, "asset")?,
            ex_date: date(&data.ex_date)?,
        })
    }
}

/// A reported dividend to confirm or ignore.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedDividendData {
    #[serde(flatten)]
    key: DividendKeyData,
    /// Id of the income it becomes once confirmed.
    income_id: String,
    /// Units held or owed then, in the units of today.
    quantity: String,
    /// The user owes it to the lender of these units.
    owed: bool,
    /// Whether a later split changed this number.
    adjusted: bool,
    /// For one of these units.
    amount: String,
    gross: String,
    currency: &'static str,
    /// At the rate of the last dividend of the holding, if it had any tax.
    usual_tax: Option<String>,
    /// Date of a dividend entered by hand that may be the same.
    entered: Option<String>,
}

impl From<ProposedDividend> for ProposedDividendData {
    fn from(proposed: ProposedDividend) -> Self {
        Self {
            income_id: proposed.key.income().to_string(),
            key: proposed.key.into(),
            quantity: decimal_text(proposed.quantity),
            owed: proposed.owed,
            adjusted: proposed.adjusted,
            amount: decimal_text(proposed.amount.get()),
            gross: decimal_text(proposed.gross),
            currency: proposed.currency.code(),
            usual_tax: proposed.usual_tax.map(decimal_text),
            entered: proposed.entered.map(|date| date.to_string()),
        }
    }
}

/// A proposed dividend as the user confirms it.
#[derive(Debug, Deserialize)]
pub struct ReceivedDividendData {
    #[serde(flatten)]
    key: DividendKeyData,
    owed: bool,
    date: String,
    gross: String,
    tax: String,
    currency: String,
    note: Option<String>,
}

impl TryFrom<ReceivedDividendData> for ReceivedDividend {
    type Error = ApiError;

    fn try_from(data: ReceivedDividendData) -> Result<Self> {
        Ok(Self {
            key: data.key.try_into()?,
            owed: data.owed,
            date: date(&data.date)?,
            payment: if data.owed {
                cost(&data.gross, &data.tax)?
            } else {
                payment(&data.gross, &data.tax)?
            },
            currency: currency(&data.currency)?,
            note: filled(data.note),
        })
    }
}

/// A split: `denominator` units become `numerator` units.
#[derive(Debug, Serialize, Deserialize)]
pub struct SplitData {
    asset: String,
    date: String,
    numerator: String,
    denominator: String,
}

impl From<Split> for SplitData {
    fn from(split: Split) -> Self {
        Self {
            asset: split.asset.to_string(),
            date: split.date.to_string(),
            numerator: split.numerator.to_string(),
            denominator: split.denominator.to_string(),
        }
    }
}

impl TryFrom<SplitData> for Split {
    type Error = ApiError;

    fn try_from(data: SplitData) -> Result<Self> {
        Ok(Self {
            asset: parse(&data.asset, "asset")?,
            date: date(&data.date)?,
            numerator: parse::<NonZeroU32>(&data.numerator, "numerator")?,
            denominator: parse::<NonZeroU32>(&data.denominator, "denominator")?,
        })
    }
}

/// The price of an asset on a day.
#[derive(Debug, Serialize, Deserialize)]
pub struct PriceData {
    asset: String,
    date: String,
    price: String,
    /// Whether it comes from a source. Not read: what the user saves is entered by hand.
    #[serde(skip_deserializing)]
    fetched: bool,
    /// Last day it can value the asset without a word. Not read either.
    #[serde(rename = "recentUntil", skip_deserializing)]
    recent_until: String,
}

impl From<PricePoint> for PriceData {
    fn from(point: PricePoint) -> Self {
        Self {
            asset: point.asset.to_string(),
            date: point.date.to_string(),
            price: decimal_text(point.price.get()),
            fetched: point.origin == Origin::Fetched,
            recent_until: recent_until(point.date).to_string(),
        }
    }
}

impl TryFrom<PriceData> for PricePoint {
    type Error = ApiError;

    fn try_from(data: PriceData) -> Result<Self> {
        Ok(Self {
            asset: parse(&data.asset, "asset")?,
            date: date(&data.date)?,
            price: number(&data.price, "price", Amount::new)?,
            origin: Origin::Manual,
        })
    }
}

/// The exchange rate of a day.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateData {
    date: String,
    usd_per_eur: String,
    #[serde(skip_deserializing)]
    fetched: bool,
}

impl From<ExchangeRate> for RateData {
    fn from(rate: ExchangeRate) -> Self {
        Self {
            date: rate.date.to_string(),
            usd_per_eur: decimal_text(rate.usd_per_eur.get()),
            fetched: rate.origin == Origin::Fetched,
        }
    }
}

impl TryFrom<RateData> for ExchangeRate {
    type Error = ApiError;

    fn try_from(data: RateData) -> Result<Self> {
        Ok(Self {
            date: date(&data.date)?,
            usd_per_eur: number(&data.usd_per_eur, "rate", Rate::new)?,
            origin: Origin::Manual,
        })
    }
}

/// What a portfolio contains, to recognise it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryData {
    accounts: i64,
    assets: i64,
    transactions: i64,
    incomes: i64,
    cash_entries: i64,
    manual_items: i64,
    alerts: i64,
    watched: i64,
    /// UTC time, such as `2024-01-31T12:00:00Z`.
    last_change: Option<String>,
}

impl From<Summary> for SummaryData {
    fn from(summary: Summary) -> Self {
        Self {
            accounts: summary.accounts,
            assets: summary.assets,
            transactions: summary.transactions,
            incomes: summary.incomes,
            cash_entries: summary.cash_entries,
            manual_items: summary.manual_items,
            alerts: summary.alerts,
            watched: summary.watched,
            last_change: summary.last_change.map(|time| time.to_string()),
        }
    }
}

/// What a restore would replace, by what.
#[derive(Debug, Serialize)]
pub struct Comparison {
    /// Number of the backup, which the confirmation gives back.
    pub id: u32,
    pub backup: SummaryData,
    /// `None` if the current portfolio cannot be read.
    pub current: Option<SummaryData>,
}

/// A backup the application made by itself.
#[derive(Debug, Serialize)]
pub struct AutomaticBackupData {
    name: String,
    /// UTC time.
    time: String,
    reason: &'static str,
}

impl From<AutomaticBackup> for AutomaticBackupData {
    fn from(backup: AutomaticBackup) -> Self {
        Self {
            name: backup.name(),
            time: backup.time.to_string(),
            reason: backup.reason.code(),
        }
    }
}

/// Every digit of a decimal, without trailing zeros.
pub fn decimal_text(value: Decimal) -> String {
    value.normalize().to_string()
}

pub fn currency(code: &str) -> Result<Currency> {
    Currency::from_code(code).ok_or(ApiError::Invalid { field: "currency" })
}

pub fn date(text: &str) -> Result<Date> {
    parse(text, "date")
}

/// A time to the minute, or `None` if nothing was entered.
pub fn time(text: Option<String>) -> Result<Option<Minute>> {
    filled(text).map(|text| parse(&text, "time")).transpose()
}

pub fn parse<T: std::str::FromStr>(text: &str, field: &'static str) -> Result<T> {
    text.parse().map_err(|_| ApiError::Invalid { field })
}

pub fn payment(gross: &str, tax: &str) -> Result<Payment> {
    let gross = number(gross, "gross", Amount::new)?;
    if gross.get().is_zero() {
        return Err(ApiError::NotPositive { field: "gross" });
    }
    Ok(Payment::new(gross, number(tax, "tax", Amount::new)?)?)
}

/// What the user pays for units sold short. Nothing is withheld from it.
fn cost(gross: &str, tax: &str) -> Result<Payment> {
    let cost = payment(gross, tax)?;
    if cost.tax().get().is_zero() {
        Ok(cost)
    } else {
        Err(ApiError::Invalid { field: "tax" })
    }
}

/// Parses a decimal and checks it with the constructor of its type.
pub fn number<T>(
    text: &str,
    field: &'static str,
    new: fn(Decimal) -> portfolio_core::Result<T>,
) -> Result<T> {
    // Exact: more digits than a decimal holds are refused, not rounded.
    let value = Decimal::from_str_exact(text).map_err(|_| ApiError::Invalid { field })?;
    new(value).map_err(|error| match error {
        Error::NotPositive(_) => ApiError::NotPositive { field },
        Error::Negative(_) => ApiError::Negative { field },
        Error::OutOfRange(_) => ApiError::Invalid { field },
        other => other.into(),
    })
}

/// Trimmed text, or `None` if nothing was entered.
pub fn filled(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}
