//! Comparison with an index: what the same money would have become in one asset, bought and sold on
//! the same days.
//!
//! Each holding has a twin, which only has units of the index:
//!
//! - a purchase buys units of the index for the same amount, without its fee, at the close of its day;
//! - a sale sells the same part of the units of the twin as of those held, so the twin never owes any;
//! - what is held when the period starts enters for its value then.
//!
//! The twin is a list of made-up transactions, and the usual calculation gives the results of both
//! sides. So they have the same definition, and even the same capital each day: the returns only
//! differ by what was gained.
//!
//! Units sold short have no twin, so the other side leaves them out too, with their costs. Neither
//! has cash, manual items, nor the interest of an account.

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use jiff::civil::Date;
use rusqlite::Connection;
use rust_decimal::{Decimal, RoundingStrategy};

use crate::{
    Error, Missing, OldRates, Performance, Period, Result, Scope, Series, Store,
    domain::{
        AccountId, Amount, AssetId, CashEntry, Currency, Income, IncomeKind, PricePoint, Quantity,
        Transaction, TransactionKind,
    },
    manual::read_manual,
    math::{add, div, mul, sub},
    performance::{AssetData, Holding, compute, opening_day},
    position::{Event, Position, timeline},
    rates::Rates,
    record::select_id,
    report::{Report, is_old_price, read_asset_data},
    series::sample,
    store::{read_cash, read_dated, read_incomes, read_transactions, require_scope},
};

/// Units of the index for a purchase that cost nothing. The twin must have some, so that its days
/// count like those of the holding, but they are too few to be worth anything.
const CRUMB: Decimal = Decimal::from_parts(1, 0, 0, false, 15);

/// Both sides from the start of the period to one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// The holdings compared. Without units sold short and interest of an account in the period, it
    /// is the performance of the scope.
    pub portfolio: Performance,
    /// The same money in the index. Only its value, net gain and return mean something: what it holds
    /// when the period starts was never bought at a price.
    pub twin: Performance,
}

/// What the holdings did more than the index, or less if below zero. Each figure is the difference of
/// those the user reads, with two decimals, so that they add up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    pub market_value: Decimal,
    pub net_gain: Decimal,
    /// In percentage points.
    pub return_percent: Option<Decimal>,
}

impl Compared {
    pub fn difference(&self) -> Result<Difference> {
        let shown = |value: Decimal| {
            value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        };
        let more = |a: Decimal, b: Decimal| sub(shown(a), shown(b));
        let (portfolio, twin) = (&self.portfolio, &self.twin);
        let returns = portfolio.return_percent.zip(twin.return_percent);
        Ok(Difference {
            market_value: more(portfolio.market_value, twin.market_value)?,
            net_gain: more(portfolio.net_gain, twin.net_gain)?,
            return_percent: returns.map(|(a, b)| more(a, b)).transpose()?,
        })
    }
}

/// What the scope has and neither side counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// Units sold short, or their costs, in the period.
    pub short: bool,
    /// A known balance of an account.
    pub cash: bool,
    /// Manual items that are worth something.
    pub items: bool,
    /// Interest received in the period for the money of an account.
    pub interest: bool,
}

/// The holdings of a scope next to the same money in an index.
#[derive(Debug)]
pub struct Comparison {
    /// Day of the first price of the index, if the comparison only starts after it because the index
    /// is younger than the purchases.
    pub late: Option<Date>,
    pub series: Series<Compared>,
    /// Data missing for the last day.
    pub missing: Vec<Missing>,
    /// Days of the period on which the twin buys or sells at an [old price](is_old_price), with its day.
    pub old_trades: BTreeMap<Date, Date>,
    pub left_out: LeftOut,
    /// Nothing was held in the period.
    pub is_empty: bool,
}

type Transactions = BTreeMap<(AccountId, AssetId), Vec<Transaction>>;

/// Everything a comparison needs. Like [`SeriesInput`](crate::SeriesInput), computing it no longer
/// needs the store.
#[derive(Debug)]
pub struct ComparisonInput {
    /// Up to the end of the period.
    transactions: Transactions,
    /// Without costs of units sold short nor interest of an account.
    incomes: Vec<Income>,
    assets: BTreeMap<AssetId, AssetData>,
    /// Its prices are adjusted for all its splits, and so are the units of the twin: it has no split.
    index: AssetData,
    index_prices: BTreeMap<Date, PricePoint>,
    rates: Rates,
    start: Date,
    late: Option<Date>,
    step: i32,
    days: Vec<Date>,
    currency: Currency,
    left_out: LeftOut,
}

