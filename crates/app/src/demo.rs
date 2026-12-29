//! Fictitious portfolio in memory, to try the application.

use std::num::NonZeroU32;

use jiff::{Timestamp, ToSpan, civil::Date};
use portfolio_core::{
    PriceHistory, Store,
    domain::{
        Account, AccountId, Alert, AlertId, AlertRule, Amount, Asset, AssetId, AssetKind,
        CashEntry, CashEntryId, CashKind, Currency, ExchangeRate, Income, IncomeId, IncomeKind,
        ItemKind, Listing, ManualItem, ManualItemId, ManualValue, Name, Origin, Payment, Percent,
        PricePoint, PriceThreshold, Quantity, Rate, Side, Source, Split, Sum, Transaction,
        TransactionId, TransactionKind,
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
    let rates = [
        (36, 10800),
        (24, 11000),
        (12, 10700),
        (6, 11200),
        (1, 11500),
        (0, 11600),
    ];
    for (date, digits) in demo.history(&rates, 1)? {
        demo.store.set_exchange_rate(&ExchangeRate {
            date,
            usd_per_eur: Rate::new(Decimal::new(digits, 4))?,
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
        &[],
    )?;
    demo.store.set_price(&PricePoint {
        asset: fund,
        date: demo.ago(2)?,
        price: cents_amount(9150)?,
        origin: Origin::Manual,
    })?;
    demo.trade(TransactionKind::Buy, broker, fund, 36, (40, 0), 8000)?;
    demo.trade(TransactionKind::Buy, broker, fund, 12, (155, 1), 9620)?;
    // Bought month after month, with a pause, for the investment streaks.
    for (months, cents) in [
        (10, 9550),
        (9, 9515),
        (8, 9480),
        (7, 9445),
        (3, 9910),
        (2, 9150),
        (1, 10240),
    ] {
        demo.trade(TransactionKind::Buy, wallet, fund, months, (2, 0), cents)?;
    }

    let share = demo.asset("Imaginary Motors", "IMGM", AssetKind::Stock, Currency::Usd)?;
    // Adjusted for the split, unlike the purchase before it.
    demo.prices(
        share,
        &[(24, 5000), (12, 6150), (6, 5480), (1, 4890), (0, 4720)],
        &[(1, 34)],
    )?;
    // 200 dollars, which the broker charged in euros.
    let mut purchase = demo.transaction(TransactionKind::Buy, broker, share, 24, (10, 0), 18182)?;
    purchase.time = Some("15:42".parse()?);
    (purchase.price_currency, purchase.fee_currency) = (Currency::Eur, Currency::Eur);
    demo.store.add_transaction(&purchase)?;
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
        &[],
    )?;
    demo.trade(TransactionKind::Buy, wallet, coin, 12, (75, 2), 210_000)?;

    // 40 and 25 shares at 30 and 32 cents, then 55.5 units of the fund at 1.10 euros.
    let dividend = IncomeKind::Dividend;
    demo.receive(broker, dividend(share), 12, (1200, 180), Currency::Usd)?;
    demo.receive(broker, dividend(share), 4, (800, 120), Currency::Usd)?;
    demo.receive(broker, dividend(fund), 5, (6105, 0), Currency::Eur)?;
    let interest = IncomeKind::Interest(None);
    demo.receive(broker, interest, 3, (420, 126), Currency::Eur)?;

    // Sold short at 45 euros and partly bought back at 41, with a fee and a dividend to pay.
    let borrowed = demo.asset("Made-Up Airlines", "MUPA", AssetKind::Stock, Currency::Eur)?;
    demo.prices(
        borrowed,
        &[(12, 4700), (5, 4500), (2, 4100), (0, 3860)],
        &[],
    )?;
    demo.trade(
        TransactionKind::ShortSell,
        broker,
        borrowed,
        5,
        (20, 0),
        4500,
    )?;
    demo.trade(TransactionKind::BuyBack, broker, borrowed, 2, (5, 0), 4100)?;
    let owed = IncomeKind::OwedDividend(borrowed);
    demo.receive(broker, owed, 3, (800, 0), Currency::Eur)?;
    let fee = IncomeKind::BorrowFee(borrowed);
    demo.receive(broker, fee, 1, (365, 0), Currency::Eur)?;

    // The broker keeps euros only: the sale and the dividends in dollars are converted, which the
    // second balance corrects by about two euros.
    for (kind, months, cents) in [
        ("balance", 11, 150_000),
        ("deposit", 8, 30_000),
        ("withdrawal", 4, 50_000),
        ("balance", 2, 210_000),
        ("deposit", 1, 20_000),
    ] {
        demo.cash(broker, kind, months, cents)?;
    }

    // Followed, but not held.
    let watched = [
        (
            "Supposed Semiconductors",
            "SPSC",
            AssetKind::Stock,
            Currency::Usd,
        ),
        (
            "Theoretical Green Fund",
            "TGF",
            AssetKind::Etf,
            Currency::Eur,
        ),
    ];
    let prices = [
        [(12, 7300), (6, 9150), (1, 8820), (0, 9040)],
        [(12, 5210), (6, 5080), (1, 5460), (0, 5415)],
    ];
    for ((name, symbol, kind, currency), prices) in watched.into_iter().zip(prices) {
        let asset = demo.asset(name, symbol, kind, currency)?;
        demo.prices(asset, &prices, &[])?;
        demo.store.watch_asset(asset, true)?;
    }

    // The index of the comparison: it was already known at the first purchase.
    let world = demo.asset(
        "Imaginary World Index",
        "IWI",
        AssetKind::Etf,
        Currency::Eur,
    )?;
    let prices = [
        (37, 6000),
        (30, 6420),
        (24, 6150),
        (18, 6890),
        (12, 7480),
        (6, 7310),
        (1, 8120),
        (0, 8240),
    ];
    demo.prices(world, &prices, &[])?;
    demo.store.watch_asset(world, true)?;

    // In whole euros.
    let home = [(36, 210_000), (20, 218_000), (7, 224_000)];
    demo.item("Imaginary House", ItemKind::RealEstate, &home)?;
    let owed = [
        (36, 163_000),
        (24, 157_200),
        (12, 151_300),
        (6, 148_300),
        (1, 145_700),
    ];
    demo.item("Imaginary Mortgage", ItemKind::Mortgage, &owed)?;

    // The price is at 104.80 euros.
    let rules = [
        AlertRule::Price {
            asset: fund,
            side: Side::Above,
            threshold: PriceThreshold {
                price: Sum::new(Decimal::new(11_000, 2))?,
                currency: Currency::Eur,
                entered_on: today,
            },
        },
        AlertRule::Gain {
            asset: coin,
            side: Side::Above,
            percent: Percent::new(Decimal::new(2000, 2))?,
        },
        AlertRule::DayChange {
            asset: share,
            side: Side::Below,
            percent: Percent::new(Decimal::new(500, 2))?,
        },
        AlertRule::Value {
            side: Side::Above,
            amount: Sum::new(Decimal::new(2_500_000, 2))?,
            currency: Currency::Eur,
        },
    ];
    for rule in rules {
        demo.store.add_alert(&Alert {
            id: AlertId::random(),
            rule,
            paused: false,
            note: None,
        })?;
    }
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

    /// Records prices and dividends of one unit as if a source had given them. The demo then has
    /// none, so it asks for nothing.
    fn prices(
        &mut self,
        asset: AssetId,
        prices: &[(i32, i64)],
        dividends: &[(i32, i64)],
    ) -> Result<()> {
        let mut history = PriceHistory::default();
        for (date, cents) in self.history(prices, 4)? {
            history.closes.insert(date, cents_amount(cents)?);
        }
        for &(months, cents) in dividends {
            let amount = cents_amount(cents)?;
            history.dividends.insert(self.ago(months)?, amount);
        }
        let listing = Listing {
            source: Source::Yahoo,
            symbol: Name::new("DEMO")?,
        };
        self.store.link_asset(asset, &listing)?;
        if let Some(request) = self.store.price_request(asset, self.today)? {
            let _ = self.store.record_prices(&request, &history)?;
        }
        Ok(self.store.unlink_asset(asset)?)
    }

    /// A value every few days between those known some months ago, moving up and down by at most
    /// about `swing` percent.
    fn history(&self, known: &[(i32, i64)], swing: i64) -> Result<Vec<(Date, i64)>> {
        const STEP: i32 = 3;
        let mut history = Vec::new();
        for pair in known.windows(2) {
            let &[(months, from), (next_months, to)] = pair else {
                continue;
            };
            let (start, end) = (self.ago(months)?, self.ago(next_months)?);
            let length = start.duration_until(end).as_hours() / 24;
            let days = start.series(STEP.days()).take_while(|day| *day < end);
            for (date, day) in days.zip((0..).step_by(3)) {
                let value = from + (to - from) * day / length;
                let waves = 2 * wave(day + from, 47) + wave(day + from, 17);
                // Nothing is added on the known days, so that both parts meet.
                let near_known = day.min(length - day).min(10);
                history.push((date, value + value * swing * waves * near_known / 3_000_000));
            }
        }
        if let Some(&(months, value)) = known.last() {
            history.push((self.ago(months)?, value));
        }
        Ok(history)
    }

    /// Gross amount and tax in cents.
    fn receive(
        &mut self,
        account: AccountId,
        kind: IncomeKind,
        months: i32,
        (gross, tax): (i64, i64),
        currency: Currency,
    ) -> Result<()> {
        Ok(self.store.add_income(&Income {
            id: IncomeId::random(),
            account,
            kind,
            date: self.ago(months)?,
            payment: Payment::new(cents_amount(gross)?, cents_amount(tax)?)?,
            currency,
            note: None,
        })?)
    }

    /// In euros.
    fn cash(&mut self, account: AccountId, kind: &str, months: i32, cents: i64) -> Result<()> {
        let kind = CashKind::from_code(kind, Decimal::new(cents, 2))?;
        Ok(self.store.add_cash(&[CashEntry {
            id: CashEntryId::random(),
            account,
            kind: kind.ok_or(ApiError::Invalid { field: "kind" })?,
            date: self.ago(months)?,
            currency: Currency::Eur,
            note: None,
        }])?)
    }

    /// In euros, with the oldest value first.
    fn item(&mut self, name: &str, kind: ItemKind, values: &[(i32, i64)]) -> Result<()> {
        let id = ManualItemId::random();
        let [first, others @ ..] = values else {
            return Ok(());
        };
        let value = |demo: &Self, &(months, euros): &(i32, i64)| {
            let amount = Amount::new(Decimal::from(euros))?;
            Ok::<_, ApiError>((demo.ago(months)?, amount))
        };
        let first = value(self, first)?;
        let item = ManualItem {
            id,
            name: Name::new(name)?,
            kind,
            currency: Currency::Eur,
            note: None,
        };
        self.store.add_manual_item(&item, first)?;
        for other in others {
            let (date, amount) = value(self, other)?;
            let value = ManualValue {
                item: id,
                date,
                amount,
            };
            self.store.set_manual_value(&value)?;
        }
        Ok(())
    }

    fn trade(
        &mut self,
        kind: TransactionKind,
        account: AccountId,
        asset: AssetId,
        months: i32,
        quantity: (i64, u32),
        price_cents: i64,
    ) -> Result<()> {
        let trade = self.transaction(kind, account, asset, months, quantity, price_cents)?;
        Ok(self.store.add_transaction(&trade)?)
    }

    /// The quantity is a number and how many of its digits are decimals.
    fn transaction(
        &self,
        kind: TransactionKind,
        account: AccountId,
        asset: AssetId,
        months: i32,
        (digits, scale): (i64, u32),
        price_cents: i64,
    ) -> Result<Transaction> {
        let currency = self.store.asset(asset)?.currency;
        Ok(Transaction {
            id: TransactionId::random(),
            account,
            asset,
            kind,
            date: self.ago(months)?,
            time: None,
            quantity: Quantity::new(Decimal::new(digits, scale))?,
            unit_price: cents_amount(price_cents)?,
            price_currency: currency,
            fee: cents_amount(250)?,
            fee_currency: currency,
            note: None,
        })
    }
}

/// Goes from -1000 to 1000 and back in `length` days.
fn wave(day: i64, length: i64) -> i64 {
    let position = day.rem_euclid(length) * 4000 / length;
    (position - 2000).abs() - 1000
}

fn cents_amount(cents: i64) -> Result<Amount> {
    Ok(Amount::new(Decimal::new(cents, 2))?)
}
