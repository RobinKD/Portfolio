//! Performance against values computed by hand. "Capital" lists the capital of each day.

#[cfg(test)]
mod common;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Error, Missing, Performance, Period, Scope, Store,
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
    fn new(currency: Currency) -> Self {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (account, asset) = add_holding(&mut store, currency);
        Self {
            store,
            account,
            asset,
        }
    }

    fn buy(&mut self, day: &str, quantity: &str, price: &str, fee: &str) {
        self.add(buy(&self.account, &self.asset, day, quantity, price), fee);
    }

    fn sell(&mut self, day: &str, quantity: &str, price: &str, fee: &str) {
        self.add(sell(&self.account, &self.asset, day, quantity, price), fee);
    }

    fn add(&mut self, mut transaction: Transaction, fee: &str) {
        transaction.fee = Amount::new(dec(fee)).unwrap();
        self.store.add_transaction(&transaction).unwrap();
    }

    fn price(&mut self, day: &str, value: &str) {
        self.store
            .set_price(&price(&self.asset, day, value))
            .unwrap();
    }

    fn rate(&mut self, day: &str, value: &str) {
        self.store.set_exchange_rate(&rate(day, value)).unwrap();
    }

    fn try_run(&self, start: &str, end: &str, currency: Currency) -> Result<Performance, Error> {
        let scope = Scope::Holding(self.account.id, self.asset.id);
        self.store.performance(scope, period(start, end), currency)
    }

    fn run(&self, start: &str, end: &str, currency: Currency) -> Performance {
        let result = self.try_run(start, end, currency);
        let transactions = self.store.transactions(Scope::Portfolio).unwrap();
        if transactions.iter().any(|t| t.date < date(start)) {
            checked(result)
        } else {
            checked_from_the_first_purchase(result)
        }
    }
}

#[cfg(test)]
fn period(start: &str, end: &str) -> Period {
    Period::new(date(start), date(end)).unwrap()
}

/// Checks the identities that hold for every result.
#[cfg(test)]
fn checked(result: Result<Performance, Error>) -> Performance {
    let p = result.unwrap();
    assert_eq!(p.market_value - p.invested_capital, p.unrealised_gain);
    assert_eq!(
        p.net_gain,
        p.market_value - p.start_value - p.buys + p.sells - p.fees
    );
    p
}

/// Also checks the identity that needs a period starting without any position.
#[cfg(test)]
fn checked_from_the_first_purchase(result: Result<Performance, Error>) -> Performance {
    let p = checked(result);
    let gain = p.realised_gain + p.unrealised_gain - p.fees;
    assert_eq!((gain - p.net_gain).round_dp(20), dec("0"));
    p
}

/// Rounds to 4 decimals for comparison with a value computed by hand.
#[cfg(test)]
fn rounded(value: Option<Decimal>) -> Option<Decimal> {
    value.map(|value| value.round_dp(4))
}

#[test]
fn single_buy() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "100", "0");
    f.price("2024-01-09", "120");
    // Value 10 * 120 = 1200, gain 1200 - 1000 = 200, capital 1000 every day, return 200 / 1000.
    // Days before the purchase do not count, so an earlier start gives the same return.
    for start in ["2024-01-01", "2023-06-01"] {
        let p = f.run(start, "2024-01-10", EUR);
        assert_eq!(p.quantity, Some(dec("10")));
        assert_eq!(p.average_unit_cost, Some(dec("100")));
        assert_eq!((p.start_value, p.market_value), (dec("0"), dec("1200")));
        assert_eq!((p.buys, p.invested_capital), (dec("1000"), dec("1000")));
        assert_eq!((p.realised_gain, p.unrealised_gain), (dec("0"), dec("200")));
        assert_eq!(p.average_invested_capital, Some(dec("1000")));
        assert_eq!(p.return_percent, Some(dec("20")));
    }
}

