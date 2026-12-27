//! Performance of holdings over a period, in one reporting currency.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Missing, Result,
    domain::{Asset, Currency, PricePoint, Rate, Split, Transaction},
    math::{add, div, mul, sub},
    position::{Event, Position, timeline},
};

/// Days covered by a calculation, first and last day included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    start: Date,
    end: Date,
}

impl Period {
    pub fn new(start: Date, end: Date) -> Result<Self> {
        if end < start {
            return Err(Error::InvalidPeriod);
        }
        Ok(Self { start, end })
    }

    #[must_use]
    pub const fn start(&self) -> Date {
        self.start
    }

    #[must_use]
    pub const fn end(&self) -> Date {
        self.end
    }

    /// Day whose closing value is the start value.
    pub(crate) fn opening_day(&self) -> Date {
        // Nothing can be held before the first representable day, so its valuation is never used.
        self.start.yesterday().unwrap_or(self.start)
    }
}

/// Performance of a holding or a group of holdings over a [`Period`].
///
/// Amounts are in [`currency`](Self::currency) and not rounded. Two kinds of gains are reported:
///
/// - `net_gain` and `return_percent` are those *of the period*: units already held when it starts
///   count from their start value;
/// - `realised_gain` and `unrealised_gain` compare with the purchase prices, whenever the units
///   were bought. `market_value - invested_capital == unrealised_gain` always holds.
///
/// So `realised_gain + unrealised_gain - fees == net_gain` holds (up to the last decimal) only if
/// nothing was held when the period starts, for instance if it covers the whole history. Otherwise,
/// the first two include what the units held had gained before.
///
/// # Return on average invested capital
///
/// `return_percent` is `net_gain / average_invested_capital * 100`. The average gives each
/// calendar day of the period on which units were held at any moment the same weight:
///
/// - the capital starts from the start value, unlike `invested_capital`;
/// - the capital of a day is the capital at the start of the day plus the purchases of the day; the
///   cost of units sold leaves the capital on the next day;
/// - the day of the first purchase and the day of the last sale therefore both count, and a
///   position bought and sold on the same day counts for one day;
/// - days without any open position do not count.
///
/// For a group, the capital of a day is the sum over its holdings, and a day counts once if any
/// holding is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Performance {
    /// Reporting currency of all amounts.
    pub currency: Currency,
    /// Units held at the end, as counted on that day; `None` for a group of different assets.
    pub quantity: Option<Decimal>,
    /// Weighted average purchase price of the units held at the end, without fees and including
    /// purchases before the period. `None` without units or for a group of different assets.
    pub average_unit_cost: Option<Decimal>,
    /// Value at the close of the day before the period.
    pub start_value: Decimal,
    /// Value at the close of the last day.
    pub market_value: Decimal,
    /// Purchases of the period, without fees.
    pub buys: Decimal,
    /// Sales of the period, without fees.
    pub sells: Decimal,
    /// Weighted average purchase cost of the units held at the end, without fees and including
    /// purchases before the period.
    pub invested_capital: Decimal,
    /// Average capital over the days with an open position, starting from the start value; `None`
    /// without such a day. Only explains `return_percent`: not the average of `invested_capital`.
    pub average_invested_capital: Option<Decimal>,
    /// Sales of the period minus the purchase cost of the units sold.
    pub realised_gain: Decimal,
    /// Market value minus invested capital.
    pub unrealised_gain: Decimal,
    /// Fees of the period's purchases and sales.
    pub fees: Decimal,
    /// Market value - start value - purchases + sales - fees.
    pub net_gain: Decimal,
    /// Return on average invested capital, in percent; `None` if no capital was invested.
    pub return_percent: Option<Decimal>,
}

/// An asset with the market data its valuations need.
#[derive(Debug)]
pub(crate) struct AssetData {
    pub(crate) asset: Asset,
    pub(crate) splits: Vec<Split>,
    /// Latest price on or before [`Period::opening_day`].
    pub(crate) opening_price: Option<PricePoint>,
    /// Latest price on or before the end of the period.
    pub(crate) closing_price: Option<PricePoint>,
}

/// One holding: an asset and its transactions in one account.
#[derive(Debug)]
pub(crate) struct Holding<'a> {
    pub(crate) data: &'a AssetData,
    pub(crate) transactions: Vec<&'a Transaction>,
}

/// Computes the performance of a group of holdings. `single_asset` tells whether adding up their
/// quantities makes sense.
pub(crate) fn compute(
    holdings: &[Holding<'_>],
    rates: &BTreeMap<Date, Rate>,
    period: Period,
    currency: Currency,
    single_asset: bool,
) -> Result<Performance> {
    let mut calculation = Calculation {
        period,
        currency,
        single_asset,
        rates,
        missing: BTreeSet::new(),
        totals: Totals::default(),
    };
    for holding in holdings {
        calculation.add_holding(holding)?;
    }
    if !calculation.missing.is_empty() {
        return Err(Error::MissingData(
            calculation.missing.into_iter().collect(),
        ));
    }
    calculation.totals.into_performance(currency, single_asset)
}

struct Calculation<'a> {
    period: Period,
    currency: Currency,
    single_asset: bool,
    rates: &'a BTreeMap<Date, Rate>,
    /// Data not found so far. A placeholder stands in for it, and `compute` discards the result.
    missing: BTreeSet<Missing>,
    totals: Totals,
}