impl Store {
    /// Reads what the comparison of a scope with an index needs, for the days of the window like
    /// [`series_input`](Self::series_input). Without a price of the index in time to compare a single
    /// day, the error is [`Error::MissingData`].
    pub fn comparison_input(
        &self,
        scope: Scope,
        index: AssetId,
        period: Period,
        window: Period,
        currency: Currency,
    ) -> Result<ComparisonInput> {
        let db = self.connection.unchecked_transaction()?;
        require_scope(&db, scope)?;
        let index_asset = select_id(&db, &index.to_string())?;
        let end = period.end();
        let mut transactions = Transactions::new();
        for transaction in read_transactions(&db, scope)? {
            if transaction.date <= end {
                let holding = (transaction.account, transaction.asset);
                transactions.entry(holding).or_default().push(transaction);
            }
        }
        let prices: Vec<PricePoint> = read_dated(&db, index)?;
        let index_prices: BTreeMap<_, _> = prices.into_iter().map(|p| (p.date, p)).collect();
        let first_price = index_prices.keys().next().copied();
        let (start, late) = match first_need(&db, &transactions, period.start())? {
            Some(need) if first_price.is_none_or(|first| first > need) => {
                let start = first_price.and_then(|first| first.tomorrow().ok());
                let start = start.filter(|&start| start <= end).ok_or_else(|| {
                    let date = opening_day(end).max(need);
                    Error::MissingData(vec![Missing::Price { asset: index, date }])
                })?;
                (start, first_price)
            }
            _ => (period.start(), None),
        };
        let (step, days) = sample(Period::new(start, end)?, window);
        let mut assets = BTreeMap::new();
        // Once each, even if several accounts hold it.
        let held: BTreeSet<_> = transactions.keys().map(|&(_, asset)| asset).collect();
        for asset in held {
            assets.insert(asset, read_asset_data(&db, asset, start, &days)?);
        }
        let mut incomes = read_incomes(&db, scope)?;
        let left_out = left_out(&db, scope, &incomes, start, end)?;
        incomes.retain(|income| !income.kind.is_cost() && !is_of_account(income));
        Ok(ComparisonInput {
            index: AssetData {
                asset: index_asset,
                splits: Vec::new(),
                opening_price: latest(&index_prices, opening_day(start)),
                closing_prices: days.iter().map(|&day| latest(&index_prices, day)).collect(),
            },
            transactions,
            incomes,
            assets,
            index_prices,
            rates: Rates::read(&db)?,
            start,
            late,
            step,
            days,
            currency,
            left_out,
        })
    }
}

impl ComparisonInput {
    pub fn compute(self) -> Result<Comparison> {
        let mut twins = Twins::new(&self);
        for ((_, asset), transactions) in &self.transactions {
            if let Some(data) = self.assets.get(asset) {
                twins.follow(data, transactions)?;
            }
        }
        let held = || {
            twins.runs.iter().map(|run| Holding {
                data: run.data,
                transactions: run.trades.clone(),
            })
        };
        let twin = || {
            twins.runs.iter().map(|run| Holding {
                data: &self.index,
                transactions: run.twin.iter().collect(),
            })
        };
        let of = |holdings: Vec<_>, incomes: Vec<&Income>| {
            let (start, rates, currency) = (self.start, &self.rates, self.currency);
            compute(
                &holdings, &incomes, rates, start, &self.days, currency, false,
            )
        };
        let portfolio = of(held().collect(), self.incomes.iter().collect())?;
        let twin_side = of(twin().collect(), Vec::new())?;

        let both = || held().chain(twin()).collect();
        let opening = [opening_day(self.start)];
        let mut old_opening = Report::old_prices(both(), &opening, |data, _| data.opening_price)?;
        let old_prices = Report::old_prices(both(), &self.days, |data, index| {
            *data.closing_prices.get(index)?
        })?;
        let mut old_rates = twins.old_rates;
        old_rates.extend(portfolio.old_rates.into_iter().chain(twin_side.old_rates));
        let mut missing = twins.missing;
        missing.extend(portfolio.missing.into_iter().chain(twin_side.missing));

        // From the first purchase that the twin could not copy, nothing is known of it.
        let is_known = |day: Date| twins.unknown_from.is_none_or(|from| day < from);
        let sides = portfolio
            .performances
            .into_iter()
            .zip(twin_side.performances);
        let points = self
            .days
            .iter()
            .zip(sides)
            .map(|(&day, (portfolio, twin))| {
                let compared = portfolio.zip(twin).filter(|_| is_known(day));
                (
                    day,
                    compared.map(|(portfolio, twin)| Compared { portfolio, twin }),
                )
            });
        Ok(Comparison {
            late: self.late,
            series: Series {
                step: self.step,
                points: points.collect(),
                old_rates,
                old_prices,
                old_opening: old_opening.pop().unwrap_or_default(),
            },
            missing: missing.into_iter().collect(),
            old_trades: twins.old_trades,
            left_out: LeftOut {
                short: self.left_out.short || twins.has_short,
                ..self.left_out
            },
            is_empty: twins.runs.is_empty(),
        })
    }
}