#[test]
fn several_buys_then_partial_sale() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "100", "0");
    f.buy("2024-01-04", "10", "200", "0");
    f.sell("2024-01-07", "5", "180", "0");
    f.price("2024-01-10", "160");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    // Average cost (1000 + 2000) / 20 = 150; units sold cost 5 * 150 = 750.
    assert_eq!(p.average_unit_cost, Some(dec("150")));
    // Realised 5 * 180 - 750 = 150; unrealised 15 * 160 - 2250 = 150.
    assert_eq!(
        (p.realised_gain, p.unrealised_gain),
        (dec("150"), dec("150"))
    );
    assert_eq!((p.net_gain, p.invested_capital), (dec("300"), dec("2250")));
    // Capital: 3 days of 1000, 4 of 3000 (sale day included), 3 of 2250 = 21750; / 10 = 2175.
    assert_eq!(p.average_invested_capital, Some(dec("2175")));
    // 300 / 2175 = 13.7931 %.
    assert_eq!(rounded(p.return_percent), Some(dec("13.7931")));
}

#[test]
fn full_sale_then_rebuy() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "10", "0");
    f.sell("2024-01-02", "10", "12", "0");
    f.buy("2024-01-09", "5", "20", "0");
    f.price("2024-01-10", "22");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    // The new position starts from its own cost: 20, not an average with the first purchase.
    assert_eq!(p.average_unit_cost, Some(dec("20")));
    // Realised 120 - 100 = 20; unrealised 110 - 100 = 10.
    assert_eq!((p.realised_gain, p.unrealised_gain), (dec("20"), dec("10")));
    // Capital: 100 on January 1, 2, 9 and 10; the 6 days without position do not count.
    assert_eq!(p.average_invested_capital, Some(dec("100")));
    assert_eq!(p.return_percent, Some(dec("30")));
}

#[test]
fn purchase_and_sale_on_one_day_count_for_one_day() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-05", "10", "10", "0");
    f.sell("2024-01-05", "10", "11", "0");
    // Gain 110 - 100 = 10 on a capital of 100 for one day. No price is needed.
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    assert_eq!((p.net_gain, p.return_percent), (dec("10"), Some(dec("10"))));
    assert_eq!((p.quantity, p.average_unit_cost), (Some(dec("0")), None));
}

#[test]
fn period_starting_while_holding() {
    let mut f = Fixture::new(EUR);
    f.buy("2023-06-01", "10", "100", "7");
    f.price("2023-12-29", "150");
    f.sell("2024-01-05", "4", "170", "0");
    f.price("2024-01-10", "180");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    // Start value at the close of December 31: 10 * 150 = 1500 (latest price: December 29).
    assert_eq!((p.start_value, p.buys), (dec("1500"), dec("0")));
    // Bought at 100: realised 680 - 4 * 100 = 280; unrealised 6 * 180 - 6 * 100 = 480.
    assert_eq!(p.invested_capital, dec("600"));
    assert_eq!(
        (p.realised_gain, p.unrealised_gain),
        (dec("280"), dec("480"))
    );
    // Net 1080 - 1500 + 680 = 260. The fee was paid before the period.
    assert_eq!((p.fees, p.net_gain), (dec("0"), dec("260")));
    // The average cost is still the purchase price.
    assert_eq!(p.average_unit_cost, Some(dec("100")));
    // Capital: 5 days of 1500, 5 of 900 = 12000; / 10 = 1200. 260 / 1200 = 21.6667 %.
    assert_eq!(p.average_invested_capital, Some(dec("1200")));
    assert_eq!(rounded(p.return_percent), Some(dec("21.6667")));
}

/// A dollar share and a euro share held since 2023, for the period from 2024-01-01 to 2024-01-10.
#[cfg(test)]
fn old_holdings() -> Fixture {
    let mut f = Fixture::new(USD);
    f.rate("2023-12-31", "1.20");
    f.rate("2024-01-05", "1.05");
    f.rate("2024-01-10", "1.10");
    f.buy("2023-06-01", "10", "100", "3");
    f.store
        .set_split(&split(&f.asset, "2024-01-03", 2, 1))
        .unwrap();
    f.sell("2024-01-05", "5", "84", "2.10");
    f.price("2023-12-29", "75");
    f.price("2024-01-10", "88");

    let euros = asset("Euro share", EUR);
    f.store.add_asset(&euros).unwrap();
    f.add(buy(&f.account, &euros, "2023-06-01", "10", "30"), "1");
    for (day, value) in [("2023-12-29", "40"), ("2024-01-10", "50")] {
        f.store.set_price(&price(&euros, day, value)).unwrap();
    }
    f
}

