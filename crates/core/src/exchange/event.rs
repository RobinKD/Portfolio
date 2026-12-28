//! From the texts of a row to what the portfolio records.

use std::num::NonZeroU32;

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::Serialize;

use super::{
    choices::{Choices, Meaning},
    entry::{Entry, EventKind, Field},
    moment::{DateError, DateOrder, read_date, read_time},
    number::{DecimalSign, WrittenNumber},
    words,
};
use crate::domain::{
    AccountId, Amount, AssetId, CashEntry, CashEntryId, CashKind, Currency, Income, IncomeId,
    IncomeKind, ManualItemId, ManualValue, Minute, Payment, Quantity, Split, Sum, Transaction,
    TransactionId, TransactionKind, code_enum,
};

/// Larger numbers are mistakes, and too many of them could no longer be added up.
const MAX_AMOUNT: i64 = 1_000_000_000_000_000;
/// Digits of a computed price that has no end, such as 100 / 3.
const PRICE_DIGITS: u32 = 15;

code_enum!(
    /// Why a row cannot be added, or is not without the word of the user.
    Cause {
        Missing = "missing",
        Invalid = "invalid",
        /// A date or a number that can be read in two ways.
        Ambiguous = "ambiguous",
        /// Such as a purchase of a negative quantity, or a dividend below zero.
        Sign = "sign",
        TaxAboveGross = "tax_above_gross",
        TooLarge = "too_large",
        /// More cells than columns: a separator inside a text without quotes, probably.
        TooManyCells = "too_many_cells",
        RepeatedId = "repeated_id",
        /// There can be one balance, value or split a day, and there is another one.
        DayTaken = "day_taken",
        /// More units sold than held, on that day or later.
        Oversell = "oversell",
        /// More units bought back than were sold short.
        OverBuyBack = "over_buy_back",
        /// The account would both hold units of the asset and owe some.
        HeldAndShort = "held_and_short",
        /// The amount is not the quantity times the price: one of them, or their currency, can have
        /// been misread.
        Mismatch = "mismatch",
        /// A fee or a tax that this kind of event cannot record.
        Unused = "unused",
        Future = "future",
        /// The portfolio has almost the same, a few days apart or at another price.
        Similar = "similar",
    }
);

/// Why a row is refused, and by which of its texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub cause: Cause,
    pub field: Option<Field>,
}

/// Enough decimals to compare two totals.
const TOTAL_DIGITS: u32 = 8;
/// 2% of a total.
const SMALL_COSTS: Decimal = Decimal::from_parts(2, 0, 0, false, 2);
/// 0.05.
const ROUNDING: Decimal = Decimal::from_parts(5, 0, 0, false, 2);

type Result<T> = std::result::Result<T, Refusal>;

impl Refusal {
    pub(super) const fn new(cause: Cause) -> Self {
        Self { cause, field: None }
    }

    pub(super) const fn of(cause: Cause, field: Field) -> Self {
        let field = Some(field);
        Self { cause, field }
    }
}

/// An event ready to be recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Event {
    Trade(Transaction),
    Income(Income),
    Cash(CashEntry),
    Value(ManualValue),
    Split(Split),
}

/// Where a row goes. What its kind does not need is absent.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Place {
    pub(super) account: Option<AccountId>,
    pub(super) asset: Option<AssetId>,
    pub(super) item: Option<ManualItemId>,
}

/// How the texts of a file are read.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reader {
    pub(super) dates: Option<DateOrder>,
    pub(super) numbers: Option<DecimalSign>,
    pub(super) currency: Option<Currency>,
    pub(super) total_with_fee: bool,
    /// The last day that can be today for the user.
    pub(super) last_day: Date,
}

impl Reader {
    pub(super) const fn new(
        choices: &Choices,
        dates: Option<DateOrder>,
        numbers: Option<DecimalSign>,
        last_day: Date,
    ) -> Self {
        Self {
            dates,
            numbers,
            currency: choices.currency,
            total_with_fee: choices.total_with_fee,
            last_day,
        }
    }

    /// `None` for a row to leave out.
    pub(super) fn kind(self, entry: &Entry, meaning: Meaning) -> Result<Option<EventKind>> {
        Ok(Some(match meaning {
            Meaning::Kind(kind) => kind,
            Meaning::Trade if self.is_negative(entry, Field::Quantity)? => EventKind::Sell,
            Meaning::Trade => EventKind::Buy,
            Meaning::Transfer if self.is_negative(entry, Field::Amount)? => EventKind::Withdrawal,
            Meaning::Transfer => EventKind::Deposit,
            Meaning::LeaveOut => return Ok(None),
        }))
    }

