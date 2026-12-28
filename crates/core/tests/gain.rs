//! The return since the purchase, the part of the exchange rate in it, and old exchange rates,
//! against values computed by hand.

#[cfg(test)]
mod common;

use common::{add_holding, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Error, GainParts, Missing, OldRates, Performance, Period, Scope, Store,
    domain::{Account, Amount, Asset, Currency, Transaction},
};
use rust_decimal::Decimal;

const EUR: Currency = Currency::Eur;
const USD: Currency = Currency::Usd;

struct Fixture {
    store: Store,
    account: Account,
    asset: Asset,
}

#[cfg(test)]
impl Fixture {
    /// With these rates and prices.
    fn new(currency: Currency, rates: &[(&str, &str)], prices: &[(&str, &str)]) -> Self {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (account, asset) = add_holding(&mut store, currency);
        for (day, value) in rates {
            store.set_exchange_rate(&rate(day, value)).unwrap();
        }
        for (day, value) in prices {
            store.set_price(&price(&asset, day, value)).unwrap();
        }
        Self {
            store,
            account,
            asset,
        }
    }

    fn buy(&mut self, day: &str, quantity: &str, price: &str, currency: Currency) {
        let purchase = Transaction {
            price_currency: currency,
            fee_currency: currency,
            // Fees change none of these figures.
            fee: Amount::new(dec("7")).unwrap(),
            ..buy(&self.account, &self.asset, day, quantity, price)
        };
        self.store.add_transaction(&purchase).unwrap();
    }

    fn sell(&mut self, day: &str, quantity: &str, price: &str) {
        let sale = sell(&self.account, &self.asset, day, quantity, price);
        self.store.add_transaction(&sale).unwrap();
    }

    fn run(&self, start: &str, end: &str, currency: Currency) -> Outcome {
        let period = Period::new(date(start), date(end)).unwrap();
        let report = self.store.report(period, currency).unwrap();
        let scope = Scope::Holding(self.account.id, self.asset.id);
        let (performance, old_rates) = report.performance_with_old(scope).unwrap();
        Outcome {
            parts: report.gain_parts(scope, &performance),
            performance,
            old_rates,
        }
    }
}

struct Outcome {
    performance: Performance,
    old_rates: OldRates,
    parts: Result<Option<GainParts>, Error>,
}

#[cfg(test)]
impl Outcome {
    /// Unrealised gain, in percent rounded to 4 decimals, part of the asset and part of the rate.
    fn figures(&self) -> [Decimal; 4] {
        let parts = self.parts.as_ref().unwrap().as_ref().unwrap();
        [
            self.performance.unrealised_gain,
            self.percent().unwrap(),
            parts.asset,
            parts.exchange_rate,
        ]
    }

    fn percent(&self) -> Option<Decimal> {
        let percent = self.performance.unrealised_percent();
        percent.map(|percent| percent.round_dp(4))
    }
}

#[cfg(test)]
fn decs(texts: [&str; 4]) -> [Decimal; 4] {
    texts.map(dec)
}

#[test]
fn a_coin_bought_in_euros_has_another_return_in_dollars() {
    let rates = [("2025-10-15", "1.17"), ("2026-12-28", "1.0677")];
    let prices = [("2025-12-28", "74000"), ("2026-12-28", "45268.68")];
    let mut f = Fixture::new(EUR, &rates, &prices);
    f.buy("2025-10-15", "1", "90341", EUR);
    for start in ["2025-10-15", "2025-12-29", "2026-12-28"] {
        // 45268.68 - 90341 = -45072.32, divided by 90341. The period does not matter.
        let euros = f.run(start, "2026-12-28", EUR);
        assert_eq!(euros.performance.unrealised_gain, dec("-45072.32"));
        assert_eq!(euros.percent(), Some(dec("-49.8913")));
        assert_eq!(euros.parts.unwrap(), None);

        // Worth 45268.68 x 1.0677 = 48333.369636, bought for 90341 x 1.17 = 105698.97.
        // The coin: -45072.32 x 1.0677 = -48123.716064. The rate: 90341 x (1.0677 - 1.17).
        let dollars = f.run(start, "2026-12-28", USD);
        let expected = ["-57365.600364", "-54.2726", "-48123.72", "-9241.88"];
        assert_eq!(dollars.figures(), decs(expected));
    }
    // The return of the year is another figure: 45268.68 / 74000 - 1, less no fee.
    let year = f.run("2025-12-29", "2026-12-28", EUR).performance;
    let year = year.return_percent.unwrap().round_dp(4);
    assert_eq!(year, dec("-38.8261"));
}

