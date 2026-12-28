//! Comparison with an index: cases computed by hand, and an index compared with itself. Random
//! histories against a model are in `short_model.rs`.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/costs.rs"]
mod costs;
#[cfg(test)]
#[path = "common/short.rs"]
mod short;

use common::{add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use costs::paid;
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Compared, Comparison, Error, LeftOut, Missing, Period, Result, Scope, Store,
    domain::{Account, Asset, Currency, IncomeKind, Transaction, TransactionKind},
};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

const EUR: Currency = Currency::Eur;

#[cfg(test)]
fn compare(
    store: &Store,
    scope: Scope,
    index: &Asset,
    (start, end): (Date, Date),
    currency: Currency,
) -> Result<Comparison> {
    let period = Period::new(start, end)?;
    let input = store.comparison_input(scope, index.id, period, period, currency)?;
    input.compute()
}

#[cfg(test)]
fn whole(store: &Store, index: &Asset, start: &str, end: &str) -> Comparison {
    let days = (date(start), date(end));
    compare(store, Scope::Portfolio, index, days, EUR).unwrap()
}

/// On the last day.
#[cfg(test)]
fn total(comparison: &Comparison) -> &Compared {
    let (_, last) = comparison.series.points.last().unwrap();
    last.as_ref().unwrap()
}

/// Value, net gain and return of the twin, in cents.
#[cfg(test)]
fn twin(comparison: &Comparison) -> [String; 3] {
    let twin = &total(comparison).twin;
    let percent = twin.return_percent.unwrap_or_default();
    [twin.market_value, twin.net_gain, percent].map(|figure| format!("{figure:.2}"))
}

/// Two assets and an index, all in euros, with these prices of the index.
#[cfg(test)]
fn store(prices: &[(&str, &str)]) -> (Store, Account, [Asset; 2], Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (broker, first) = add_holding(&mut store, EUR);
    let [second, index] = ["Second", "Index"].map(|name| asset(name, EUR));
    for asset in [&second, &index] {
        store.add_asset(asset).unwrap();
    }
    for (day, value) in prices {
        store.set_price(&price(&index, day, value)).unwrap();
    }
    for asset in [&first, &second] {
        store.set_price(&price(asset, "2024-01-01", "50")).unwrap();
    }
    (store, broker, [first, second], index)
}

const PRICES: [(&str, &str); 3] = [
    ("2024-01-01", "100"),
    ("2024-01-02", "125"),
    ("2024-01-03", "125"),
];

#[test]
fn a_sale_takes_the_same_part_of_the_twin_of_its_asset() {
    for (of_two, value) in [(false, "875.00"), (true, "1125.00")] {
        let (mut store, broker, [first, second], index) = store(&PRICES);
        let other = if of_two { &second } else { &first };
        let mut trades = vec![
            buy(&broker, &first, "2024-01-01", "20", "50"),
            buy(&broker, other, "2024-01-02", "10", "50"),
        ];
        store.add_transaction(&trades[0]).unwrap();
        store.add_transaction(&trades[1]).unwrap();
        // 10 units, then 4 more.
        let before = whole(&store, &index, "2024-01-01", "2024-01-02");
        assert_eq!(twin(&before)[..2], ["1750.00", "250.00"]);
        let units = if of_two { "10" } else { "15" };
        trades.push(sell(&broker, &first, "2024-01-03", units, "50"));
        store.add_transaction(&trades[2]).unwrap();
        // 7 units if both are of one asset, or 5 and 4.
        let after = whole(&store, &index, "2024-01-01", "2024-01-03");
        assert_eq!(twin(&after)[..2], [value, "250.00"]);
        let total = total(&after);
        assert_eq!(total.portfolio.net_gain, Decimal::ZERO);
        let more = total.difference().unwrap();
        assert_eq!(more.net_gain, dec("-250"));
        assert_eq!(more.return_percent, Some(dec("-18.75")));
    }
}

/// What is held when the period starts enters for its value: 20 units at 50 euros are 8 of the index.
#[test]
fn a_period_starts_from_the_value_of_what_is_held() {
    let (mut store, broker, [first, _], index) = store(&PRICES);
    store
        .add_transaction(&buy(&broker, &first, "2024-01-01", "20", "10"))
        .unwrap();
    store
        .set_price(&price(&index, "2024-01-04", "150"))
        .unwrap();
    let compared = whole(&store, &index, "2024-01-03", "2024-01-04");
    assert_eq!(twin(&compared), ["1200.00", "200.00", "20.00"]);
}