    pub(super) fn event(self, entry: &Entry, kind: EventKind, place: Place) -> Result<Event> {
        let (date, time) = self.moment(entry)?;
        match kind {
            EventKind::Buy | EventKind::Sell | EventKind::ShortSell | EventKind::BuyBack => {
                self.trade(entry, kind, (date, time), place)
            }
            EventKind::Dividend
            | EventKind::Interest
            | EventKind::BorrowFee
            | EventKind::OwedDividend => self.income(entry, kind, date, place),
            EventKind::Deposit | EventKind::Withdrawal | EventKind::Balance => {
                self.cash(entry, kind, date, place)
            }
            EventKind::Value => Ok(Event::Value(ManualValue {
                item: found(place.item, Field::Asset)?,
                date,
                amount: not_negative(self.required(entry, Field::Amount)?, Field::Amount)?,
            })),
            EventKind::Split => Ok(Event::Split(Split {
                asset: found(place.asset, Field::Asset)?,
                date,
                numerator: units(entry, Field::SplitTo)?,
                denominator: units(entry, Field::SplitFrom)?,
            })),
        }
    }

    /// Why an event that could be recorded is perhaps not what the file means.
    pub(super) fn doubt(self, entry: &Entry, event: &Event) -> Option<Refusal> {
        // What this application exported was entered like that.
        let is_ours = [Field::AccountId, Field::AssetId]
            .iter()
            .any(|field| entry.get(*field).is_some());
        let (date, unused): (_, &[Field]) = match event {
            Event::Trade(trade) => {
                if self.differs_from_total(entry, trade) {
                    return Some(Refusal::of(Cause::Mismatch, Field::Amount));
                }
                (trade.date, &[Field::Tax])
            }
            Event::Income(income) if income.kind.is_cost() => {
                (income.date, &[Field::Fee, Field::Tax])
            }
            Event::Income(income) => (income.date, &[Field::Fee]),
            Event::Cash(entry) => (entry.date, &[Field::Fee]),
            Event::Value(value) => (value.date, &[Field::Fee]),
            Event::Split(split) => (split.date, &[Field::Fee]),
        };
        let is_something = |field: &&Field| match self.number(entry, **field) {
            Ok(number) => number.is_some_and(|number| !number.is_zero()),
            Err(refusal) => refusal.cause != Cause::Invalid,
        };
        if let Some(unused) = unused.iter().find(is_something) {
            return Some(Refusal::of(Cause::Unused, *unused));
        }
        (date > self.last_day && !is_ours).then_some(Refusal::of(Cause::Future, Field::Date))
    }

    /// Whether the total of a trade in the same currency is not the one of its price, give or take
    /// what brokers count in it: the fee, the tax, and small ones they do not detail.
    fn differs_from_total(self, entry: &Entry, trade: &Transaction) -> bool {
        let is_other = |currency| currency != trade.price_currency;
        if entry.get(Field::Price).is_none() || beside(entry, Field::Amount).is_some_and(is_other) {
            return false;
        }
        let number = |field| self.number(entry, field).ok().flatten();
        let Some(total) = number(Field::Amount).filter(|total| !total.is_zero()) else {
            return false;
        };
        let priced = trade.quantity.get().checked_mul(trade.unit_price.get());
        let Some(priced) = priced.map(|priced| priced.round_dp(TOTAL_DIGITS)) else {
            return true;
        };
        let known = trade.fee.get() + number(Field::Tax).unwrap_or_default().abs();
        let allowed = known + priced * SMALL_COSTS + ROUNDING;
        (total.abs() - priced).abs() > allowed
    }

