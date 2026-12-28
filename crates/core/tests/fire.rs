//! The FIRE simulator, against values computed by hand or with 40 digits by another program, and
//! random plans against the closed formula of compound interest.
#![cfg(test)]

use portfolio_core::{Error, FirePlan, WithdrawalRate, YearlyRate, domain::Sum};
use rust_decimal::{Decimal, prelude::ToPrimitive};

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn yearly(percent: &str) -> YearlyRate {
    YearlyRate::new(dec(percent)).unwrap()
}

fn plan(start: &str, saving: &str, target: &str, annual_return: &str) -> FirePlan {
    FirePlan {
        start: dec(start),
        saving: dec(saving),
        target: dec(target),
        annual_return: yearly(annual_return),
        inflation: yearly("2"),
    }
}

fn months(plan: FirePlan) -> Option<u32> {
    plan.simulate().unwrap().entered.months
}

#[test]
fn known_plans_take_the_computed_time() {
    let rate = WithdrawalRate::new(dec("4")).unwrap();
    let target = rate.target(Sum::new(dec("24000")).unwrap()).unwrap();
    assert_eq!(target, dec("600000"));
    assert_eq!(rate.monthly(target).unwrap(), dec("2000"));
    assert_eq!(rate.monthly(dec("-1")).unwrap(), dec("0"));

    for (annual_return, expected) in [("3", 440), ("5", 324), ("7", 262)] {
        let plan = plan("50000", "1000", "600000", annual_return);
        assert_eq!(months(plan), Some(expected), "{annual_return} %");
    }
    // The three returns of one simulation are those above.
    let simulation = plan("50000", "1000", "600000", "5").simulate().unwrap();
    let courses = [simulation.lower, simulation.entered, simulation.higher];
    let found = courses.each_ref().map(|course| course.months);
    assert_eq!(found, [Some(440), Some(324), Some(262)]);
    let returns = courses.each_ref().map(|course| course.annual_return.get());
    assert_eq!(returns, [dec("3"), dec("5"), dec("7")]);
    for course in courses {
        let [.., before, last] = course.wealth[..] else {
            panic!("no wealth")
        };
        assert_eq!(course.wealth[0], dec("50000"));
        assert_eq!(course.wealth.len(), course.months.unwrap() as usize + 1);
        assert!(before < target && last >= target);
    }
}

#[test]
fn without_a_real_return_the_savings_add_up() {
    // The ceiling of (target - start) / saving: 549.0 and 549.01, which needs one month more.
    assert_eq!(months(plan("51000", "1000", "600000", "2")), Some(549));
    assert_eq!(months(plan("50990", "1000", "600000", "2")), Some(550));
    let wealth = plan("10", "0.1", "10.3", "2").simulate().unwrap();
    let expected = ["10", "10.1", "10.2", "10.3"].map(dec);
    assert_eq!(wealth.entered.wealth, expected);
}

#[test]
fn a_target_can_be_reached_already_or_never() {
    for start in ["600000", "600000.01"] {
        let simulation = plan(start, "-5000", "600000", "2").simulate().unwrap();
        assert_eq!(simulation.entered.months, Some(0));
        assert_eq!(simulation.entered.wealth, [dec(start)]);
    }
    // Without saving, only the return counts: it doubles in log(2) / log(1.05 / 1.02) = 23.9 years.
    let alone = plan("300000", "0", "600000", "5");
    assert_eq!(months(alone), Some(287));
    // Nothing to grow, less and less, and a loss that eats the savings.
    for (start, saving, annual_return) in [
        ("0", "0", "5"),
        ("-10", "0", "5"),
        ("50000", "-1000", "5"),
        ("50000", "0", "2"),
        ("50000", "100", "-10"),
    ] {
        let plan = plan(start, saving, "600000", annual_return);
        assert_eq!(months(plan), None, "{start} {saving} {annual_return}");
    }
    // Nobody spends more than what is left, and it stops there.
    let spent = plan("2500", "-1000", "600000", "2").simulate().unwrap();
    assert_eq!(spent.entered.wealth, ["2500", "1500", "500", "0"].map(dec));
    // Spending less than what the wealth earns only takes longer.
    assert!(months(plan("500000", "-1000", "600000", "7")).is_some());

    // One hundred years are the limit, and still count.
    assert_eq!(months(plan("0", "1", "1200", "2")), Some(1200));
    let later = plan("0", "1", "1200.01", "2").simulate().unwrap();
    assert_eq!(
        (later.entered.months, later.entered.wealth.len()),
        (None, 1201)
    );
}

/// A yearly return of 10 % gives exactly 110,000 after a year, but the twelfth root is rounded.
#[test]
fn a_target_reached_exactly_takes_no_month_more() {
    for (annual_return, inflation, target, expected) in [
        ("10", "0", "110000", 12),
        ("10", "0", "161051", 60),
        ("3", "0", "103000", 12),
        ("12.2", "2", "110000", 12),
        // A cent more is not reached.
        ("10", "0", "110000.01", 13),
    ] {
        let plan = FirePlan {
            inflation: yearly(inflation),
            ..plan("100000", "0", target, annual_return)
        };
        assert_eq!(months(plan), Some(expected), "{annual_return} {target}");
    }
}