/// Units of one asset held in one account, without any sold short in between, and their twin.
struct Run<'a> {
    data: &'a AssetData,
    trades: Vec<&'a Transaction>,
    twin: Vec<Transaction>,
    /// Units of the index the twin has.
    units: Decimal,
}

impl<'a> Run<'a> {
    const fn new(data: &'a AssetData) -> Self {
        Self {
            data,
            trades: Vec::new(),
            twin: Vec::new(),
            units: Decimal::ZERO,
        }
    }
}

/// Builds the twins, one holding after the other.
struct Twins<'a> {
    input: &'a ComparisonInput,
    runs: Vec<Run<'a>>,
    old_trades: BTreeMap<Date, Date>,
    old_rates: OldRates,
    missing: BTreeSet<Missing>,
    /// First day with a transaction that lacks data.
    unknown_from: Option<Date>,
    has_short: bool,
}

impl<'a> Twins<'a> {
    const fn new(input: &'a ComparisonInput) -> Self {
        Self {
            input,
            runs: Vec::new(),
            old_trades: BTreeMap::new(),
            old_rates: OldRates::new(),
            missing: BTreeSet::new(),
            unknown_from: None,
            has_short: false,
        }
    }

    fn follow(&mut self, data: &'a AssetData, transactions: &'a [Transaction]) -> Result<()> {
        let events = timeline(transactions, &data.splits);
        let first = events.partition_point(|event| event.date() < self.input.start);
        let (before, during) = events.split_at(first);
        let mut run = Run::new(data);
        let mut position = Position::EMPTY;
        for &event in before {
            position.apply(event, Decimal::ZERO)?;
            match event {
                Event::Trade(trade) if is_short(trade) => run.trades.clear(),
                Event::Trade(trade) => run.trades.push(trade),
                Event::Split(_) => {}
            }
        }
        self.has_short |= position.is_short();
        if position.is_empty() || position.is_short() {
            run.trades.clear();
        } else {
            self.enter(&mut run, position)?;
        }
        for &event in during {
            // The units of the twin leave it like a cost leaves the position.
            let units = position.apply(event, run.units)?;
            match event {
                Event::Split(_) => {}
                Event::Trade(trade) if is_short(trade) => {
                    self.has_short = true;
                    self.end_run(mem::replace(&mut run, Run::new(data)));
                }
                Event::Trade(trade) => {
                    if trade.kind == TransactionKind::Buy {
                        let amount = mul(trade.quantity.get(), trade.unit_price.get())?;
                        self.buy(&mut run, trade, trade.date, (amount, trade.price_currency))?;
                    } else {
                        self.sell(&mut run, trade, units)?;
                    }
                    run.trades.push(trade);
                }
            }
        }
        self.end_run(run);
        Ok(())
    }

    fn end_run(&mut self, run: Run<'a>) {
        if !run.trades.is_empty() {
            self.runs.push(run);
        }
    }

    /// Buys units for the value of those held when the period starts.
    fn enter(&mut self, run: &mut Run<'a>, position: Position) -> Result<()> {
        // The calculation of the holding itself tells about its missing price.
        if let Some(price) = run.data.opening_price
            && let Some(&last) = run.trades.last()
        {
            let day = opening_day(self.input.start);
            let value = run.data.value(position, price, day)?;
            self.buy(run, last, day, (value, run.data.asset.currency))?;
        }
        Ok(())
    }

