//! The checks of the risks against an independent model, with histories in two currencies.

use std::{cmp::Ordering, collections::BTreeMap};

use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    RiskCheck, RiskFinding, RiskGap, RiskSettings, Scope, Store,
    domain::{Amount, Asset, AssetId, AssetKind, Currency, Sum},
    risk_period,
};
use rust_decimal::{Decimal, prelude::ToPrimitive};

use crate::{
    Numbers,
    common::{account, asset, buy, clock, date, dec, price, rate, sell, split},
    entries::cash,
    short::{buy_back, short_sell},
};

/// Last day, and first of its twelve months.
const PERIODS: [(&str, &str); 5] = [
    ("2024-02-29", "2023-03-01"),
    ("2025-02-28", "2024-02-29"),
    ("2025-03-01", "2024-03-02"),
    ("2024-06-30", "2023-07-01"),
    ("2024-12-31", "2024-01-01"),
];

fn any_currency(numbers: &mut Numbers) -> Currency {
    [Currency::Eur, Currency::Usd][usize::from(numbers.below(2) == 0)]
}

/// Dollars for a euro, from each day on.
struct Rates(Vec<(Date, f64)>);

impl Rates {
    fn euros(&self, amount: f64, from: Currency, day: Date) -> f64 {
        let known = self.0.iter().rfind(|(from, _)| *from <= day).unwrap();
        match from {
            Currency::Eur => amount,
            Currency::Usd => amount / known.1,
        }
    }
}

struct Trade {
    day: Date,
    units: f64,
    opens: bool,
    /// In euros, like the fee.
    amount: f64,
    fee: f64,
}

struct Line {
    account: usize,
    asset: Asset,
    is_short: bool,
    trades: Vec<Trade>,
    opening_price: f64,
    value: f64,
}

/// Fees of the days, sum of the capital of each open day, and these days.
fn fees_and_capital(lines: &[&Line], start: Date, end: Date) -> (f64, f64, usize) {
    let mut open = BTreeMap::new();
    let mut fees = 0.0;
    for line in lines {
        let (mut units, mut capital) = (0.0, 0.0);
        for trade in line.trades.iter().filter(|trade| trade.day < start) {
            units += if trade.opens {
                trade.units
            } else {
                -trade.units
            };
        }
        if units > 0.0 {
            capital = units * line.opening_price;
        }
        let mut day = start;
        while day <= end {
            let (mut of_day, mut is_open) = (capital, units > 0.0);
            for trade in line.trades.iter().filter(|trade| trade.day == day) {
                fees += trade.fee;
                if trade.opens {
                    units += trade.units;
                    capital += trade.amount;
                    of_day += trade.amount;
                    is_open = true;
                } else {
                    capital -= capital * trade.units / units;
                    units -= trade.units;
                }
            }
            if is_open {
                *open.entry(day).or_insert(0.0) += of_day;
            }
            day = day.tomorrow().unwrap();
        }
    }
    (fees, open.values().sum(), open.len())
}

/// `None` stands for nothing to compare with.
fn compare(finding: &RiskFinding, expected: Option<f64>, context: &str) {
    let context = format!("{context} {finding:?} {expected:?}");
    let Some(expected) = expected else {
        let is_unknown = matches!(
            finding.outcome,
            Some(Err(RiskGap::NothingHeld
                | RiskGap::NothingOwned
                | RiskGap::NothingInvested
                | RiskGap::OnlyShorts))
        );
        assert!(is_unknown, "{context}");
        return;
    };
    let Some(Ok(measure)) = &finding.outcome else {
        panic!("{context}");
    };
    let difference = measure.value.to_f64().unwrap() - expected;
    assert!(difference.abs() < 0.005_001, "{context}");
    let limit = finding.limit.to_f64().unwrap();
    if (expected - limit).abs() > 1e-9 {
        assert_eq!(measure.side, expected.total_cmp(&limit), "{context}");
        assert_eq!(measure.value.cmp(&finding.limit), measure.side, "{context}");
    }
    let crossed = [Ordering::Greater, Ordering::Less];
    let crossed = crossed[usize::from(finding.check == RiskCheck::Reserve)];
    assert_eq!(measure.is_respected, measure.side != crossed, "{context}");
}

