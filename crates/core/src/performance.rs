//! Performance of holdings over a period, in one reporting currency.

use std::{collections::BTreeSet, ops::Range};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::{
    Error, Missing, Result,
    domain::{Asset, Currency, Income, PricePoint, Split, Transaction, TransactionKind},
    math::{add, div, mul, sub},
    position::{Event, Position, timeline},
    rates::{OldRates, Rates},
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
/// So `realised_gain + unrealised_gain - fees + income == net_gain` holds (up to the last decimal)
/// only if nothing was held when the period starts, for instance if it covers the whole history. Otherwise,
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
/// - days without any open position do not count;
/// - what was received does not change the capital, and its day does not count for itself: income
///   without any open position counts in the net gain, but has no return.
///
/// For a group, the capital of a day is the sum over its holdings, and a day counts once if any
/// holding is open.
///
/// # Units sold short
///
/// They are owed, so what counts is what they gained: the amount they were sold for minus what it
/// costs to buy them back. It is their market value, their start value and their unrealised gain.
/// The amount sold short takes the place of the purchase cost everywhere else: it is the capital of
/// the return, from what it cost to buy the units back when the period starts if they were already
/// owed. It is never part of the invested capital: see [`Short`].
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
    /// Purchases of the period, without fees nor those that buy units back.
    pub buys: Decimal,
    /// Sales of the period, without fees nor short sales.
    pub sells: Decimal,
    /// Weighted average purchase cost of the units held at the end, without fees and including
    /// purchases before the period.
    pub invested_capital: Decimal,
    /// Average capital over the days with an open position, starting from the start value; `None`
    /// without such a day. Only explains `return_percent`: not the average of `invested_capital`.
    pub average_invested_capital: Option<Decimal>,
    /// Sales of the period minus the purchase cost of the units sold, and what the units bought back
    /// were sold for minus these purchases.
    pub realised_gain: Decimal,
    /// Market value minus invested capital.
    pub unrealised_gain: Decimal,
    /// Fees of the period's purchases and sales, short ones included.
    pub fees: Decimal,
    /// Dividends and interest received in the period, after the tax withheld.
    pub income: Decimal,
    /// Tax withheld from them. The net gain does not count it: it was never received.
    pub income_tax: Decimal,
    /// Market value - start value - purchases + sales - fees + income, with the realised gain and
    /// the costs of what is sold short.
    pub net_gain: Decimal,
    /// Return on average invested capital, in percent; `None` if no capital was invested.
    pub return_percent: Option<Decimal>,
    pub short: Short,
}

/// Units sold short. All zero without any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Short {
    /// Units owed at the end, as counted on that day; `None` for a group of different assets.
    pub quantity: Option<Decimal>,
    /// Weighted average sale price of the units owed at the end, without fees. `None` like
    /// [`average_unit_cost`](Performance::average_unit_cost).
    pub average_price: Option<Decimal>,
    /// Amount sold short: what the units owed at the end were sold for, at their weighted average
    /// price and without fees, including sales before the period.
    pub sold: Decimal,
    /// What it costs to buy them back at the close of the last day, without fees.
    pub buy_back_cost: Decimal,
    /// Realised gain of the period on the units bought back.
    pub realised_gain: Decimal,
    /// Fees paid to borrow units and dividends paid to their lender in the period.
    pub costs: Decimal,
}

impl Performance {
    /// Return since the purchase or the short sale, whatever the period: the unrealised gain divided
    /// by the invested capital and the amount sold short, in percent. Like both, it leaves out fees,
    /// sales and income. `None` without capital, or if the number is too large.
    #[must_use]
    pub fn unrealised_percent(&self) -> Option<Decimal> {
        let gain = self.unrealised_gain.checked_mul(Decimal::ONE_HUNDRED)?;
        gain.checked_div(self.committed_capital()?)
    }

    /// What the unrealised gain is compared with: the invested capital and the amount sold short.
    /// `None` if it is too large.
    pub(crate) fn committed_capital(&self) -> Option<Decimal> {
        self.invested_capital.checked_add(self.short.sold)
    }
}

/// Day whose closing value is the start value.
pub(crate) fn opening_day(start: Date) -> Date {
    // Nothing can be held before the first representable day, so its valuation is never used.
    start.yesterday().unwrap_or(start)
}