    fn trade(
        self,
        entry: &Entry,
        trade_kind: EventKind,
        (date, time): (Date, Option<Minute>),
        place: Place,
    ) -> Result<Event> {
        let kind = trade_kind.trade();
        let kind = kind.ok_or(Refusal::of(Cause::Invalid, Field::Kind))?;
        let quantity = self.required(entry, Field::Quantity)?;
        if kind == TransactionKind::Buy && quantity < Decimal::ZERO {
            return Err(Refusal::of(Cause::Sign, Field::Quantity));
        }
        let quantity = Quantity::new(quantity.abs())
            .map_err(|_| Refusal::of(Cause::Invalid, Field::Quantity))?;
        let price_currency = self.required_currency(entry, trade_kind)?;
        // Many brokers write a fee as money that leaves.
        let fee = self.number(entry, Field::Fee)?.unwrap_or_default().abs();
        let fee_currency = self.currency_of(entry, Field::FeeCurrency, &[Field::Fee])?;
        let fee_currency = fee_currency.unwrap_or(price_currency);
        let unit_price = match self.number(entry, Field::Price)? {
            Some(price) => not_negative(price, Field::Price)?,
            None => {
                let Some(total) = self.number(entry, Field::Amount)? else {
                    return Err(Refusal::of(Cause::Missing, Field::Price));
                };
                if self.total_with_fee && !fee.is_zero() && fee_currency != price_currency {
                    return Err(Refusal::of(Cause::Invalid, Field::FeeCurrency));
                }
                let counted = if self.total_with_fee {
                    fee
                } else {
                    Decimal::ZERO
                };
                let total = if kind.is_sale() {
                    total.abs() + counted
                } else {
                    total.abs() - counted
                };
                let price = unit_price(not_negative(total, Field::Amount)?.get(), quantity);
                price.ok_or(Refusal::new(Cause::TooLarge))?
            }
        };
        let total = quantity.get().checked_mul(unit_price.get());
        if total.is_none_or(|total| total > MAX_AMOUNT.into()) {
            return Err(Refusal::new(Cause::TooLarge));
        }
        Ok(Event::Trade(Transaction {
            id: id(entry).unwrap_or_else(TransactionId::random),
            account: found(place.account, Field::Account)?,
            asset: found(place.asset, Field::Asset)?,
            kind,
            date,
            time,
            quantity,
            unit_price,
            price_currency,
            fee: not_negative(fee, Field::Fee)?,
            fee_currency,
            note: note(entry),
        }))
    }

    fn income(self, entry: &Entry, of: EventKind, date: Date, place: Place) -> Result<Event> {
        let kind = IncomeKind::from_code(of.code(), place.asset);
        let kind = kind.ok_or(Refusal::of(Cause::Missing, Field::Asset))?;
        let gross = self.required(entry, Field::Amount)?;
        let (gross, tax) = if kind.is_cost() {
            // Written as money that leaves, or not. Nothing is withheld from it.
            (gross.abs(), Decimal::ZERO)
        } else {
            let tax = self.number(entry, Field::Tax)?.unwrap_or_default().abs();
            (gross, tax)
        };
        let gross = not_negative(gross, Field::Amount)?;
        let tax = not_negative(tax, Field::Tax)?;
        let payment = Payment::new(gross, tax).map_err(|error| match error {
            crate::Error::TaxAboveGross => Refusal::new(Cause::TaxAboveGross),
            _ => Refusal::of(Cause::Invalid, Field::Amount),
        })?;
        Ok(Event::Income(Income {
            id: id(entry).unwrap_or_else(IncomeId::random),
            account: found(place.account, Field::Account)?,
            kind,
            date,
            payment,
            currency: self.required_currency(entry, of)?,
            note: note(entry),
        }))
    }

    fn cash(self, entry: &Entry, kind: EventKind, date: Date, place: Place) -> Result<Event> {
        let amount = self.required(entry, Field::Amount)?;
        let sum = Sum::new(amount.abs());
        let sum = sum.map_err(|_| Refusal::of(Cause::Invalid, Field::Amount));
        let kind = match kind {
            EventKind::Balance => CashKind::Balance(amount),
            // Written as money that leaves, or not.
            EventKind::Withdrawal => CashKind::Withdrawal(sum?),
            _ if amount < Decimal::ZERO => {
                return Err(Refusal::of(Cause::Sign, Field::Amount));
            }
            _ => CashKind::Deposit(sum?),
        };
        Ok(Event::Cash(CashEntry {
            id: id(entry).unwrap_or_else(CashEntryId::random),
            account: found(place.account, Field::Account)?,
            kind,
            date,
            currency: self.required_currency(entry, EventKind::Balance)?,
            note: note(entry),
        }))
    }

    /// Why no choice of the user can give the row a date.
    pub(super) fn unusable_date(self, entry: &Entry) -> Option<Refusal> {
        let refusal = self.moment(entry).err()?;
        (refusal.cause != Cause::Ambiguous).then_some(refusal)
    }

    fn moment(self, entry: &Entry) -> Result<(Date, Option<Minute>)> {
        let refuse = |cause| Refusal::of(cause, Field::Date);
        let text = entry.get(Field::Date).ok_or(refuse(Cause::Missing))?;
        let (date, time) = read_date(text, self.dates).map_err(|error| match error {
            DateError::Ambiguous => refuse(Cause::Ambiguous),
            DateError::Invalid => refuse(Cause::Invalid),
        })?;
        let time = match entry.get(Field::Time) {
            Some(text) => Some(read_time(text).ok_or(Refusal::of(Cause::Invalid, Field::Time))?),
            None => time,
        };
        Ok((date, time))
    }

