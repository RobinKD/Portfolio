//! Commands of the risk analysis.

use std::{cmp::Ordering, collections::BTreeMap};

use portfolio_core::{
    RiskCheck, RiskFinding, RiskGap, RiskSettings, Scope, UnvaluedPart, domain::Sum, risk_period,
};
use serde::{Deserialize, Serialize};
use tauri::{State, command};

use crate::{
    ApiError, Portfolio,
    data::{currency as parse_currency, decimal_text, filled, number, parse},
    evolution::{OldPrice, by_age, is_uncertain},
    overview::{OldRateData, old_rates_data},
};

type Result<T> = std::result::Result<T, ApiError>;

/// What the user chose, as the device remembers it: anything can be in there.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskEntries {
    /// By code of the check, where it is not the default.
    limits: BTreeMap<String, String>,
    off: Vec<String>,
    excluded: Vec<String>,
    /// In the displayed currency.
    monthly_expenses: Option<String>,
}

impl RiskEntries {
    /// The settings, with the default for each entry that cannot be one, and why the first of these
    /// cannot.
    fn read(self) -> (RiskSettings, Option<ApiError>) {
        let mut settings = RiskSettings::default();
        let mut wrong = None;
        for check in RiskCheck::ALL {
            let Some(text) = self.limits.get(check.code()) else {
                continue;
            };
            let limit = number(text, check.code(), Ok);
            let limit = limit.and_then(|limit| {
                let field = check.code();
                let set = settings.set_limit(check, limit);
                set.map_err(|_| ApiError::Invalid { field })
            });
            wrong = wrong.or(limit.err());
        }
        let off = self.off.iter();
        settings.off = off.filter_map(|code| RiskCheck::from_code(code)).collect();
        let excluded = self.excluded.iter();
        settings.excluded = excluded.filter_map(|id| id.parse().ok()).collect();
        match monthly_expenses(self.monthly_expenses) {
            Ok(expenses) => settings.monthly_expenses = expenses,
            Err(error) => wrong = wrong.or(Some(error)),
        }
        (settings, wrong)
    }
}

/// `None` if nothing was entered.
pub fn monthly_expenses(text: Option<String>) -> Result<Option<Sum>> {
    let text = filled(text);
    text.map(|text| number(&text, "monthly_expenses", Sum::new))
        .transpose()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RisksData {
    findings: Vec<FindingData>,
    /// Why something the checks need has no value.
    problems: Vec<ApiError>,
    old: Vec<OldPrice>,
    /// Those the fees are compared with.
    old_opening: Vec<OldPrice>,
    old_rates: Vec<OldRateData>,
    estimated: bool,
    /// A reported split waits for the user, like in the overview.
    uncertain: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FindingData {
    check: &'static str,
    limit: String,
    default_limit: String,
    /// The limit is the least there should be.
    minimum: bool,
    outcome: OutcomeData,
    assets: Vec<String>,
    accounts: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum OutcomeData {
    Off,
    Measured {
        value: String,
        side: &'static str,
        respected: bool,
    },
    Unknown {
        reason: &'static str,
        error: Option<ApiError>,
    },
}

impl From<RiskFinding> for FindingData {
    fn from(finding: RiskFinding) -> Self {
        let check = finding.check;
        Self {
            check: check.code(),
            limit: decimal_text(finding.limit),
            default_limit: decimal_text(check.default_limit()),
            minimum: check.is_minimum(),
            outcome: match finding.outcome {
                None => OutcomeData::Off,
                Some(Ok(measure)) => OutcomeData::Measured {
                    value: decimal_text(measure.value),
                    side: match measure.side {
                        Ordering::Less => "below",
                        Ordering::Equal => "at",
                        Ordering::Greater => "above",
                    },
                    respected: measure.is_respected,
                },
                Some(Err(gap)) => gap.into(),
            },
            assets: finding.assets.iter().map(ToString::to_string).collect(),
            accounts: finding.accounts.iter().map(ToString::to_string).collect(),
        }
    }
}

impl From<RiskGap> for OutcomeData {
    fn from(gap: RiskGap) -> Self {
        let mut found = None;
        let reason = match gap {
            RiskGap::NothingHeld => "nothing_held",
            RiskGap::NothingOwned => "nothing_owned",
            RiskGap::NothingInvested => "nothing_invested",
            RiskGap::AllExcluded => "all_excluded",
            RiskGap::OnlyShorts => "only_shorts",
            RiskGap::NoBalance => "no_balance",
            RiskGap::NoExpenses => "no_expenses",
            RiskGap::Incomplete => "incomplete",
            RiskGap::Failed(error) => {
                found = Some(error.into());
                "failed"
            }
        };
        Self::Unknown {
            reason,
            error: found,
        }
    }
}

/// Compares what the portfolio or an account is made of today with the limits of the user.
#[command(async)]
pub fn risks(
    portfolio: State<'_, Portfolio>,
    account: Option<&str>,
    currency: &str,
    entries: RiskEntries,
) -> Result<RisksData> {
    let currency = parse_currency(currency)?;
    let account = account.map(|id| parse(id, "account")).transpose()?;
    let scope = account.map_or(Scope::Portfolio, Scope::Account);
    let (settings, _) = entries.read();
    let period = risk_period(portfolio.today())?;
    // The largest account is one of all of them.
    let widest = if settings.off.contains(&RiskCheck::LargestAccount) {
        scope
    } else {
        Scope::Portfolio
    };
    let (report, uncertain) = portfolio.with(|store| {
        let report = store.report(period, currency)?;
        Ok::<_, ApiError>((report, is_uncertain(store, widest, period)?))
    })?;
    // The other commands do not wait for the calculation.
    let found = report.risks(scope, &settings);
    let mut problems = Vec::new();
    for UnvaluedPart { error, .. } in found.left_out {
        let error = error.into();
        if !problems.contains(&error) {
            problems.push(error);
        }
    }
    Ok(RisksData {
        findings: found.findings.into_iter().map(FindingData::from).collect(),
        problems,
        old: by_age(found.old_prices),
        old_opening: by_age(found.old_opening_prices),
        old_rates: old_rates_data(&found.old_rates),
        estimated: found.estimated,
        uncertain,
    })
}

/// Refuses what cannot be a limit or an amount, before the device remembers it.
#[command]
pub fn check_risk_entries(entries: RiskEntries) -> Result<()> {
    entries.read().1.map_or(Ok(()), Err)
}