#[test]
fn return_of_a_short_period_starts_from_the_start_value() {
    let mut f = old_holdings();
    f.rate("2023-06-01", "1.25");
    let january = period("2024-01-01", "2024-01-10");
    let run = |scope| f.store.performance(scope, january, EUR).unwrap();

    // Start 20 * 75 / 1.20 = 1250, sale 5 * 84 / 1.05 = 400, fee 2, end 15 * 88 / 1.10 = 1200.
    let p = run(Scope::Holding(f.account.id, f.asset.id));
    assert_eq!((p.start_value, p.net_gain), (dec("1250"), dec("348")));
    // Capital: 5 days of 1250, 5 of 1250 * 15 / 20 = 937.50; average 1093.75.
    assert_eq!(p.average_invested_capital, Some(dec("1093.75")));
    assert_eq!(rounded(p.return_percent), Some(dec("31.8171")));

    // The euro share adds a gain of 500 - 400 = 100 on a capital of 400.
    for scope in [Scope::Account(f.account.id), Scope::Portfolio] {
        let p = run(scope);
        assert_eq!((p.start_value, p.net_gain), (dec("1650"), dec("448")));
        assert_eq!(p.average_invested_capital, Some(dec("1493.75")));
        assert_eq!(rounded(p.return_percent), Some(dec("29.9916")));
    }
}

#[test]
fn gains_of_a_short_period_compare_with_the_purchase_prices() {
    let mut f = old_holdings();
    f.rate("2023-06-01", "1.25");
    // Bought for 1000 / 1.25 = 800, now 20 units: the 15 left cost 600 and the 5 sold 200.
    let holding = Scope::Holding(f.account.id, f.asset.id);
    // The euro share cost 300 and is worth 500.
    let groups = [Scope::Account(f.account.id), Scope::Portfolio];
    let expected = [
        (holding, "600", "600", "795.60"),
        (groups[0], "900", "800", "994.60"),
        (groups[1], "900", "800", "994.60"),
    ];
    for (scope, invested, unrealised, net) in expected {
        let january = period("2024-01-01", "2024-01-10");
        let short = checked(f.store.performance(scope, january, EUR));
        // Since the purchase, all fees count: 200 + 600 - 2 - 3 / 1.25 = 795.60, and for the euro
        // share 200 - 1 = 199.
        let all = period("2023-06-01", "2024-01-10");
        let all = checked_from_the_first_purchase(f.store.performance(scope, all, EUR));
        for p in [&short, &all] {
            assert_eq!(p.invested_capital, dec(invested));
            assert_eq!(
                (p.realised_gain, p.unrealised_gain),
                (dec("200"), dec(unrealised))
            );
        }
        assert_eq!(all.net_gain, dec(net));
    }
}

#[test]
fn missing_rate_of_an_old_purchase_is_listed() {
    let f = old_holdings();
    let january = period("2024-01-01", "2024-01-10");
    let purchase = Missing::ExchangeRate {
        date: date("2023-06-01"),
    };
    for scope in [
        Scope::Holding(f.account.id, f.asset.id),
        Scope::Asset(f.asset.id),
        Scope::Account(f.account.id),
        Scope::Portfolio,
    ] {
        let result = f.store.performance(scope, january, EUR);
        assert!(
            matches!(&result, Err(Error::MissingData(missing)) if *missing == [purchase]),
            "{result:?}"
        );
    }
}

#[test]
fn sale_of_the_period_needs_the_rate_of_its_purchase() {
    let mut f = Fixture::new(USD);
    f.buy("2023-01-02", "10", "10", "0");
    f.sell("2024-01-05", "10", "12", "0");
    f.price("2023-12-31", "11");
    f.rate("2023-12-31", "1.10");
    let missing = Missing::ExchangeRate {
        date: date("2023-01-02"),
    };
    let result = f.try_run("2024-01-01", "2024-01-10", EUR);
    assert!(matches!(result, Err(Error::MissingData(list)) if list == [missing]));
}

