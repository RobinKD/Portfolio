//! Fictitious portfolio in memory, to try the application.

use std::num::NonZeroU32;

use jiff::{Timestamp, ToSpan, civil::Date};
use portfolio_core::{
    Store,
    domain::{
        Account, AccountId, Amount, Asset, AssetId, AssetKind, Currency, ExchangeRate, Name,
        Origin, PricePoint, Quantity, Rate, Split, Transaction, TransactionId, TransactionKind,
    },
};
use rust_decimal::Decimal;

use crate::ApiError;

type Result<T> = std::result::Result<T, ApiError>;

/// Dates are counted in months before `today`, so that every period has something to show.
pub fn store(today: Date) -> Result<Store> {
    let mut demo = Demo {
        store: Store::open_in_memory(Box::new(Timestamp::now))?,
        today,
    };
    for (months, cents) in [
        (36, 108),
        (24, 110),
        (12, 107),
        (6, 112),
        (1, 115),
        (0, 116),
    ] {
        demo.store.set_exchange_rate(&ExchangeRate {
            date: demo.ago(months)?,
            usd_per_eur: Rate::new(Decimal::new(cents, 2))?,
            origin: Origin::Manual,
        })?;
    }
    let broker = demo.account("Demo Broker", Currency::Eur)?;
    let wallet = demo.account("Demo Wallet", Currency::Usd)?;

    // Prices are in cents, from the oldest.
    let fund = demo.asset("Fictional World Fund", "FWF", AssetKind::Etf, Currency::Eur)?;
    demo.prices(
        fund,
        &[
            (36, 8000),
            (24, 8850),
            (12, 9620),
            (6, 9410),
            (1, 10240),
            (0, 10480),
        ],
    )?;
    demo.trade(TransactionKind::Buy, broker, fund, 36, (40, 0), 8000)?;
    demo.trade(TransactionKind::Buy, broker, fund, 12, (155, 1), 9620)?;

    let share = demo.asset("Imaginary Motors", "IMGM", AssetKind::Stock, Currency::Usd)?;
    // Adjusted for the split, unlike the purchase before it.
    demo.prices(
        share,
        &[(24, 5000), (12, 6150), (6, 5480), (1, 4890), (0, 4720)],
    )?;
    demo.trade(TransactionKind::Buy, broker, share, 24, (10, 0), 20000)?;
    demo.store.set_split(&Split {
        asset: share,
        date: demo.ago(18)?,
        numerator: NonZeroU32::MIN.saturating_add(3),
        denominator: NonZeroU32::MIN,
    })?;
    demo.trade(TransactionKind::Sell, broker, share, 6, (15, 0), 5480)?;

    let coin = demo.asset("Pretend Coin", "PRTC", AssetKind::Crypto, Currency::Usd)?;
    demo.prices(
        coin,
        &[(12, 210_000), (6, 268_000), (1, 251_000), (0, 259_500)],
    )?;
    demo.trade(TransactionKind::Buy, wallet, coin, 12, (75, 2), 210_000)?;
    Ok(demo.store)
}

struct Demo {
    store: Store,
    today: Date,
}

impl Demo {
    fn ago(&self, months: i32) -> Result<Date> {
        let day = self.today.checked_sub(months.months());
        day.map_err(|_| ApiError::InvalidPeriod)
    }

    fn account(&mut self, name: &str, currency: Currency) -> Result<AccountId> {
        let id = AccountId::random();
        let name = Name::new(name)?;
        self.store.add_account(&Account { id, name, currency })?;
        Ok(id)
    }

    fn asset(
        &mut self,
        name: &str,
        symbol: &str,
        kind: AssetKind,
        currency: Currency,
    ) -> Result<AssetId> {
        let id = AssetId::random();
        self.store.add_asset(&Asset {
            id,
            name: Name::new(name)?,
            symbol: Some(Name::new(symbol)?),
            kind,
            currency,
        })?;
        Ok(id)
    }

    fn prices(&mut self, asset: AssetId, prices: &[(i32, i64)]) -> Result<()> {
        for &(months, cents) in prices {
            self.store.set_price(&PricePoint {
                asset,
                date: self.ago(months)?,
                price: cents_amount(cents)?,
                origin: Origin::Manual,
            })?;
        }
        Ok(())
    }

    /// The quantity is a number and how many of its digits are decimals.
    fn trade(
        &mut self,
        kind: TransactionKind,
        account: AccountId,
        asset: AssetId,
        months: i32,
        (digits, scale): (i64, u32),
        price_cents: i64,
    ) -> Result<()> {
        self.store.add_transaction(&Transaction {
            id: TransactionId::random(),
            account,
            asset,
            kind,
            date: self.ago(months)?,
            quantity: Quantity::new(Decimal::new(digits, scale))?,
            unit_price: cents_amount(price_cents)?,
            fee: cents_amount(250)?,
            note: None,
        })?;
        Ok(())
    }
}

fn cents_amount(cents: i64) -> Result<Amount> {
    Ok(Amount::new(Decimal::new(cents, 2))?)
}