#[test]
fn random_histories_agree_with_a_model() {
    let mut numbers = Numbers(11);
    let mut measured = 0;
    for round in 0..150 {
        let (last, first) = PERIODS[numbers.below(5) as usize];
        let (end, start) = (date(last), date(first));
        let period = risk_period(end).unwrap();
        assert_eq!((period.start(), period.end()), (start, end));
        let mut store = Store::open_in_memory(clock()).unwrap();
        let accounts = ["First", "Second"].map(account);
        for account in &accounts {
            store.add_account(account).unwrap();
        }
        let mut rates = Rates(Vec::new());
        for days in [800, 300, 100, 2] {
            let day = end.checked_sub(days.days()).unwrap();
            let cents = 90 + numbers.below(60);
            let dollars = format!("{}.{:02}", cents / 100, cents % 100);
            store
                .set_exchange_rate(&rate(&day.to_string(), &dollars))
                .unwrap();
            rates.0.push((day, cents as f64 / 100.0));
        }

        let mut lines = Vec::new();
        for index in 0..numbers.below(6) {
            let kind = [AssetKind::Crypto, AssetKind::Stock][numbers.below(2) as usize];
            let asset = Asset {
                kind,
                ..asset(&format!("Asset {index}"), any_currency(&mut numbers))
            };
            store.add_asset(&asset).unwrap();
            let opening = start.yesterday().unwrap();
            let (before, now) = (numbers.below(90) + 1, numbers.below(90) + 1);
            for (day, euros) in [(opening, before), (end, now)] {
                store
                    .set_price(&price(&asset, &day.to_string(), &euros.to_string()))
                    .unwrap();
            }
            // Prices are adjusted for it: one unit bought before is two of today.
            let split_on = end.checked_sub((numbers.below(480) as i64).days()).unwrap();
            let is_split = numbers.below(3) == 0;
            if is_split {
                store
                    .set_split(&split(&asset, &split_on.to_string(), 2, 1))
                    .unwrap();
            }
            let place = numbers.below(2) as usize;
            let is_short = numbers.below(4) == 0;
            let (mut units, mut trades) = (0, Vec::new());
            let mut back = 500 - numbers.below(480);
            for _ in 0..=numbers.below(8) {
                let day = end.checked_sub((back as i64).days()).unwrap();
                let opens = units == 0 || numbers.below(2) == 0;
                let count = if opens {
                    numbers.below(20) + 1
                } else {
                    [units, numbers.below(units) + 1][numbers.below(2) as usize]
                };
                units = if opens { units + count } else { units - count };
                let old = if is_split && day < split_on { 2 } else { 1 };
                let (paid, fee) = (numbers.below(50) + 1, numbers.below(5));
                let new = match (is_short, opens) {
                    (false, true) => buy,
                    (false, false) => sell,
                    (true, true) => short_sell,
                    (true, false) => buy_back,
                };
                let mut trade = new(
                    &accounts[place],
                    &asset,
                    &day.to_string(),
                    // Counted like today in the model, and like on that day in the application.
                    &(Decimal::from(count) / Decimal::from(old)).to_string(),
                    &paid.to_string(),
                );
                trade.price_currency = any_currency(&mut numbers);
                trade.fee_currency = any_currency(&mut numbers);
                trade.fee = Amount::new(fee.into()).unwrap();
                store.add_transaction(&trade).unwrap();
                trades.push(Trade {
                    day,
                    units: count as f64,
                    opens,
                    amount: rates.euros(
                        (count * paid) as f64 / old as f64,
                        trade.price_currency,
                        day,
                    ),
                    fee: rates.euros(fee as f64, trade.fee_currency, day),
                });
                // One a day: within a day, the application has an order of its own.
                if back == 0 {
                    break;
                }
                back -= numbers.below(back.min(120)) + 1;
            }
            lines.push(Line {
                account: place,
                is_short,
                trades,
                opening_price: rates.euros(before as f64, asset.currency, opening),
                value: rates.euros((units * now) as f64, asset.currency, end),
                asset,
            });
        }

        let mut balances = Vec::new();
        for (place, account) in accounts.iter().enumerate() {
            for (code, currency) in [("EUR", Currency::Eur), ("USD", Currency::Usd)] {
                if numbers.below(3) == 0 {
                    continue;
                }
                let amount = numbers.below(900) as i64 - 200;
                store
                    .add_cash(&[cash(account, "balance", last, &format!("{amount} {code}"))])
                    .unwrap();
                balances.push((place, rates.euros(amount as f64, currency, end)));
            }
        }
        let mut settings = RiskSettings::default();
        for check in RiskCheck::ALL {
            let limit = format!("{}.5", numbers.below(100));
            settings.set_limit(check, dec(&limit)).unwrap();
        }
        settings.monthly_expenses = Some(Sum::new(dec("123.45")).unwrap());

        let report = store.report(period, Currency::Eur).unwrap();
        for scope in [None, Some(0), Some(1)] {
            let in_scope = |place: usize| scope.is_none_or(|one| one == place);
            let mine: Vec<_> = lines.iter().filter(|line| in_scope(line.account)).collect();
            let sum = |is_in: &dyn Fn(&Line) -> bool| -> f64 {
                let lines = mine.iter().filter(|line| is_in(line));
                lines.map(|line| line.value).sum()
            };
            let held = sum(&|line| !line.is_short);
            let percent = |part: f64, whole: f64| (whole > 0.0).then_some(100.0 * part / whole);
            let one = |id: AssetId| sum(&|line| !line.is_short && line.asset.id == id);
            let largest = mine.iter().map(|line| one(line.asset.id));
            let of_account = |place: usize| {
                let units = lines.iter();
                let units = units.filter(|line| line.account == place && !line.is_short);
                let cash = balances.iter().filter(|one| one.0 == place && one.1 > 0.0);
                units.map(|line| line.value).sum::<f64>() + cash.map(|one| one.1).sum::<f64>()
            };
            let (one, two) = (of_account(0), of_account(1));
            let (fees, capital, days) = fees_and_capital(&mine, start, end);
            let cash = balances.iter().filter(|one| in_scope(one.0));
            let cash: Vec<_> = cash.map(|one| one.1).collect();
            let expected = [
                percent(largest.fold(0.0, f64::max), held),
                percent(one.max(two), one + two),
                percent(
                    sum(&|line| !line.is_short && line.asset.currency == Currency::Usd),
                    held,
                ),
                percent(
                    sum(&|line| !line.is_short && line.asset.kind == AssetKind::Crypto),
                    held,
                ),
                percent(fees * days as f64, capital),
                (!cash.is_empty()).then(|| cash.iter().sum::<f64>().max(0.0) / 123.45),
                percent(sum(&|line| line.is_short), held),
            ];
            let scope = scope.map_or(Scope::Portfolio, |place| Scope::Account(accounts[place].id));
            for (finding, expected) in report.risks(scope, &settings).findings.iter().zip(expected)
            {
                let context = format!("{round} {last} {scope:?}");
                if finding.check == RiskCheck::Reserve && expected.is_none() {
                    assert!(matches!(finding.outcome, Some(Err(RiskGap::NoBalance))));
                    continue;
                }
                compare(finding, expected, &context);
                measured += usize::from(expected.is_some());
            }
        }
    }
    assert!(measured > 2000, "{measured}");
}