#[test]
fn fees_reduce_the_gain_but_not_the_cost() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "100", "5");
    f.sell("2024-01-05", "5", "110", "3");
    f.price("2024-01-05", "110");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    assert_eq!(p.average_unit_cost, Some(dec("100")));
    // Realised 550 - 500 = 50, unrealised 550 - 500 = 50, fees 5 + 3 = 8, net 100 - 8 = 92.
    assert_eq!((p.realised_gain, p.unrealised_gain), (dec("50"), dec("50")));
    assert_eq!((p.fees, p.net_gain), (dec("8"), dec("92")));
    // Capital: 5 days of 1000, 5 of 500 = 7500; / 10 = 750. 92 / 750 = 12.2667 %.
    assert_eq!(rounded(p.return_percent), Some(dec("12.2667")));
}

#[test]
fn dollar_asset_reported_in_euros() {
    let mut f = Fixture::new(USD);
    // January 1 has no rate of its own: December 31 applies.
    f.rate("2023-12-31", "1.10");
    f.rate("2024-01-03", "1.20");
    f.rate("2024-01-05", "1.25");
    f.rate("2024-01-06", "1.30");
    f.buy("2024-01-01", "10", "110", "1.10");
    f.buy("2024-01-03", "10", "120", "0");
    f.sell("2024-01-05", "5", "150", "0");
    f.price("2024-01-06", "130");
    let p = f.run("2024-01-01", "2024-01-06", EUR);
    // Purchases 1100 / 1.10 + 1200 / 1.20 = 2000 EUR for 20 units.
    assert_eq!(
        (p.buys, p.average_unit_cost),
        (dec("2000"), Some(dec("100")))
    );
    // Sale 750 / 1.25 = 600, cost 5 * 100 = 500. Value 15 * 130 / 1.30 = 1500, capital 1500.
    assert_eq!((p.realised_gain, p.unrealised_gain), (dec("100"), dec("0")));
    // Fee 1.10 / 1.10 = 1.
    assert_eq!((p.fees, p.net_gain), (dec("1"), dec("99")));
    // Capital: 2 days of 1000, 3 of 2000, 1 of 1500 = 9500; / 6 = 1583.33. 99 / 1583.33.
    assert_eq!(rounded(p.return_percent), Some(dec("6.2526")));

    // In dollars, no rate matters: 15 * 130 - 2300 + 750 - 1.10.
    assert_eq!(
        f.run("2024-01-01", "2024-01-06", USD).net_gain,
        dec("398.90")
    );
}

/// A dollar share bought in euros and dollars, with fees in both.
#[cfg(test)]
fn mixed_purchases() -> Fixture {
    let mut f = Fixture::new(USD);
    let mut first = buy(&f.account, &f.asset, "2024-01-01", "10", "100");
    first.price_currency = EUR;
    first.time = Some("23:59".parse().unwrap());
    f.add(first, "2.20");
    let mut second = buy(&f.account, &f.asset, "2024-01-03", "10", "120");
    second.fee_currency = EUR;
    f.add(second, "1");
    let mut sale = sell(&f.account, &f.asset, "2024-01-05", "5", "130");
    (sale.price_currency, sale.fee_currency) = (EUR, EUR);
    f.add(sale, "3");
    f.price("2024-01-06", "130");
    f
}