#[test]
fn debts_earn_no_return() {
    let wealth = plan("-1000", "600", "300", "5").simulate().unwrap().entered;
    let [_, owed, owned, _] = wealth.wealth[..] else {
        panic!("{wealth:?}")
    };
    assert_eq!((owed, owned), (dec("-400"), dec("200")));
}

#[test]
fn refuses_senseless_rates() {
    for percent in ["0", "-4"] {
        let error = WithdrawalRate::new(dec(percent)).unwrap_err();
        assert!(matches!(error, Error::NotPositive(_)));
    }
    let too_much = WithdrawalRate::new(dec("100.1")).unwrap_err();
    assert!(matches!(too_much, Error::OutOfRange(_)));
    for percent in ["-50.1", "100.1"] {
        let error = YearlyRate::new(dec(percent)).unwrap_err();
        assert!(matches!(error, Error::OutOfRange(_)));
    }
    // At the limits, the returns around them still compute.
    for (annual_return, inflation) in [("-50", "100"), ("100", "-50")] {
        let plan = FirePlan {
            inflation: yearly(inflation),
            ..plan("50000", "1000", "600000", annual_return)
        };
        plan.simulate().unwrap();
    }
}

#[test]
fn very_large_amounts_are_computed_or_refused() {
    let zeros = "000000000000000000";
    let large = |amount: &str| format!("{amount}{zeros}");
    let plan = plan(&large("50000"), &large("1000"), &large("600000"), "5");
    assert_eq!(months(plan), Some(324));

    let most = Decimal::MAX;
    let rate = WithdrawalRate::new(dec("4")).unwrap();
    assert!(matches!(
        rate.target(Sum::new(most).unwrap()),
        Err(Error::Overflow)
    ));
    assert!(rate.monthly(most).is_ok());
    let beyond = FirePlan {
        start: most - Decimal::ONE,
        saving: most,
        target: most,
        ..plan
    };
    assert!(matches!(beyond.simulate(), Err(Error::Overflow)));
    let tiny = WithdrawalRate::new(Decimal::new(1, 28)).unwrap();
    assert!(matches!(
        tiny.target(Sum::new(most).unwrap()),
        Err(Error::Overflow)
    ));
}

/// Numbers that look random and are the same in every run (xorshift).
struct Numbers(u64);

impl Numbers {
    fn between(&mut self, low: i64, high: i64) -> Decimal {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let width = u64::try_from(high - low + 1).unwrap();
        Decimal::new(low + i64::try_from(self.0 % width).unwrap(), 2)
    }

    fn plan(&mut self, least_start: i64, least_saving: i64) -> FirePlan {
        FirePlan {
            start: self.between(least_start, 80_000_000),
            saving: self.between(least_saving, 500_000),
            target: self.between(1, 200_000_000),
            annual_return: YearlyRate::new(self.between(-500, 1200)).unwrap(),
            inflation: YearlyRate::new(self.between(-200, 800)).unwrap(),
        }
    }
}

/// What the formula of compound interest gives after some months.
fn compound(plan: &FirePlan, months: u32) -> f64 {
    let number = |value: Decimal| value.to_f64().unwrap();
    let yearly = |rate: YearlyRate| 1.0 + number(rate.get()) / 100.0;
    let factor = (yearly(plan.annual_return) / yearly(plan.inflation)).powf(1.0 / 12.0);
    let growth = factor.powf(f64::from(months));
    let payments = if (factor - 1.0).abs() < 1e-12 {
        f64::from(months)
    } else {
        (growth - 1.0) / (factor - 1.0)
    };
    number(plan.start) * growth + number(plan.saving) * payments
}

#[test]
fn random_plans_agree_with_compound_interest() {
    let mut numbers = Numbers(0x9e37_79b9_7f4a_7c15);
    let mut reached = 0;
    for _ in 0..1000 {
        let plan = numbers.plan(0, 0);
        let target = plan.target.to_f64().unwrap();
        let found = months(plan);
        reached += u32::from(found.is_some_and(|months| months > 0));
        let last = found.unwrap_or(FirePlan::MAX_MONTHS);
        if found.is_some() {
            assert!(compound(&plan, last) >= target * (1.0 - 1e-9), "{plan:?}");
        }
        let before = if found.is_some() {
            last.checked_sub(1)
        } else {
            Some(last)
        };
        // The formula only rises or only falls, so the month before is enough.
        if let Some(before) = before {
            assert!(compound(&plan, before) < target * (1.0 + 1e-9), "{plan:?}");
        }
    }
    assert!(reached > 500, "{reached}");
}

#[test]
fn more_saving_or_more_return_never_takes_longer() {
    let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
    let time = |plan: FirePlan| months(plan).unwrap_or(u32::MAX);
    for _ in 0..1000 {
        let plan = numbers.plan(-20_000_000, -300_000);
        let more_saving = FirePlan {
            saving: plan.saving + numbers.between(0, 50_000),
            ..plan
        };
        let higher = plan.annual_return.get() + numbers.between(0, 300);
        let more_return = FirePlan {
            annual_return: YearlyRate::new(higher).unwrap(),
            ..plan
        };
        let longest = time(plan);
        assert!(time(more_saving) <= longest, "{plan:?}");
        assert!(time(more_return) <= longest, "{plan:?}");
        let around = plan.simulate().unwrap();
        let [lower, entered, higher] = [around.lower, around.entered, around.higher]
            .map(|course| course.months.unwrap_or(u32::MAX));
        assert!(higher <= entered && entered <= lower, "{plan:?}");
    }
}