#[test]
fn a_purchase_when_the_index_does_not_trade_uses_its_last_close() {
    let (mut store, broker, [first, _], index) = store(&PRICES[..2]);
    let trades = [
        buy(&broker, &first, "2024-01-07", "10", "50"),
        sell(&broker, &first, "2024-01-20", "10", "50"),
        buy(&broker, &first, "2024-01-21", "20", "50"),
    ];
    for trade in &trades {
        store.add_transaction(trade).unwrap();
    }
    store
        .set_price(&price(&index, "2024-01-20", "150"))
        .unwrap();
    let compared = whole(&store, &index, "2024-01-01", "2024-01-31");
    // 4 units at 125 euros, sold at 150, then 1000 euros at 150.
    assert_eq!(twin(&compared)[..2], ["1000.00", "100.00"]);
    assert!(compared.old_trades.is_empty());

    // A price from more than a week before is told.
    let late = buy(&broker, &first, "2024-01-18", "1", "50");
    store.add_transaction(&late).unwrap();
    let compared = whole(&store, &index, "2024-01-01", "2024-01-31");
    let old: Vec<_> = compared.old_trades.into_iter().collect();
    assert_eq!(old, [(date("2024-01-18"), date("2024-01-02"))]);
}

#[test]
fn an_index_younger_than_the_portfolio_is_compared_from_its_first_price() {
    let (mut store, broker, [first, _], index) = store(&[]);
    store
        .add_transaction(&buy(&broker, &first, "2024-01-01", "20", "40"))
        .unwrap();
    let days = (date("2024-01-01"), date("2024-01-31"));
    let compared = |store: &Store| compare(store, Scope::Portfolio, &index, days, EUR);
    let missing = |day: &str| {
        let (asset, date) = (index.id, date(day));
        Error::MissingData(vec![Missing::Price { asset, date }]).to_string()
    };
    assert_eq!(
        compared(&store).unwrap_err().to_string(),
        missing("2024-01-30")
    );
    store.set_price(&price(&index, "2024-01-31", "9")).unwrap();
    assert_eq!(
        compared(&store).unwrap_err().to_string(),
        missing("2024-01-30")
    );

    store.set_price(&price(&index, "2024-01-10", "8")).unwrap();
    let late = compared(&store).unwrap();
    assert_eq!(late.late, Some(date("2024-01-10")));
    assert_eq!(late.series.points[0].0, date("2024-01-11"));
    // 1000 euros on 10 January, and not the 800 of the purchase.
    assert_eq!(twin(&late), ["1125.00", "125.00", "12.50"]);

    // The first price is in time for a purchase of its day.
    store.set_price(&price(&index, "2024-01-01", "8")).unwrap();
    assert_eq!(compared(&store).unwrap().late, None);
}

#[test]
fn what_neither_side_counts_is_told() {
    let (mut store, broker, [first, second], index) = store(&PRICES);
    store
        .add_transaction(&buy(&broker, &first, "2024-01-01", "20", "50"))
        .unwrap();
    let alone = whole(&store, &index, "2024-01-01", "2024-01-31");
    assert_eq!(alone.left_out, LeftOut::default());
    let short = short_sell(&broker, &second, "2024-01-02", "10", "70");
    store.add_transaction(&short).unwrap();
    let back = buy_back(&broker, &second, "2024-01-03", "10", "60");
    store.add_transaction(&back).unwrap();
    let mut interest = paid(&broker, IncomeKind::Interest(None), "2024-01-02", "5");
    store.add_income(&interest).unwrap();
    interest = paid(&broker, IncomeKind::BorrowFee(second.id), "2024-01-02", "3");
    store.add_income(&interest).unwrap();
    let compared = whole(&store, &index, "2024-01-01", "2024-01-31");
    assert_eq!(total(&compared), total(&alone));
    let left_out = LeftOut {
        short: true,
        interest: true,
        ..LeftOut::default()
    };
    assert_eq!(compared.left_out, left_out);

    // Units received for nothing keep the days of both sides the same.
    let (mut store, broker, [first, _], index) = self::store(&PRICES);
    for (day, cost) in [("2024-01-01", "0"), ("2024-01-03", "50")] {
        let trade = buy(&broker, &first, day, "10", cost);
        store.add_transaction(&trade).unwrap();
    }
    let compared = whole(&store, &index, "2024-01-01", "2024-01-04");
    assert_eq!(twin(&compared)[..2], ["500.00", "0.00"]);
    let total = total(&compared);
    let capital = total.portfolio.average_invested_capital;
    assert_eq!(capital, Some(dec("250")));
    assert_eq!(total.twin.average_invested_capital, capital);
}

#[test]
fn what_the_twin_lacks_leaves_a_gap() {
    let (mut store, broker, [first, _], _) = store(&[]);
    let index = asset("Dollars", Currency::Usd);
    store.add_asset(&index).unwrap();
    store.set_price(&price(&index, "2024-01-01", "10")).unwrap();
    let days = (date("2024-01-01"), date("2024-01-04"));
    let compared = |store: &Store| compare(store, Scope::Portfolio, &index, days, EUR);
    assert!(compared(&store).unwrap().is_empty);
    let trade = buy(&broker, &first, "2024-01-03", "1", "50");
    store.add_transaction(&trade).unwrap();
    let found = compared(&store).unwrap();
    let points = &found.series.points;
    let known: Vec<_> = points.iter().map(|(_, both)| both.is_some()).collect();
    assert_eq!(known, [true, true, false, false]);
    let date = date("2024-01-03");
    assert!(found.missing.contains(&Missing::ExchangeRate { date }));

    store.delete_asset(index.id).unwrap();
    assert!(matches!(compared(&store), Err(Error::NotFound(_))));
}