    /// Buys units for this amount. `like` gives the rest of the transaction.
    fn buy(
        &mut self,
        run: &mut Run<'a>,
        like: &Transaction,
        date: Date,
        (amount, currency): (Decimal, Currency),
    ) -> Result<()> {
        let index = &self.input.index.asset;
        let mut old = OldRates::new();
        let rates = &self.input.rates;
        let converted = rates.convert_noting(amount, currency, index.currency, date, &mut old)?;
        // What is told about the data concerns the figures of the last day, which can be earlier.
        let is_visible = self.input.days.last().is_some_and(|&last| date <= last);
        if is_visible {
            self.old_rates.append(&mut old);
        }
        // Nothing can be bought at a price of zero.
        let price = latest(&self.input.index_prices, date).filter(|p| !p.price.get().is_zero());
        let asset = index.id;
        let (Some(converted), Some(price)) = (converted, price) else {
            if is_visible {
                let rate = converted
                    .is_none()
                    .then_some(Missing::ExchangeRate { date });
                let price = price.is_none().then_some(Missing::Price { asset, date });
                self.missing.extend(rate.into_iter().chain(price));
            }
            self.unknown_from = Some(self.unknown_from.map_or(date, |day| day.min(date)));
            return Ok(());
        };
        self.note_old(price, date);
        let units = div(converted, price.price.get())?;
        let units = if units.is_zero() { CRUMB } else { units };
        run.units = add(run.units, units)?;
        run.twin.push(Transaction {
            asset,
            kind: TransactionKind::Buy,
            date,
            quantity: Quantity::new(units)?,
            unit_price: Amount::new(div(amount, units)?)?,
            price_currency: currency,
            fee: Amount::new(Decimal::ZERO)?,
            ..like.clone()
        });
        Ok(())
    }

    fn sell(&mut self, run: &mut Run<'a>, trade: &Transaction, units: Decimal) -> Result<()> {
        // Without units, their purchase lacked data. A part of a crumb can be nothing.
        let price = latest(&self.input.index_prices, trade.date);
        let Some(price) = price.filter(|_| !units.is_zero()) else {
            return Ok(());
        };
        self.note_old(price, trade.date);
        run.units = sub(run.units, units)?;
        let index = &self.input.index.asset;
        run.twin.push(Transaction {
            asset: index.id,
            quantity: Quantity::new(units)?,
            unit_price: price.price,
            price_currency: index.currency,
            fee: Amount::new(Decimal::ZERO)?,
            ..trade.clone()
        });
        Ok(())
    }

    /// The prices that the period starts with are told on their own.
    fn note_old(&mut self, price: PricePoint, day: Date) {
        if day >= self.input.start && is_old_price(price.date, day) {
            self.old_trades.insert(day, price.date);
        }
    }
}

const fn is_short(trade: &Transaction) -> bool {
    matches!(
        trade.kind,
        TransactionKind::ShortSell | TransactionKind::BuyBack
    )
}

/// Whether it is interest for the money of an account, and not paid by an asset.
const fn is_of_account(income: &Income) -> bool {
    matches!(income.kind, IncomeKind::Interest(None))
}

fn latest(prices: &BTreeMap<Date, PricePoint>, day: Date) -> Option<PricePoint> {
    prices.range(..=day).next_back().map(|(_, point)| *point)
}

/// What the scope has besides units held. Those sold short are added later.
fn left_out(
    db: &Connection,
    scope: Scope,
    incomes: &[Income],
    start: Date,
    end: Date,
) -> Result<LeftOut> {
    let cash = read_cash(db, scope)?;
    let items = match scope {
        Scope::Portfolio => read_manual(db)?,
        _ => Vec::new(),
    };
    let mut values = items.iter().filter_map(|item| item.value_on(end));
    let any = |is_left_out: fn(&Income) -> bool| {
        let mut incomes = incomes.iter();
        incomes.any(|income| (start..=end).contains(&income.date) && is_left_out(income))
    };
    Ok(LeftOut {
        short: any(|income| income.kind.is_cost()),
        cash: cash
            .iter()
            .any(|e: &CashEntry| e.is_balance() && e.date <= end),
        items: values.any(|value| !value.amount.get().is_zero()),
        interest: any(is_of_account),
    })
}

/// The first day on which a twin needs a price of the index.
fn first_need(db: &Connection, all: &Transactions, start: Date) -> Result<Option<Date>> {
    let mut first = None;
    for (&(_, asset), transactions) in all {
        let splits = read_dated(db, asset)?;
        let events = timeline(transactions, &splits);
        let (before, during) = events.split_at(events.partition_point(|e| e.date() < start));
        let mut position = Position::EMPTY;
        for &event in before {
            position.apply(event, Decimal::ZERO)?;
        }
        let is_held = !position.is_empty() && !position.is_short();
        let mut purchases = during.iter().filter(
            |event| matches!(event, Event::Trade(trade) if trade.kind == TransactionKind::Buy),
        );
        let need = if is_held {
            Some(opening_day(start))
        } else {
            purchases.next().map(Event::date)
        };
        first = first.into_iter().chain(need).min();
    }
    Ok(first)
}