/// An asset with the market data its valuations need.
#[derive(Debug)]
pub(crate) struct AssetData {
    pub(crate) asset: Asset,
    pub(crate) splits: Vec<Split>,
    /// Latest price on or before [`opening_day`].
    pub(crate) opening_price: Option<PricePoint>,
    /// Latest price on or before each end of the calculation.
    pub(crate) closing_prices: Vec<Option<PricePoint>>,
}

impl AssetData {
    /// Value of the units held or owed on a day, in the currency of the asset. Prices are adjusted
    /// for all splits, so the units are too, with the later splits.
    pub(crate) fn value(
        &self,
        mut position: Position,
        point: PricePoint,
        date: Date,
    ) -> Result<Decimal> {
        for split in self.splits.iter().filter(|split| split.date > date) {
            position.split(split)?;
        }
        position.value(point.price)
    }
}

/// One holding: an asset and its transactions in one account.
#[derive(Debug)]
pub(crate) struct Holding<'a> {
    pub(crate) data: &'a AssetData,
    pub(crate) transactions: Vec<&'a Transaction>,
}

/// Performances of periods that start on the same day.
pub(crate) struct Computed {
    /// One for each end. `None` if data it needs is missing.
    pub(crate) performances: Vec<Option<Performance>>,
    /// Data missing for the last end.
    pub(crate) missing: BTreeSet<Missing>,
    /// Old exchange rates used for the last end.
    pub(crate) old_rates: OldRates,
}

/// Computes the performance of a group of holdings, with the income of this group, from `start` to
/// each of the `ends`, which are sorted, in one pass over the events. `single_asset` tells whether adding up the quantities of the
/// holdings makes sense.
///
/// Decimal additions round, so their order matters: each end adds up exactly what it would alone.
pub(crate) fn compute(
    holdings: &[Holding<'_>],
    incomes: &[&Income],
    rates: &Rates,
    start: Date,
    ends: &[Date],
    currency: Currency,
    single_asset: bool,
) -> Result<Computed> {
    let mut calculation = Calculation {
        start,
        ends,
        currency,
        single_asset,
        rates,
        missing: BTreeSet::new(),
        old_rates: OldRates::new(),
        open_days: Vec::new(),
        totals: vec![Totals::default(); ends.len()],
    };
    for holding in holdings {
        calculation.add_holding(holding)?;
    }
    for income in incomes {
        calculation.add_income(income)?;
    }
    let open_days = merge(calculation.open_days);
    let performance = |(totals, &end): (Totals, &Date)| {
        if totals.incomplete {
            return Ok(None);
        }
        let days = count_days_until(&open_days, day_number(end) + 1);
        let performance = totals.into_performance(days, currency, single_asset);
        performance.map(Some)
    };
    let performances = calculation.totals.into_iter().zip(ends).map(performance);
    Ok(Computed {
        performances: performances.collect::<Result<_>>()?,
        missing: calculation.missing,
        old_rates: calculation.old_rates,
    })
}

struct Calculation<'a> {
    start: Date,
    ends: &'a [Date],
    currency: Currency,
    single_asset: bool,
    rates: &'a Rates,
    /// Data the last end needs and that was not found so far. A placeholder stands in for it, and
    /// the totals that include one are incomplete.
    missing: BTreeSet<Missing>,
    /// Old exchange rates the last end uses.
    old_rates: OldRates,
    /// Day ranges (end excluded) with an open position. Those of different holdings may overlap.
    open_days: Vec<(i64, i64)>,
    /// One for each end.
    totals: Vec<Totals>,
}