/// The figures are those of the last visible day: what a later purchase lacks does not concern them.
#[test]
fn what_a_purchase_after_the_visible_days_lacks_is_not_told() {
    let (mut store, broker, [first, _], _) = store(&[]);
    let index = asset("Dollars", Currency::Usd);
    store.add_asset(&index).unwrap();
    store.set_exchange_rate(&rate("2024-01-01", "1")).unwrap();
    // Nothing can be bought at the second price.
    for (day, value) in [("2024-01-01", "10"), ("2024-01-20", "0")] {
        store.set_price(&price(&index, day, value)).unwrap();
    }
    for day in ["2024-01-02", "2024-01-20"] {
        let trade = buy(&broker, &first, day, "1", "50");
        store.add_transaction(&trade).unwrap();
    }
    let period = Period::new(date("2024-01-01"), date("2024-01-31")).unwrap();
    let compared = |end: &str| {
        let window = Period::new(period.start(), date(end)).unwrap();
        let input = store.comparison_input(Scope::Portfolio, index.id, period, window, EUR);
        input.unwrap().compute().unwrap()
    };
    let part = compared("2024-01-05");
    assert_eq!(twin(&part)[0], "50.00");
    assert_eq!((part.missing, part.series.old_rates), (vec![], [].into()));

    let (asset, on) = (index.id, date("2024-01-20"));
    let whole = compared("2024-01-31");
    assert_eq!(whole.missing, [Missing::Price { asset, date: on }]);
    assert!(whole.series.old_rates.contains_key(&on));
}

/// Numbers that look random and are the same in every run (xorshift).
#[cfg(test)]
fn below(state: &mut u64, limit: u64) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state % limit).try_into().unwrap()
}

/// Bought and sold at the close without a fee, whatever the purchases, sales and splits.
#[test]
fn a_portfolio_of_the_index_alone_is_its_own_twin() {
    const DAYS: u32 = 60;
    let day = |on: u32| (date("2023-01-01") + i64::from(on).days()).to_string();
    for seed in 1..=300 {
        let mut state = u64::wrapping_mul(seed, 0x9e37_79b9_7f4a_7c15);
        let mut store = Store::open_in_memory(clock()).unwrap();
        let currency = [EUR, Currency::Usd][below(&mut state, 2) as usize];
        let (broker, index) = add_holding(&mut store, currency);
        // The prices are adjusted for the split, unlike those paid before it.
        let (split_on, factor) = (1 + below(&mut state, 50), 1 + below(&mut state, 3));
        if factor > 1 {
            let split = split(&index, &day(split_on), factor, 1);
            store.set_split(&split).unwrap();
        }
        let mut units = Decimal::ZERO;
        for on in 0..DAYS {
            let mut number = |limit| below(&mut state, limit).into();
            let usd = Decimal::ONE + Decimal::new(number(4_000), 4);
            store
                .set_exchange_rate(&rate(&day(on), &usd.to_string()))
                .unwrap();
            let close = Decimal::new(500 + number(9_000), 2);
            store
                .set_price(&price(&index, &day(on), &close.to_string()))
                .unwrap();
            let factor = Decimal::from(factor);
            let paid = if on < split_on { close * factor } else { close };
            if on == split_on {
                units *= factor;
            }
            let bought = Decimal::new(1 + number(90_000), 3);
            let sold = [dec("0.37"), dec("1")][below(&mut state, 2) as usize];
            let sold = (units * sold).round_dp(4);
            let change = match below(&mut state, 8) {
                0 | 1 => bought,
                2 if !sold.is_zero() => -sold,
                _ => continue,
            };
            units += change;
            let quantity = change.abs().to_string();
            let trade = Transaction {
                kind: if change > Decimal::ZERO {
                    TransactionKind::Buy
                } else {
                    TransactionKind::Sell
                },
                ..buy(&broker, &index, &day(on), &quantity, &paid.to_string())
            };
            store.add_transaction(&trade).unwrap();
        }
        let start = below(&mut state, 40);
        let period = Period::new(date(&day(start)), date(&day(DAYS - 1))).unwrap();
        let days = (period.start(), period.end());
        for shown in [EUR, Currency::Usd] {
            let found = compare(&store, Scope::Portfolio, &index, days, shown).unwrap();
            let own = store.performance(Scope::Portfolio, period, shown).unwrap();
            assert_eq!(total(&found).portfolio, own, "{seed}");
            for (on, both) in found.series.points {
                let more = both.unwrap().difference().unwrap();
                let percent = more.return_percent.unwrap_or_default();
                let all = [more.market_value, more.net_gain, percent];
                assert_eq!(all, [Decimal::ZERO; 3], "seed {seed}, {on}");
            }
        }
    }
}