impl Calculation<'_> {
    fn add_holding(&mut self, holding: &Holding<'_>) -> Result<()> {
        let data = holding.data;
        let events = timeline(holding.transactions.iter().copied(), &data.splits);
        let first = events.partition_point(|event| event.date() < self.period.start);
        let last = events.partition_point(|event| event.date() <= self.period.end);
        let (until_end, after) = events.split_at(last);
        let (before, during) = until_end.split_at(first);

        let (mut position, purchase_cost) = self.open_position(before, data.asset.currency)?;
        let opening_day = self.period.opening_day();
        let later = during.iter().chain(after);
        let start_value = self.value(position, later, data, data.opening_price, opening_day)?;

        let start = Costs {
            purchase: purchase_cost,
            capital: start_value,
        };
        let purchase_cost = self.run_period(&mut position, start, during, data.asset.currency)?;
        let end_value = self.value(position, after, data, data.closing_price, self.period.end)?;

        let totals = &mut self.totals;
        totals.start_value = add(totals.start_value, start_value)?;
        totals.end_value = add(totals.end_value, end_value)?;
        totals.purchase_cost = add(totals.purchase_cost, purchase_cost)?;
        if self.single_asset {
            totals.quantity = add(totals.quantity, position.quantity()?)?;
        }
        Ok(())
    }

    /// Applies the events of the period and returns the purchase cost of the units left at its end.
    fn run_period(
        &mut self,
        position: &mut Position,
        mut costs: Costs,
        events: &[Event<'_>],
        currency: Currency,
    ) -> Result<Decimal> {
        let mut uncounted = day_number(self.period.start);
        for day in events.chunk_by(|a, b| a.date() == b.date()) {
            let sales = day.partition_point(|event| !matches!(event, Event::Sell(_)));
            let (splits_and_buys, sells) = day.split_at(sales);
            let Some(today) = day.first().map(|event| day_number(event.date())) else {
                continue;
            };
            if !position.is_empty() {
                self.totals.count_days(uncounted, today, costs.capital)?;
            }
            for event in splits_and_buys {
                position.apply(*event, Decimal::ZERO)?;
                if let Event::Buy(buy) = event {
                    let amount = self.record_fee_and_convert(buy, currency)?;
                    costs.purchase = add(costs.purchase, amount)?;
                    costs.capital = add(costs.capital, amount)?;
                    self.totals.buys = add(self.totals.buys, amount)?;
                }
            }
            if !position.is_empty() {
                self.totals.count_days(today, today + 1, costs.capital)?;
            }
            for event in sells {
                // Both costs lose the share of the units sold: only the second sale is kept.
                let mut same_position = *position;
                let capital = same_position.apply(*event, costs.capital)?;
                costs.capital = sub(costs.capital, capital)?;
                let cost = position.apply(*event, costs.purchase)?;
                costs.purchase = sub(costs.purchase, cost)?;
                if let Event::Sell(sale) = event {
                    let amount = self.record_fee_and_convert(sale, currency)?;
                    self.totals.sells = add(self.totals.sells, amount)?;
                    let gain = sub(amount, cost)?;
                    self.totals.realised_gain = add(self.totals.realised_gain, gain)?;
                }
            }
            uncounted = today + 1;
        }
        if !position.is_empty() {
            let end = day_number(self.period.end) + 1;
            self.totals.count_days(uncounted, end, costs.capital)?;
        }
        Ok(costs.purchase)
    }

    /// Adds the fee to the totals and returns the amount without fee.
    fn record_fee_and_convert(
        &mut self,
        transaction: &Transaction,
        currency: Currency,
    ) -> Result<Decimal> {
        let fee = self.convert(transaction.fee.get(), currency, transaction.date)?;
        self.totals.fees = add(self.totals.fees, fee)?;
        self.convert(gross_amount(transaction)?, currency, transaction.date)
    }

    /// The units held after the events before the period, and their weighted average purchase cost.
    fn open_position(
        &mut self,
        events: &[Event<'_>],
        currency: Currency,
    ) -> Result<(Position, Decimal)> {
        // Purchases before the position was last empty no longer matter, and neither do their
        // exchange rates: a missing one must not fail the calculation.
        let mut position = Position::EMPTY;
        let mut reopened = 0;
        for (index, event) in events.iter().enumerate() {
            if position.is_empty() {
                reopened = index;
            }
            position.apply(*event, Decimal::ZERO)?;
        }
        if position.is_empty() {
            return Ok((position, Decimal::ZERO));
        }

        let mut position = Position::EMPTY;
        let mut cost = Decimal::ZERO;
        for event in events.iter().skip(reopened) {
            cost = sub(cost, position.apply(*event, cost)?)?;
            if let Event::Buy(buy) = event {
                let amount = self.convert(gross_amount(buy)?, currency, buy.date)?;
                cost = add(cost, amount)?;
            }
        }
        Ok((position, cost))
    }

    /// Value of a position on a day. Prices are adjusted for all splits, so the units are too, with
    /// the splits among the `later` events.
    fn value<'e>(
        &mut self,
        mut position: Position,
        later: impl IntoIterator<Item = &'e Event<'e>>,
        data: &AssetData,
        price: Option<PricePoint>,
        date: Date,
    ) -> Result<Decimal> {
        if position.is_empty() {
            return Ok(Decimal::ZERO);
        }
        let Some(point) = price else {
            let asset = data.asset.id;
            self.missing.insert(Missing::Price { asset, date });
            // Report a missing rate of the same day in the same go.
            return self.convert(Decimal::ONE, data.asset.currency, date);
        };
        for event in later {
            if let Event::Split(split) = event {
                position.split(split)?;
            }
        }
        self.convert(position.value(point.price)?, data.asset.currency, date)
    }

    /// Converts to the reporting currency with the latest rate on or before the date.
    fn convert(&mut self, amount: Decimal, from: Currency, date: Date) -> Result<Decimal> {
        if from == self.currency || amount.is_zero() {
            return Ok(amount);
        }
        let Some((_, rate)) = self.rates.range(..=date).next_back() else {
            self.missing.insert(Missing::ExchangeRate { date });
            return Ok(Decimal::ZERO);
        };
        match from {
            Currency::Eur => mul(amount, rate.get()),
            Currency::Usd => div(amount, rate.get()),
        }
    }
}

