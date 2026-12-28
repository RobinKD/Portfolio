//! Command of the comparison with an index: the holdings next to the same money put into one asset.

use portfolio_core::{Compared, Error, Performance, Scope, domain::AssetId};
use serde::Serialize;
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, parse},
    evolution::{Old, SeriesData, Visible, by_age, is_uncertain, window},
    overview::{PeriodChoice, first_day, period_of},
};

type Result<T> = std::result::Result<T, ApiError>;

/// The points and the last figures are those of the visible days: without any, of the whole period.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonData {
    #[serde(flatten)]
    series: SeriesData<Values>,
    /// On the last day. `None` if data is missing.
    figures: Option<Figures>,
    /// The error that tells what is missing for them, if anything is.
    failure: Option<ApiError>,
    /// Day of the first price of the index, if the comparison starts after it and not with the period.
    late: Option<String>,
    /// Purchases and sales of the twin at a price of more than a week before.
    old_trades: Option<OldTrades>,
    left_out: LeftOutData,
    /// Nothing was held in the period.
    is_empty: bool,
}

/// What both sides are worth on a day.
#[derive(Debug, Serialize)]
pub struct Values {
    portfolio: String,
    twin: String,
}

#[derive(Debug, Serialize)]
struct Figures {
    /// The holdings compared, which are not always all those of the overview: see `left_out`.
    portfolio: Side,
    twin: Side,
    /// Of the rounded figures, so that it is what the user would find.
    difference: Side,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Side {
    market_value: String,
    net_gain: String,
    /// In percentage points for the difference.
    return_percent: Option<String>,
}

#[derive(Debug, Serialize)]
struct OldTrades {
    count: usize,
    /// The first of them, and the day of its price.
    date: String,
    price: String,
}

#[derive(Debug, Serialize)]
struct LeftOutData {
    short: bool,
    cash: bool,
    items: bool,
    interest: bool,
}

impl From<&Performance> for Side {
    fn from(performance: &Performance) -> Self {
        Self {
            market_value: decimal_text(performance.market_value),
            net_gain: decimal_text(performance.net_gain),
            return_percent: performance.return_percent.map(decimal_text),
        }
    }
}

impl From<Compared> for Values {
    fn from(compared: Compared) -> Self {
        Self {
            portfolio: decimal_text(compared.portfolio.market_value),
            twin: decimal_text(compared.twin.market_value),
        }
    }
}

impl Figures {
    fn new(compared: &Compared) -> Result<Self> {
        let difference = compared.difference()?;
        Ok(Self {
            portfolio: (&compared.portfolio).into(),
            twin: (&compared.twin).into(),
            difference: Side {
                market_value: decimal_text(difference.market_value),
                net_gain: decimal_text(difference.net_gain),
                return_percent: difference.return_percent.map(decimal_text),
            },
        })
    }
}

/// The portfolio, or an account, compared with the asset `index` over a period. The period is the one
/// of the overview, unless the index has no price then.
#[command(async)]
pub fn comparison(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    index: &str,
    period: PeriodChoice,
    visible: Option<Visible>,
    currency: &str,
) -> Result<ComparisonData> {
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let index: AssetId = parse(index, "asset")?;
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    let (input, uncertain) = portfolio.with(|store| {
        let period = period_of(&period, today, first_day(store)?)?;
        let window = window(visible.as_ref(), period)?;
        let input = store.comparison_input(scope, index, period, window, currency)?;
        Ok((input, is_uncertain(store, scope, period)?))
    })?;
    // The other commands do not wait for the calculation.
    let found = input.compute()?;
    let last = found.series.points.last();
    let last = last.and_then(|(_, compared)| compared.as_ref());
    let left_out = found.left_out;
    Ok(ComparisonData {
        figures: last.map(Figures::new).transpose()?,
        failure: (!found.missing.is_empty()).then(|| Error::MissingData(found.missing).into()),
        late: found.late.map(|day| day.to_string()),
        old_trades: found
            .old_trades
            .first_key_value()
            .map(|(date, price)| OldTrades {
                count: found.old_trades.len(),
                date: date.to_string(),
                price: price.to_string(),
            }),
        left_out: LeftOutData {
            short: left_out.short,
            cash: left_out.cash,
            items: left_out.items,
            interest: left_out.interest,
        },
        is_empty: found.is_empty,
        series: SeriesData::new(
            found.series.clone(),
            uncertain,
            by_age(found.series.old_prices.last().cloned().unwrap_or_default()),
            Old::Marked,
            Values::from,
        ),
    })
}