impl Calculation<'_> {
    fn add_holding(&mut self, holding: &Holding<'_>) -> Result<()> {
        let data = holding.data;
        let events = timeline(holding.transactions.iter().copied(), &data.splits);
        let first = events.partition_point(|event| event.date() < self.start);
        let (before, during) = events.split_at(first);

        let every_end = 0..self.ends.len();
        let (position, purchase) = self.open_position(before, every_end.clone())?;
        let opening_day = opening_day(self.start);
        let price = data.opening_price;
        let worth = self.value(position, data, price, opening_day, every_end)?;
        let start_value = if position.is_short() {
            sub(purchase, worth)?
        } else {
            worth
        };
        for totals in &mut self.totals {
            totals.start_value = add(totals.start_value, start_value)?;
        }

        let mut state = State {
            position,
            purchase,
            capital: worth,
            uncounted: day_number(self.start),
        };
        let mut next_end = 0;
        for day in during.chunk_by(|a, b| a.date() == b.date()) {
            let Some(date) = day.first().map(Event::date) else {
                continue;
            };
            next_end = self.close_ends(&state, data, next_end, |end| end < date)?;
            if next_end == self.ends.len() {
                return Ok(());
            }
            self.run_day(&mut state, day, date, next_end)?;
        }
        self.close_ends(&state, data, next_end, |_| true)?;
        Ok(())
    }

    /// Counts what was received for the ends from its day on.
    fn add_income(&mut self, income: &Income) -> Result<()> {
        if income.date < self.start {
            return Ok(());
        }
        let first_end = self.ends.partition_point(|&end| end < income.date);
        let ends = first_end..self.ends.len();
        if ends.is_empty() {
            return Ok(());
        }
        let (payment, currency) = (income.payment, income.currency);
        let net = self.convert(payment.net()?, currency, income.date, ends.clone())?;
        if income.kind.is_cost() {
            for totals in self.totals.iter_mut().skip(first_end) {
                totals.short_costs = add(totals.short_costs, net)?;
            }
            return Ok(());
        }
        let tax = self.convert(payment.tax().get(), currency, income.date, ends)?;
        for totals in self.totals.iter_mut().skip(first_end) {
            totals.income = add(totals.income, net)?;
            totals.income_tax = add(totals.income_tax, tax)?;
        }
        Ok(())
    }

    /// Applies the events of one day, which count for the ends from `first_end` on.
    fn run_day(
        &mut self,
        state: &mut State,
        day: &[Event<'_>],
        date: Date,
        first_end: usize,
    ) -> Result<()> {
        let ends = first_end..self.ends.len();
        let today = day_number(date);
        self.count_days(state, today, ends.clone())?;
        // What leaves the capital on this day only does so on the next one.
        let mut capital_of_day = state.capital;
        let mut is_open = !state.position.is_empty();
        for &event in day {
            // Both costs lose the share of the units that leave: only the second change is kept.
            let mut same_position = state.position;
            let capital = same_position.apply(event, state.capital)?;
            let cost = state.position.apply(event, state.purchase)?;
            let Event::Trade(trade) = event else {
                continue;
            };
            let (amount, fee) = self.convert_transaction(trade, ends.clone())?;
            if trade.kind.opens() {
                state.purchase = add(state.purchase, amount)?;
                state.capital = add(state.capital, amount)?;
                capital_of_day = add(capital_of_day, amount)?;
                is_open = true;
            } else {
                state.purchase = sub(state.purchase, cost)?;
                state.capital = sub(state.capital, capital)?;
            }
            for totals in self.totals.iter_mut().skip(first_end) {
                totals.count(trade.kind, amount, cost)?;
                totals.fees = add(totals.fees, fee)?;
            }
        }
        if is_open {
            self.count_capital(capital_of_day, (today, today + 1), ends)?;
        }
        state.uncounted = today + 1;
        Ok(())
    }

    /// Adds what is held on the ends from `next_end` on, as long as they are `reached`. Returns the
    /// first one that is not.
    fn close_ends(
        &mut self,
        state: &State,
        data: &AssetData,
        mut next_end: usize,
        reached: impl Fn(Date) -> bool,
    ) -> Result<usize> {
        while let Some(&end) = self.ends.get(next_end).filter(|end| reached(**end)) {
            let only = next_end..next_end + 1;
            self.count_days(&mut state.clone(), day_number(end) + 1, only.clone())?;
            let price = data.closing_prices.get(next_end).copied().flatten();
            let value = self.value(state.position, data, price, end, only)?;
            let quantity = if self.single_asset {
                state.position.quantity()?
            } else {
                Decimal::ZERO
            };
            if let Some(totals) = self.totals.get_mut(next_end) {
                if state.position.is_short() {
                    totals.end_value = add(totals.end_value, sub(state.purchase, value)?)?;
                    totals.sold_short = add(totals.sold_short, state.purchase)?;
                    totals.buy_back_cost = add(totals.buy_back_cost, value)?;
                    totals.short_quantity = add(totals.short_quantity, quantity)?;
                } else {
                    totals.end_value = add(totals.end_value, value)?;
                    totals.purchase_cost = add(totals.purchase_cost, state.purchase)?;
                    totals.quantity = add(totals.quantity, quantity)?;
                }
            }
            next_end += 1;
        }
        Ok(next_end)
    }

    /// Counts the days not counted yet, up to but excluding `until`, with the current capital.
    fn count_days(&mut self, state: &mut State, until: i64, ends: Range<usize>) -> Result<()> {
        let from = state.uncounted;
        state.uncounted = until.max(from);
        if state.position.is_empty() || until <= from {
            return Ok(());
        }
        self.count_capital(state.capital, (from, until), ends)
    }

    /// Counts the same capital for each day from the first to the second, excluded.
    fn count_capital(
        &mut self,
        capital: Decimal,
        (from, until): (i64, i64),
        ends: Range<usize>,
    ) -> Result<()> {
        let amount = mul(capital, (until - from).into())?;
        for totals in self.totals.iter_mut().take(ends.end).skip(ends.start) {
            totals.capital_days = add(totals.capital_days, amount)?;
        }
        // The days of an earlier end are part of those counted for the last one.
        if ends.end == self.ends.len() {
            self.open_days.push((from, until));
        }
        Ok(())
    }

    /// The amount without fee, and the fee.
    fn convert_transaction(
        &mut self,
        transaction: &Transaction,
        ends: Range<usize>,
    ) -> Result<(Decimal, Decimal)> {
        let (fee, currency) = (transaction.fee.get(), transaction.fee_currency);
        let fee = self.convert(fee, currency, transaction.date, ends.clone())?;
        Ok((self.convert_amount(transaction, ends)?, fee))
    }

    /// The amount without fee. One in the reporting currency is used exactly as it was entered.
    fn convert_amount(&mut self, transaction: &Transaction, ends: Range<usize>) -> Result<Decimal> {
        let (quantity, price) = (transaction.quantity.get(), transaction.unit_price.get());
        let amount = mul(quantity, price)?;
        self.convert(amount, transaction.price_currency, transaction.date, ends)
    }

    /// The units held or owed after the events before the period, and their weighted average cost.
    fn open_position(
        &mut self,
        events: &[Event<'_>],
        ends: Range<usize>,
    ) -> Result<(Position, Decimal)> {
        held_at_cost(events, |trade| self.convert_amount(trade, ends.clone()))
    }

    /// Value of the units held or owed on a day, in the reporting currency.
    fn value(
        &mut self,
        position: Position,
        data: &AssetData,
        price: Option<PricePoint>,
        date: Date,
        ends: Range<usize>,
    ) -> Result<Decimal> {
        if position.is_empty() {
            return Ok(Decimal::ZERO);
        }
        let Some(point) = price else {
            let asset = data.asset.id;
            self.miss(Missing::Price { asset, date }, ends.clone());
            // Report a missing rate of the same day in the same go.
            return self.convert(Decimal::ONE, data.asset.currency, date, ends);
        };
        let value = data.value(position, point, date)?;
        self.convert(value, data.asset.currency, date, ends)
    }

    /// Converts to the reporting currency with the latest rate on or before the date.
    fn convert(
        &mut self,
        amount: Decimal,
        from: Currency,
        date: Date,
        ends: Range<usize>,
    ) -> Result<Decimal> {
        let mut old = OldRates::new();
        let (rates, currency) = (self.rates, self.currency);
        let converted = rates.convert_noting(amount, from, currency, date, &mut old)?;
        if ends.end == self.ends.len() {
            self.old_rates.append(&mut old);
        }
        if converted.is_none() {
            self.miss(Missing::ExchangeRate { date }, ends);
        }
        Ok(converted.unwrap_or_default())
    }

    /// Notes data these ends need.
    fn miss(&mut self, missing: Missing, ends: Range<usize>) {
        if ends.end == self.ends.len() {
            self.missing.insert(missing);
        }
        for totals in self.totals.iter_mut().take(ends.end).skip(ends.start) {
            totals.incomplete = true;
        }
    }
}

/// The units held or owed after these events, and their weighted average cost or the amount they
/// were sold for. `amount_of` gives the amount of a purchase or short sale without its fee.
pub(crate) fn held_at_cost(
    events: &[Event<'_>],
    mut amount_of: impl FnMut(&Transaction) -> Result<Decimal>,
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
        if let Event::Trade(trade) = event
            && trade.kind.opens()
        {
            cost = add(cost, amount_of(trade)?)?;
        }
    }
    Ok((position, cost))
}

/// A holding at one moment of the calculation.
#[derive(Clone)]
struct State {
    position: Position,
    /// What the units held cost at their purchase prices, or those owed were sold for.
    purchase: Decimal,
    /// The same with their value when the period starts, for the units from before it: capital of the
    /// return.
    capital: Decimal,
    /// First day whose capital is not counted yet.
    uncounted: i64,
}

/// Sums over the holdings, in the reporting currency.
#[derive(Clone, Default)]
struct Totals {
    quantity: Decimal,
    purchase_cost: Decimal,
    start_value: Decimal,
    end_value: Decimal,
    buys: Decimal,
    sells: Decimal,
    realised_gain: Decimal,
    fees: Decimal,
    income: Decimal,
    income_tax: Decimal,
    short_quantity: Decimal,
    sold_short: Decimal,
    buy_back_cost: Decimal,
    /// Part of the realised gain.
    short_gain: Decimal,
    short_costs: Decimal,
    /// Sum over days of the capital of each day.
    capital_days: Decimal,
    /// Whether data was missing.
    incomplete: bool,
}

impl Totals {
    /// Counts a transaction of the period. `cost` is the one of the units it takes away.
    fn count(&mut self, kind: TransactionKind, amount: Decimal, cost: Decimal) -> Result<()> {
        match kind {
            TransactionKind::Buy => self.buys = add(self.buys, amount)?,
            TransactionKind::Sell => {
                self.sells = add(self.sells, amount)?;
                self.realised_gain = add(self.realised_gain, sub(amount, cost)?)?;
            }
            TransactionKind::ShortSell => {}
            TransactionKind::BuyBack => {
                let gain = sub(cost, amount)?;
                self.short_gain = add(self.short_gain, gain)?;
                self.realised_gain = add(self.realised_gain, gain)?;
            }
        }
        Ok(())
    }

    fn into_performance(
        self,
        open_days: i64,
        currency: Currency,
        single_asset: bool,
    ) -> Result<Performance> {
        let gross_gain = sub(
            add(self.end_value, self.sells)?,
            add(self.start_value, self.buys)?,
        )?;
        // The value of what is sold short only has the gain of the units still owed.
        let gross_gain = add(gross_gain, self.short_gain)?;
        let net_gain = add(sub(gross_gain, self.fees)?, self.income)?;
        let net_gain = sub(net_gain, self.short_costs)?;
        let average_invested_capital = match open_days {
            0 => None,
            days => Some(div(self.capital_days, days.into())?),
        };
        let return_percent = match average_invested_capital {
            Some(capital) if !capital.is_zero() => {
                Some(div(mul(net_gain, Decimal::ONE_HUNDRED)?, capital)?)
            }
            _ => None,
        };
        let average = |amount: Decimal, quantity: Decimal| {
            let is_known = single_asset && !quantity.is_zero();
            is_known.then(|| div(amount, quantity)).transpose()
        };
        Ok(Performance {
            currency,
            quantity: single_asset.then_some(self.quantity),
            average_unit_cost: average(self.purchase_cost, self.quantity)?,
            start_value: self.start_value,
            market_value: self.end_value,
            buys: self.buys,
            sells: self.sells,
            invested_capital: self.purchase_cost,
            average_invested_capital,
            realised_gain: self.realised_gain,
            unrealised_gain: sub(self.end_value, self.purchase_cost)?,
            short: Short {
                quantity: single_asset.then_some(self.short_quantity),
                average_price: average(self.sold_short, self.short_quantity)?,
                sold: self.sold_short,
                buy_back_cost: self.buy_back_cost,
                realised_gain: self.short_gain,
                costs: self.short_costs,
            },
            fees: self.fees,
            income: self.income,
            income_tax: self.income_tax,
            net_gain,
            return_percent,
        })
    }
}

/// Days since a fixed day, to count and compare days as integers.
fn day_number(date: Date) -> i64 {
    Date::constant(1970, 1, 1).duration_until(date).as_hours() / 24
}

/// The same days as sorted ranges that do not overlap.
fn merge(mut ranges: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    ranges.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (from, to) in ranges {
        match merged.last_mut() {
            Some((_, until)) if from <= *until => *until = to.max(*until),
            _ => merged.push((from, to)),
        }
    }
    merged
}

/// Number of days of these ranges before `until`.
fn count_days_until(ranges: &[(i64, i64)], until: i64) -> i64 {
    let days = ranges.iter().map(|&(from, to)| to.min(until) - from);
    days.filter(|&days| days > 0).sum()
}