    fn is_negative(self, entry: &Entry, field: Field) -> Result<bool> {
        Ok(self.required(entry, field)? < Decimal::ZERO)
    }

    fn required(self, entry: &Entry, field: Field) -> Result<Decimal> {
        let number = self.number(entry, field)?;
        number.ok_or(Refusal::of(Cause::Missing, field))
    }

    fn number(self, entry: &Entry, field: Field) -> Result<Option<Decimal>> {
        let Some(text) = entry.get(field) else {
            return Ok(None);
        };
        let invalid = Refusal::of(Cause::Invalid, field);
        let written = WrittenNumber::new(text).ok_or(invalid)?;
        let value = match self.numbers {
            Some(sign) => written.read(sign),
            None => {
                let point = written.read(DecimalSign::Point);
                if point != written.read(DecimalSign::Comma) {
                    return Err(Refusal::of(Cause::Ambiguous, field));
                }
                point
            }
        };
        let value = value.ok_or(invalid)?;
        if value.abs() > MAX_AMOUNT.into() {
            return Err(Refusal::of(Cause::TooLarge, field));
        }
        Ok(Some(value))
    }

    fn required_currency(self, entry: &Entry, kind: EventKind) -> Result<Currency> {
        let currency = self.stated_currency(entry, kind)?.or(self.currency);
        currency.ok_or(Refusal::of(Cause::Missing, Field::Currency))
    }

    /// The currency the row gives for what this kind records. The total of a trade can be in the
    /// currency of the account, so it tells the one of the price only if nothing else does.
    pub(super) fn stated_currency(
        self,
        entry: &Entry,
        kind: EventKind,
    ) -> Result<Option<Currency>> {
        let of = |numbers| self.currency_of(entry, Field::Currency, numbers);
        match kind {
            _ if kind.trade().is_some() && entry.get(Field::Price).is_some() => {
                Ok(of(&[Field::Price])?.or(beside(entry, Field::Amount)))
            }
            EventKind::Dividend
            | EventKind::Interest
            | EventKind::BorrowFee
            | EventKind::OwedDividend => of(&[Field::Amount, Field::Tax]),
            _ => of(&[Field::Amount]),
        }
    }

    /// The currency in its own text, or next to one of the numbers. They must agree.
    fn currency_of(
        self,
        entry: &Entry,
        field: Field,
        numbers: &[Field],
    ) -> Result<Option<Currency>> {
        let mut currency = entry_currency(entry, field)?;
        for beside in numbers.iter().filter_map(|number| beside(entry, *number)) {
            if *currency.get_or_insert(beside) != beside {
                return Err(Refusal::of(Cause::Invalid, field));
            }
        }
        Ok(currency)
    }
}

/// The currency next to a number.
fn beside(entry: &Entry, number: Field) -> Option<Currency> {
    WrittenNumber::new(entry.get(number)?)?.currency
}

pub(super) fn entry_currency(entry: &Entry, field: Field) -> Result<Option<Currency>> {
    let Some(text) = entry.get(field) else {
        return Ok(None);
    };
    let currency = words::currency(text);
    currency.map(Some).ok_or(Refusal::of(Cause::Invalid, field))
}

/// The identifier of the row, if it comes from this application.
fn id<T: std::str::FromStr>(entry: &Entry) -> Option<T> {
    entry.get(Field::Id)?.parse().ok()
}

fn note(entry: &Entry) -> Option<String> {
    entry.get(Field::Note).map(str::to_owned)
}

fn found<T>(value: Option<T>, field: Field) -> Result<T> {
    value.ok_or(Refusal::of(Cause::Missing, field))
}

fn not_negative(value: Decimal, field: Field) -> Result<Amount> {
    Amount::new(value).map_err(|_| Refusal::of(Cause::Sign, field))
}

fn units(entry: &Entry, field: Field) -> Result<NonZeroU32> {
    let text = entry.get(field).ok_or(Refusal::of(Cause::Missing, field))?;
    let units = text.parse();
    units.map_err(|_| Refusal::of(Cause::Invalid, field))
}

/// Total / quantity: whole if it is exact, or rounded to 15 significant digits, which is far below
/// a cent for any total.
fn unit_price(total: Decimal, quantity: Quantity) -> Option<Amount> {
    let quantity = quantity.get();
    let price = total.checked_div(quantity)?.normalize();
    // A product with fewer decimals than its factors was rounded, perhaps to the total.
    let is_exact = price.checked_mul(quantity).is_some_and(|product| {
        product == total && product.scale() == price.scale() + quantity.scale()
    });
    let price = if is_exact {
        price
    } else {
        price.round_sf(PRICE_DIGITS)?
    };
    Amount::new(price).ok()
}