/// Purchases in both currencies, a split, and a partial sale.
#[test]
fn a_mixed_holding_is_split_with_the_rate_of_each_purchase() {
    let rates = [
        ("2026-01-05", "1.25"),
        ("2026-02-02", "1.20"),
        ("2026-04-01", "1.00"),
    ];
    let mut f = Fixture::new(USD, &rates, &[("2026-04-01", "66")]);
    f.buy("2026-01-05", "10", "100", USD);
    // 1200 euros are 1440 dollars.
    f.buy("2026-02-02", "10", "120", EUR);
    let two_for_one = split(&f.asset, "2026-03-02", 2, 1);
    f.store.set_split(&two_for_one).unwrap();
    f.sell("2026-04-01", "10", "66");
    // 30 of 40 units are left. In dollars they cost (1000 + 1440) x 3 / 4 = 1830 and are worth
    // 30 x 66 = 1980. In euros they cost (800 + 1200) x 3 / 4 = 1500 and are worth 1980.
    // The share: (1980 - 1830) / 1.00 = 150. The rate: 480 - 150 = 330.
    let euros = f.run("2026-01-05", "2026-04-01", EUR);
    assert_eq!(euros.figures(), decs(["480", "32", "150", "330"]));
    let dollars = f.run("2026-01-05", "2026-04-01", USD);
    assert_eq!(dollars.performance.unrealised_gain, dec("150"));
    assert_eq!(dollars.parts.unwrap(), None);
    // Nothing is held before, so there is nothing to split.
    let before = f.run("2026-01-01", "2026-01-04", EUR);
    assert_eq!((before.percent(), before.parts.unwrap()), (None, None));
}

#[test]
fn a_missing_rate_leaves_the_gain_whole() {
    let rates = [("2026-02-02", "1.20")];
    let mut f = Fixture::new(EUR, &rates, &[("2026-02-03", "50")]);
    // Bought in dollars before the first rate: the gain in dollars does not need it.
    f.buy("2026-01-05", "1", "40", USD);
    let result = f.run("2026-01-05", "2026-02-03", USD);
    assert_eq!(result.performance.unrealised_gain, dec("20"));
    let Err(Error::MissingData(missing)) = result.parts else {
        panic!("{:?}", result.parts);
    };
    let date = date("2026-01-05");
    assert_eq!(missing, [Missing::ExchangeRate { date }]);
}

#[test]
fn a_rate_of_more_than_a_week_before_is_told() {
    // Bought at 100 dollars with a rate of 1.1: 90.91 euros. Sold nothing, worth 98.1666 dollars.
    let prices = [("2026-12-28", "98.1666")];
    let mut f = Fixture::new(USD, &[("2026-10-01", "1.1")], &prices);
    f.buy("2026-10-01", "1", "100", USD);
    let result = f.run("2026-10-01", "2026-12-28", EUR);
    assert_eq!(result.percent(), Some(dec("-1.8334")));
    let old = OldRates::from([(date("2026-12-28"), date("2026-10-01"))]);
    assert_eq!(result.old_rates, old);
    // With the rate of the day, 98.1666 / 1.1436 = 85.84 euros: 107.98326 / 114.36 - 1.
    f.store
        .set_exchange_rate(&rate("2026-12-28", "1.1436"))
        .unwrap();
    let result = f.run("2026-10-01", "2026-12-28", EUR);
    assert_eq!(result.percent(), Some(dec("-5.5760")));
    assert_eq!(result.old_rates, OldRates::new());
}

#[test]
fn an_old_rate_of_a_purchase_is_told_but_not_a_holiday() {
    let rates = [
        ("2026-04-02", "1.10"),
        ("2026-04-20", "1.12"),
        ("2026-12-27", "1.15"),
    ];
    let mut f = Fixture::new(USD, &rates, &[("2026-12-27", "10")]);
    // Easter Monday comes 4 days after the last rate, and a week is not too much.
    f.buy("2026-04-06", "1", "10", USD);
    f.buy("2026-04-09", "1", "10", USD);
    assert_eq!(
        f.run("2026-01-01", "2026-12-28", EUR).old_rates,
        OldRates::new()
    );
    f.buy("2026-04-10", "1", "10", USD);
    let old = OldRates::from([(date("2026-04-10"), date("2026-04-02"))]);
    for start in ["2026-01-01", "2026-12-28"] {
        assert_eq!(f.run(start, "2026-12-28", EUR).old_rates, old);
    }
    // The chart tells the same for its last day.
    let period = Period::new(date("2026-04-01"), date("2026-12-28")).unwrap();
    let series = f.store.series_input(Scope::Portfolio, period, period, EUR);
    assert_eq!(series.unwrap().compute().unwrap().old_rates, old);
    // In dollars nothing is converted.
    assert_eq!(
        f.run("2026-01-01", "2026-12-28", USD).old_rates,
        OldRates::new()
    );
}

#[test]
fn free_units_have_no_return_since_the_purchase() {
    let mut f = Fixture::new(EUR, &[], &[("2026-01-05", "10")]);
    f.buy("2026-01-05", "1", "0", EUR);
    let result = f.run("2026-01-05", "2026-01-05", EUR);
    assert_eq!(result.performance.unrealised_gain, dec("10"));
    assert_eq!(result.percent(), None);
}
