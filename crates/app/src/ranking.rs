//! Command of the best and worst assets of a period.

use portfolio_core::{RankedAsset, Ranking, RankingOrder, Scope, Unranked};
use serde::Serialize;
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, parse},
    evolution::{OldPrice, by_age, is_uncertain},
    overview::{OldRateData, PeriodChoice, first_day, old_rates_data, period_of},
};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankingData {
    start: String,
    end: String,
    by_gain: EndsData,
    by_return: EndsData,
    /// With a net gain, but no capital to compare it with.
    without_return: Vec<RankedData>,
    /// The net gain is not known with any.
    left_out: Vec<UnrankedData>,
    /// Number of assets with a net gain, and their sum.
    count: usize,
    assets_gain: Option<String>,
    /// Of the accounts themselves.
    interest: Option<String>,
    /// The one of the overview.
    net_gain: Option<String>,
    /// A reported split waits for the user, like in the overview.
    uncertain: bool,
    old: Vec<OldPrice>,
    old_opening: Vec<OldPrice>,
    old_rates: Vec<OldRateData>,
}

#[derive(Debug, Serialize)]
struct EndsData {
    /// From the best.
    best: Vec<RankedData>,
    /// From the worst.
    worst: Vec<RankedData>,
    /// Assets between both.
    others: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RankedData {
    asset: String,
    short: bool,
    net_gain: String,
    return_percent: Option<String>,
}

#[derive(Debug, Serialize)]
struct UnrankedData {
    /// `None` for the interest of the accounts.
    asset: Option<String>,
    error: ApiError,
}

impl From<&RankedAsset> for RankedData {
    fn from(ranked: &RankedAsset) -> Self {
        Self {
            asset: ranked.asset.to_string(),
            short: ranked.short,
            net_gain: decimal_text(ranked.performance.net_gain),
            return_percent: ranked.performance.return_percent.map(decimal_text),
        }
    }
}

impl From<Unranked> for UnrankedData {
    fn from(unranked: Unranked) -> Self {
        Self {
            asset: unranked.asset.map(|asset| asset.to_string()),
            error: unranked.error.into(),
        }
    }
}

impl EndsData {
    fn new(ranking: &Ranking, order: RankingOrder) -> Self {
        let ends = ranking.ends(order);
        let others = ends.others.iter();
        Self {
            best: ends.best.into_iter().map(Into::into).collect(),
            worst: ends.worst.into_iter().map(Into::into).collect(),
            others: others.map(|other| other.asset.to_string()).collect(),
        }
    }
}

/// The best and worst assets of the portfolio or of an account over a period, which is the one of the
/// overview.
#[command(async)]
pub fn ranking(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    period: PeriodChoice,
    currency: &str,
) -> Result<RankingData> {
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    let (period, report, uncertain) = portfolio.with(|store| {
        let period = period_of(&period, today, first_day(store)?)?;
        let uncertain = is_uncertain(store, scope, period)?;
        Ok::<_, ApiError>((period, store.report(period, currency)?, uncertain))
    })?;
    // The other commands do not wait for the calculation.
    let found = report.ranking(scope)?;
    let without_return = found.assets.iter();
    let without_return = without_return.filter(|asset| asset.performance.return_percent.is_none());
    Ok(RankingData {
        start: period.start().to_string(),
        end: period.end().to_string(),
        by_gain: EndsData::new(&found, RankingOrder::NetGain),
        by_return: EndsData::new(&found, RankingOrder::Return),
        without_return: without_return.map(Into::into).collect(),
        count: found.assets.len(),
        assets_gain: found.assets_gain.map(decimal_text),
        interest: found.interest.map(decimal_text),
        net_gain: found.net_gain.map(decimal_text),
        uncertain,
        old: by_age(found.old_prices),
        old_opening: by_age(found.old_opening),
        old_rates: old_rates_data(&found.old_rates),
        left_out: found.left_out.into_iter().map(Into::into).collect(),
    })
}