#[test]
fn purchases_in_both_currencies() {
    let mut f = mixed_purchases();
    f.rate("2024-01-01", "1.10");
    f.rate("2024-01-03", "1.20");
    f.rate("2024-01-05", "1.25");
    f.rate("2024-01-06", "1.30");
    let p = f.run("2024-01-01", "2024-01-06", EUR);
    // Purchases 1000 + 1200 / 1.20 = 2000 for 20 units; the 15 left cost 1500, worth 1500.
    assert_eq!((p.buys, p.invested_capital), (dec("2000"), dec("1500")));
    assert_eq!((p.sells, p.realised_gain), (dec("650"), dec("150")));
    // Fees 2.20 / 1.10 + 1 + 3 = 6.
    assert_eq!((p.fees, p.net_gain), (dec("6"), dec("144")));
    // Capital: 2 days of 1000, 3 of 2000, 1 of 1500; / 6 = 1583.33.
    assert_eq!(rounded(p.return_percent), Some(dec("9.0947")));

    let p = f.run("2024-01-01", "2024-01-06", USD);
    // Purchases 1000 * 1.10 + 1200 = 2300; the 15 left cost 1725, worth 1950.
    assert_eq!((p.buys, p.invested_capital), (dec("2300"), dec("1725")));
    // Sale 650 * 1.25 = 812.50, of units that cost 575.
    assert_eq!((p.sells, p.realised_gain), (dec("812.5"), dec("237.5")));
    // Fees 2.20 + 1 * 1.20 + 3 * 1.25 = 7.15. Gain 1950 + 812.50 - 2300 - 7.15.
    assert_eq!((p.fees, p.net_gain), (dec("7.15"), dec("455.35")));
}

#[test]
fn an_amount_in_the_reporting_currency_needs_no_rate() {
    let mut f = Fixture::new(USD);
    let mut purchase = buy(&f.account, &f.asset, "2024-01-01", "3", "33.33");
    (purchase.price_currency, purchase.fee_currency) = (EUR, EUR);
    f.add(purchase, "1");
    f.price("2024-01-10", "44");
    // Only the value needs one.
    f.rate("2024-01-10", "1.10");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    assert_eq!(
        (p.invested_capital, p.market_value),
        (dec("99.99"), dec("120"))
    );
    assert_eq!(p.average_unit_cost, Some(dec("33.33")));
    // Also for what was bought before the period.
    f.price("2023-12-31", "44");
    f.rate("2024-01-04", "1.10");
    let later = f.run("2024-01-05", "2024-01-10", EUR);
    assert_eq!(later.invested_capital, dec("99.99"));
    // In dollars, the purchase needs the rate of its day.
    let result = f.try_run("2024-01-01", "2024-01-10", USD);
    let missing = Missing::ExchangeRate {
        date: date("2024-01-01"),
    };
    assert!(matches!(result, Err(Error::MissingData(list)) if list == [missing]));
}

#[test]
fn a_euro_asset_bought_in_dollars_needs_a_rate() {
    let mut f = Fixture::new(EUR);
    let mut purchase = buy(&f.account, &f.asset, "2024-01-02", "10", "11");
    purchase.price_currency = USD;
    f.add(purchase, "0");
    f.price("2024-01-02", "10");
    let result = f.try_run("2024-01-01", "2024-01-10", EUR);
    let missing = Missing::ExchangeRate {
        date: date("2024-01-02"),
    };
    assert!(matches!(result, Err(Error::MissingData(list)) if list == [missing]));
    f.rate("2024-01-02", "1.10");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    assert_eq!((p.invested_capital, p.net_gain), (dec("100"), dec("0")));
}

/// It would be a new meaning for an amount the user entered.
#[test]
fn a_new_currency_of_the_asset_leaves_its_transactions_as_they_are() {
    let mut f = Fixture::new(USD);
    f.buy("2024-01-01", "10", "11", "1.10");
    f.rate("2024-01-01", "1.10");
    let before = f.store.transactions(Scope::Portfolio).unwrap();
    f.asset.currency = EUR;
    f.store.update_asset(&f.asset).unwrap();
    f.price("2024-01-01", "12");
    assert_eq!(f.store.transactions(Scope::Portfolio).unwrap(), before);
    let p = f.run("2024-01-01", "2024-01-01", EUR);
    assert_eq!((p.invested_capital, p.fees), (dec("100"), dec("1")));
    assert_eq!(p.market_value, dec("120"));
}

