//! When the user could live from what they own (*Financial Independence, Retire Early*).
//!
//! These are estimates of a future nobody knows: they never touch the real figures. Everything is in
//! the money of today, so inflation is taken off the return.

use rust_decimal::Decimal;

use crate::{
    Error, Result,
    domain::Sum,
    math::{add, div, mul, sub},
};

const HUNDRED: Decimal = Decimal::ONE_HUNDRED;
const MONTHS_PER_YEAR: Decimal = Decimal::from_parts(12, 0, 0, false, 0);
/// Points of percentage between the return entered and the two others of a [`Simulation`].
const SPREAD: Decimal = Decimal::TWO;
/// Part of the target that may lack after a calculation: far more than its rounding, and far less
/// than a cent. Otherwise a target reached exactly after some years would take a month more.
const ROUNDING: Decimal = Decimal::from_parts(1, 0, 0, false, 18);

/// Return or inflation of a year, in percent. Its limits are wider than any lasting one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearlyRate(Decimal);

impl YearlyRate {
    pub fn new(percent: Decimal) -> Result<Self> {
        let limits = Decimal::from(-50)..=HUNDRED;
        if limits.contains(&percent) {
            Ok(Self(percent))
        } else {
            Err(Error::OutOfRange("a yearly rate"))
        }
    }

    #[must_use]
    pub const fn get(self) -> Decimal {
        self.0
    }

    /// This rate with 2 points less, itself, and with 2 points more, within what can be computed.
    fn around(self) -> Result<[Self; 3]> {
        Ok([Self(sub(self.0, SPREAD)?), self, Self(add(self.0, SPREAD)?)])
    }

    /// What an amount is multiplied by in a year.
    fn factor(self) -> Result<Decimal> {
        add(Decimal::ONE, div(self.0, HUNDRED)?)
    }
}

/// Part of the wealth that is spent each year, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WithdrawalRate(Decimal);

impl WithdrawalRate {
    pub fn new(percent: Decimal) -> Result<Self> {
        if percent <= Decimal::ZERO {
            return Err(Error::NotPositive("a withdrawal rate"));
        }
        if percent > HUNDRED {
            return Err(Error::OutOfRange("a withdrawal rate"));
        }
        Ok(Self(percent))
    }

    /// The wealth that pays for these expenses of a year.
    pub fn target(self, expenses: Sum) -> Result<Decimal> {
        div(expenses.get(), div(self.0, HUNDRED)?)
    }

    /// What this wealth pays for each month. Debts pay for nothing.
    pub fn monthly(self, wealth: Decimal) -> Result<Decimal> {
        let yearly = mul(wealth.max(Decimal::ZERO), div(self.0, HUNDRED)?)?;
        div(yearly, MONTHS_PER_YEAR)
    }
}

/// Expenses of a year that is like this month.
pub fn yearly_expenses(monthly: Sum) -> Result<Sum> {
    Sum::new(mul(monthly.get(), MONTHS_PER_YEAR)?)
}

/// From where to where, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirePlan {
    /// Below zero if more is owed than owned.
    pub start: Decimal,
    /// Added at the end of each month, or taken away if it is negative.
    pub saving: Decimal,
    pub target: Decimal,
    pub annual_return: YearlyRate,
    pub inflation: YearlyRate,
}

/// How the wealth evolves with one return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Course {
    pub annual_return: YearlyRate,
    /// Months until the target is reached, or `None` if it is not within
    /// [`MAX_MONTHS`](FirePlan::MAX_MONTHS).
    pub months: Option<u32>,
    /// Today, then after each month. It ends when the target is reached or nothing is left.
    pub wealth: Vec<Decimal>,
}

/// The same plan with three returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulation {
    pub lower: Course,
    pub entered: Course,
    pub higher: Course,
}

impl FirePlan {
    /// A hundred years.
    pub const MAX_MONTHS: u32 = 1200;

    pub fn simulate(&self) -> Result<Simulation> {
        let [lower, entered, higher] = self.annual_return.around()?;
        Ok(Simulation {
            lower: self.course(lower)?,
            entered: self.course(entered)?,
            higher: self.course(higher)?,
        })
    }

    fn course(&self, annual_return: YearlyRate) -> Result<Course> {
        let real = div(annual_return.factor()?, self.inflation.factor()?)?;
        let factor = twelfth_root(real)?;
        let nearly = sub(self.target, mul(self.target, ROUNDING)?)?;
        let mut wealth = self.start;
        let mut course = Course {
            annual_return,
            months: None,
            wealth: vec![wealth],
        };
        for month in 0..=Self::MAX_MONTHS {
            // The start is not computed, so nothing may lack.
            if wealth >= self.target || (month > 0 && wealth >= nearly) {
                course.months = Some(month);
                break;
            }
            let is_over = wealth <= Decimal::ZERO && self.saving <= Decimal::ZERO;
            if is_over || month == Self::MAX_MONTHS {
                break;
            }
            wealth = self.next(wealth, factor)?;
            course.wealth.push(wealth);
        }
        Ok(course)
    }

    /// The wealth a month later.
    fn next(&self, wealth: Decimal, factor: Decimal) -> Result<Decimal> {
        // What is owed earns no return, and its interest is not known.
        if wealth <= Decimal::ZERO {
            return add(wealth, self.saving);
        }
        // Nobody spends more than what is left.
        Ok(add(mul(wealth, factor)?, self.saving)?.max(Decimal::ZERO))
    }
}

/// The number that gives `value`, between 0.2 and 5, once multiplied by itself twelve times.
///
/// Newton's method from above, until the 28 digits of a decimal allow nothing better: the error is
/// a few units of the last digit. Each multiplication and division rounds to these digits, half to
/// even. One stays exactly one, so that without a real return the savings just add up.
fn twelfth_root(value: Decimal) -> Result<Decimal> {
    let eleven = sub(MONTHS_PER_YEAR, Decimal::ONE)?;
    let mut root = value.max(Decimal::ONE);
    loop {
        let mut power = Decimal::ONE;
        for _ in 0..11 {
            power = mul(power, root)?;
        }
        let sum = add(mul(root, eleven)?, div(value, power)?)?;
        let closer = div(sum, MONTHS_PER_YEAR)?;
        // From above, each step goes down until only the rounding is left.
        if closer >= root {
            return Ok(root);
        }
        root = closer;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roots computed with 40 digits by another program, for returns over inflations in percent.
    #[test]
    fn the_root_has_all_its_digits() {
        let known = [
            (103, 102, "1.0008133451647173707847571092"),
            (105, 102, "1.0024185480529860196502261159"),
            (107, 102, "1.0039959644253570443651962466"),
            (48, 200, "0.8878731786986872273644432916"),
            (202, 50, "1.1233931733603527525747599114"),
            (1, 1, "1"),
        ];
        let tolerance = Decimal::new(3, 28);
        for (gain, inflation, root) in known {
            let value = Decimal::from(gain) / Decimal::from(inflation);
            let difference = twelfth_root(value).unwrap() - root.parse::<Decimal>().unwrap();
            assert!(
                difference.abs() <= tolerance,
                "{gain}/{inflation}: {difference}"
            );
        }
        assert_eq!(twelfth_root(Decimal::ONE).unwrap(), Decimal::ONE);
    }
}