/// What the units held cost, counted in two ways.
struct Costs {
    /// At their purchase prices.
    purchase: Decimal,
    /// At their start value, or purchase prices if bought during the period: capital of the return.
    capital: Decimal,
}

/// Sums over the holdings, in the reporting currency.
#[derive(Default)]
struct Totals {
    quantity: Decimal,
    purchase_cost: Decimal,
    start_value: Decimal,
    end_value: Decimal,
    buys: Decimal,
    sells: Decimal,
    realised_gain: Decimal,
    fees: Decimal,
    /// Sum over days of the capital of each day.
    capital_days: Decimal,
    /// Day ranges (end excluded) with an open position. Those of different holdings may overlap.
    open_days: Vec<(i64, i64)>,
}

impl Totals {
    /// Counts the days from `from` up to but excluding `to` with this capital.
    fn count_days(&mut self, from: i64, to: i64, capital: Decimal) -> Result<()> {
        if from < to {
            let amount = mul(capital, (to - from).into())?;
            self.capital_days = add(self.capital_days, amount)?;
            self.open_days.push((from, to));
        }
        Ok(())
    }

    fn into_performance(self, currency: Currency, single_asset: bool) -> Result<Performance> {
        let gross_gain = sub(
            add(self.end_value, self.sells)?,
            add(self.start_value, self.buys)?,
        )?;
        let net_gain = sub(gross_gain, self.fees)?;
        let average_invested_capital = match count_distinct_days(self.open_days) {
            0 => None,
            days => Some(div(self.capital_days, days.into())?),
        };
        let return_percent = match average_invested_capital {
            Some(capital) if !capital.is_zero() => {
                Some(div(mul(net_gain, Decimal::ONE_HUNDRED)?, capital)?)
            }
            _ => None,
        };
        let average_unit_cost = if single_asset && !self.quantity.is_zero() {
            Some(div(self.purchase_cost, self.quantity)?)
        } else {
            None
        };
        Ok(Performance {
            currency,
            quantity: single_asset.then_some(self.quantity),
            average_unit_cost,
            start_value: self.start_value,
            market_value: self.end_value,
            buys: self.buys,
            sells: self.sells,
            invested_capital: self.purchase_cost,
            average_invested_capital,
            realised_gain: self.realised_gain,
            unrealised_gain: sub(self.end_value, self.purchase_cost)?,
            fees: self.fees,
            net_gain,
            return_percent,
        })
    }
}

fn gross_amount(transaction: &Transaction) -> Result<Decimal> {
    mul(transaction.quantity.get(), transaction.unit_price.get())
}

/// Days since a fixed day, to count and compare days as integers.
fn day_number(date: Date) -> i64 {
    Date::constant(1970, 1, 1).duration_until(date).as_hours() / 24
}

/// Number of days covered by at least one range.
fn count_distinct_days(mut ranges: Vec<(i64, i64)>) -> i64 {
    ranges.sort_unstable();
    let mut count = 0;
    let mut covered_until = i64::MIN;
    for (from, to) in ranges {
        let from = from.max(covered_until);
        if from < to {
            count += to - from;
            covered_until = to;
        }
    }
    count
}