#[test]
fn split_between_purchase_and_sale() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "100", "0");
    f.store
        .set_split(&split(&f.asset, "2024-01-04", 2, 1))
        .unwrap();
    f.sell("2024-01-05", "5", "60", "0");
    // Prices are split-adjusted: 55 on January 3 means 110 for a unit of that day.
    f.price("2024-01-03", "55");
    f.price("2024-01-10", "70");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    // 20 units after the split, cost 1000 / 20 = 50, 15 left.
    assert_eq!(
        (p.quantity, p.average_unit_cost),
        (Some(dec("15")), Some(dec("50")))
    );
    // Realised 300 - 250 = 50; unrealised 15 * 70 - 750 = 300.
    assert_eq!(
        (p.realised_gain, p.unrealised_gain),
        (dec("50"), dec("300"))
    );

    // Ending before the split: 10 units of that day, worth 20 * 55 = 1100.
    let p = f.run("2024-01-01", "2024-01-03", EUR);
    assert_eq!(
        (p.quantity, p.average_unit_cost),
        (Some(dec("10")), Some(dec("100")))
    );
    assert_eq!((p.market_value, p.net_gain), (dec("1100"), dec("100")));

    // Starting on the split day: start value 1100, net 1050 - 1100 + 300 = 250.
    let p = f.run("2024-01-04", "2024-01-10", EUR);
    assert_eq!((p.start_value, p.net_gain), (dec("1100"), dec("250")));
    // The purchase cost is the same whenever the period starts.
    assert_eq!(p.invested_capital, dec("750"));
    assert_eq!(
        (p.realised_gain, p.unrealised_gain),
        (dec("50"), dec("300"))
    );
}

#[test]
fn aggregates_use_the_aggregated_capital() {
    let mut f = Fixture::new(EUR);
    let second = account("Second");
    f.store.add_account(&second).unwrap();
    let dollars = asset("Dollar share", USD);
    f.store.add_asset(&dollars).unwrap();
    f.rate("2024-01-01", "1.25");
    f.buy("2024-01-01", "10", "100", "0");
    f.add(buy(&second, &f.asset, "2024-01-06", "10", "200"), "0");
    f.add(buy(&f.account, &dollars, "2024-01-06", "10", "20"), "0");
    f.price("2024-01-10", "110");
    f.store
        .set_price(&price(&dollars, "2024-01-10", "25"))
        .unwrap();
    let january = period("2024-01-01", "2024-01-10");
    let run = |scope| checked_from_the_first_purchase(f.store.performance(scope, january, EUR));

    // First account: +10 %. Second: (1100 - 2000) / 2000 = -45 %.
    let p = run(Scope::Holding(f.account.id, f.asset.id));
    assert_eq!(p.return_percent, Some(dec("10")));
    let p = run(Scope::Holding(second.id, f.asset.id));
    assert_eq!(p.return_percent, Some(dec("-45")));
    // Asset: capital 5 days of 1000 and 5 of 3000 = 20000; / 10 = 2000. Gain 100 - 900 = -800.
    let p = run(Scope::Asset(f.asset.id));
    assert_eq!(
        (p.quantity, p.average_unit_cost),
        (Some(dec("20")), Some(dec("150")))
    );
    assert_eq!(
        (p.net_gain, p.return_percent),
        (dec("-800"), Some(dec("-40")))
    );
    // Dollar asset: bought for 200 / 1.25 = 160, worth 250 / 1.25 = 200, gain 40.
    // First account: capital (10 * 1000 + 5 * 160) / 10 = 1080, gain 140: 12.9630 %.
    let p = run(Scope::Account(f.account.id));
    assert_eq!((p.market_value, p.net_gain), (dec("1300"), dec("140")));
    assert_eq!(rounded(p.return_percent), Some(dec("12.9630")));
    // Portfolio: capital (20000 + 800) / 10 = 2080, gain -760: -36.5385 %.
    let p = run(Scope::Portfolio);
    assert_eq!((p.quantity, p.average_unit_cost), (None, None));
    assert_eq!(
        (p.net_gain, p.average_invested_capital),
        (dec("-760"), Some(dec("2080")))
    );
    // 1000 + 2000 + 160.
    assert_eq!(p.invested_capital, dec("3160"));
    assert_eq!(rounded(p.return_percent), Some(dec("-36.5385")));
}

#[test]
fn missing_prices_and_rates_are_listed() {
    let mut f = Fixture::new(USD);
    f.buy("2024-01-02", "10", "10", "0");
    // Data from after the day it is needed for does not help.
    f.price("2024-01-11", "12");
    f.rate("2024-01-11", "1.10");
    let missing = |result| match result {
        Err(Error::MissingData(missing)) => missing,
        other => panic!("unexpected {other:?}"),
    };
    let no_price = |day| Missing::Price {
        asset: f.asset.id,
        date: date(day),
    };
    let no_rate = |day| Missing::ExchangeRate { date: date(day) };
    assert_eq!(
        missing(f.try_run("2024-01-01", "2024-01-10", EUR)),
        [
            no_price("2024-01-10"),
            no_rate("2024-01-02"),
            no_rate("2024-01-10")
        ]
    );
    assert_eq!(
        missing(f.try_run("2024-01-05", "2024-01-12", USD)),
        [no_price("2024-01-04")]
    );
}

#[test]
fn data_of_a_closed_position_is_not_needed() {
    let mut f = Fixture::new(USD);
    f.buy("2023-01-02", "10", "10", "0");
    f.sell("2023-02-01", "10", "12", "0");
    f.rate("2024-01-01", "1.25");
    f.buy("2024-01-02", "10", "10", "0");
    f.price("2024-01-02", "10");
    // No rate exists for the purchase of 2023, which no longer affects the purchase cost, whether
    // the units held were bought during the period or before it.
    for start in ["2024-01-01", "2024-01-05"] {
        let p = f.run(start, "2024-01-10", EUR);
        assert_eq!(p.average_unit_cost, Some(dec("8")));
        let january = period(start, "2024-01-10");
        let p = checked(f.store.performance(Scope::Portfolio, january, EUR));
        assert_eq!(p.invested_capital, dec("80"));
    }
}

#[test]
fn period_without_position_has_no_return() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-05", "10", "10", "0");
    f.sell("2024-01-08", "10", "12", "0");
    // Before the purchase and after the sale; there are no prices, and none are needed.
    for (start, end) in [("2023-12-01", "2024-01-04"), ("2024-01-09", "2024-02-01")] {
        let p = f.run(start, end, EUR);
        assert_eq!((p.market_value, p.net_gain), (dec("0"), dec("0")));
        assert_eq!((p.average_invested_capital, p.return_percent), (None, None));
    }
}

#[test]
fn free_units_have_no_return() {
    let mut f = Fixture::new(EUR);
    f.buy("2024-01-01", "10", "0", "0");
    f.price("2024-01-01", "5");
    let p = f.run("2024-01-01", "2024-01-10", EUR);
    assert_eq!((p.net_gain, p.return_percent), (dec("50"), None));
}

#[test]
fn invalid_requests_and_overflow_are_errors() {
    let mut f = Fixture::new(EUR);
    let backwards = Period::new(date("2024-01-02"), date("2024-01-01"));
    assert!(matches!(backwards, Err(Error::InvalidPeriod)));
    let unknown = Scope::Asset(asset("Unknown", EUR).id);
    let result = f
        .store
        .performance(unknown, period("2024-01-01", "2024-01-02"), EUR);
    assert!(matches!(result, Err(Error::NotFound("asset"))));

    f.buy(
        "2024-01-01",
        "100000000000000000000",
        "100000000000000000000",
        "0",
    );
    f.price("2024-01-01", "1");
    assert!(matches!(
        f.try_run("2024-01-01", "2024-01-02", EUR),
        Err(Error::Overflow)
    ));
}

#[test]
fn held_quantity_is_the_one_of_the_day_and_needs_no_price() {
    let mut f = Fixture::new(USD);
    f.buy("2024-01-10", "10", "30", "0");
    f.store
        .set_split(&split(&f.asset, "2024-02-01", 1, 3))
        .unwrap();
    f.sell("2024-03-01", "1", "90", "0");
    let held = |day| {
        let held = f.store.held_quantity(f.account.id, f.asset.id, date(day));
        held.unwrap().round_dp(8)
    };
    assert_eq!(held("2024-01-09"), dec("0"));
    assert_eq!(held("2024-01-31"), dec("10"));
    assert_eq!(held("2024-02-01"), dec("3.33333333"));
    assert_eq!(held("2024-03-01"), dec("2.33333333"));
}
