//! Commands for alerts. `portfolio-core` decides which fire.

use jiff::civil::Date;
use portfolio_core::{
    AlertStatus, Fired, Reading, Scope, Store, Unchecked,
    domain::{
        Alert, AlertRule, AssetId, Percent, PriceThreshold, Side, Sum, Transaction, TransactionKind,
    },
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State, command};

use crate::{
    ApiError, Language, Portfolio,
    background::{self, Scheduler},
    commands::was_added,
    data::{currency as parse_currency, date as parse_date, decimal_text, filled, number, parse},
};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize, Deserialize)]
pub struct RuleData {
    kind: String,
    side: String,
    /// `None` for the value of the portfolio.
    asset: Option<String>,
    /// A price, a percentage above zero or a value.
    threshold: String,
    /// `None` for a percentage.
    currency: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AlertData {
    id: String,
    #[serde(flatten)]
    rule: RuleData,
    paused: bool,
    note: Option<String>,
}

impl RuleData {
    /// As the user enters it today.
    fn read(self, store: &Store, today: Date) -> Result<AlertRule> {
        let invalid = |field| ApiError::Invalid { field };
        let side = Side::from_code(&self.side).ok_or(invalid("condition"))?;
        let asset = || -> Result<AssetId> {
            let asset = self.asset.as_deref().ok_or(invalid("asset"))?;
            parse(asset, "asset")
        };
        let currency = || parse_currency(self.currency.as_deref().unwrap_or_default());
        let percent = |can_lose_more: bool| {
            let percent = number(&self.threshold, "percent", Percent::new)?;
            // Nothing can lose more than everything, except what is sold short.
            if side == Side::Below && percent.get() > Decimal::ONE_HUNDRED && !can_lose_more {
                return Err(ApiError::AboveHundred);
            }
            Ok(percent)
        };
        Ok(match self.kind.as_str() {
            "price" => {
                let asset = asset()?;
                AlertRule::Price {
                    asset,
                    side,
                    threshold: PriceThreshold {
                        price: number(&self.threshold, "price", Sum::new)?,
                        currency: currency()?,
                        entered_on: store.threshold_day(asset, today)?,
                    },
                }
            }
            "day_change" => AlertRule::DayChange {
                asset: asset()?,
                side,
                percent: percent(false)?,
            },
            "gain" => {
                let asset = asset()?;
                let transactions = store.transactions(Scope::Asset(asset))?;
                let is_short = |t: &Transaction| t.kind == TransactionKind::ShortSell;
                AlertRule::Gain {
                    asset,
                    side,
                    percent: percent(transactions.iter().any(is_short))?,
                }
            }
            "value" => AlertRule::Value {
                side,
                amount: number(&self.threshold, "value", Sum::new)?,
                currency: currency()?,
            },
            _ => return Err(invalid("kind")),
        })
    }
}

impl From<Alert> for AlertData {
    fn from(alert: Alert) -> Self {
        let rule = &alert.rule;
        Self {
            id: alert.id.to_string(),
            rule: RuleData {
                kind: rule.code().to_owned(),
                side: rule.side().code().to_owned(),
                asset: rule.asset().map(|asset| asset.to_string()),
                threshold: decimal_text(rule.threshold()),
                currency: rule.currency().map(|currency| currency.code().to_owned()),
            },
            paused: alert.paused,
            note: alert.note,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ReadingData {
    /// A price, a percentage with its sign or a value.
    value: String,
    reached: bool,
}

/// Why an alert cannot be checked.
#[derive(Debug, Serialize)]
pub struct UncheckedData {
    reason: &'static str,
    /// The asset it is about, which the value of the portfolio does not name otherwise.
    asset: Option<String>,
    /// Day of an old price or of a split.
    date: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadData {
    Reading(ReadingData),
    Unchecked(UncheckedData),
}

#[derive(Debug, Serialize)]
pub struct FiredData {
    on: String,
    value: String,
}

/// An alert as it is now.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertStatusData {
    alert: AlertData,
    /// The price in units of today, if splits changed them since it was entered.
    adjusted: Option<String>,
    now: ReadData,
    reached_on: Option<String>,
    /// What it told, until the user saw it.
    unseen: Option<FiredData>,
}

impl From<Unchecked> for UncheckedData {
    fn from(reason: Unchecked) -> Self {
        let (reason, asset, date) = match reason {
            Unchecked::NothingHeld => ("nothing_held", None, None),
            Unchecked::NoCost => ("no_cost", None, None),
            Unchecked::NoPrice(asset) => ("no_price", Some(asset), None),
            Unchecked::NoEarlierPrice => ("no_earlier_price", None, None),
            Unchecked::OldPrice(asset, date) => ("old_price", Some(asset), Some(date)),
            Unchecked::NoRate => ("no_rate", None, None),
            Unchecked::PendingSplit(asset) => ("pending_split", Some(asset), None),
            Unchecked::Split(asset, date) => ("split", Some(asset), Some(date)),
            Unchecked::OtherCurrency => ("other_currency", None, None),
            Unchecked::Oversold(asset) => ("oversold", Some(asset), None),
            // Too large, and whatever the core adds.
            _ => ("overflow", None, None),
        };
        Self {
            reason,
            asset: asset.map(|asset| asset.to_string()),
            date: date.map(|date| date.to_string()),
        }
    }
}

impl From<std::result::Result<Reading, Unchecked>> for ReadData {
    fn from(read: std::result::Result<Reading, Unchecked>) -> Self {
        match read {
            Ok(Reading { value, reached, .. }) => Self::Reading(ReadingData {
                value: decimal_text(value),
                reached,
            }),
            Err(reason) => Self::Unchecked(reason.into()),
        }
    }
}

impl From<AlertStatus> for AlertStatusData {
    fn from(status: AlertStatus) -> Self {
        Self {
            alert: status.alert.into(),
            adjusted: status.adjusted.map(decimal_text),
            now: status.reading.into(),
            reached_on: status.reached_on.map(|date| date.to_string()),
            unseen: status.unseen.map(|Fired { on, value }| FiredData {
                on: on.to_string(),
                value: decimal_text(value),
            }),
        }
    }
}

/// Every alert as it is now. With `check`, those that fire are recorded first: not during an update,
/// when only some of the prices are new.
#[command(async)]
pub fn alerts(portfolio: State<'_, Portfolio>, check: bool) -> Result<Vec<AlertStatusData>> {
    let today = portfolio.today();
    portfolio.with(|store| {
        if check {
            store.check_alerts(today)?;
        }
        let statuses = store.alert_statuses(today)?;
        Ok(statuses.into_iter().map(Into::into).collect())
    })
}

/// What an alert with this rule would look at now.
#[command(async)]
pub fn read_alert(portfolio: State<'_, Portfolio>, rule: RuleData) -> Result<ReadData> {
    let today = portfolio.today();
    portfolio.with(|store| {
        let rule = rule.read(store, today)?;
        Ok(store.read_alert(&rule, today)?.into())
    })
}

#[command(async)]
pub fn save_alert(portfolio: State<'_, Portfolio>, alert: AlertData, is_new: bool) -> Result<()> {
    let today = portfolio.today();
    portfolio.with(|store| {
        let alert = Alert {
            id: parse(&alert.id, "alert")?,
            rule: alert.rule.read(store, today)?,
            paused: alert.paused,
            note: filled(alert.note),
        };
        if !is_new {
            return Ok(store.update_alert(&alert)?);
        }
        if !was_added(store.alert(alert.id), &alert)? {
            store.add_alert(&alert)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_alert(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "alert")?;
    portfolio.with(|store| Ok(store.delete_alert(id)?))
}

/// The user saw what an alert told on this day.
#[command(async)]
pub fn dismiss_alert(portfolio: State<'_, Portfolio>, id: &str, fired_on: &str) -> Result<()> {
    let (id, fired_on) = (parse(id, "alert")?, parse_date(fired_on)?);
    portfolio.with(|store| Ok(store.dismiss_alert(id, fired_on)?))
}

/// Whether the application can start checks without a window by itself on this computer.
#[command(async)]
pub fn can_schedule_checks<R: Runtime>(app: AppHandle<R>) -> bool {
    let scheduler = app.try_state::<Scheduler>();
    scheduler.is_some_and(|scheduler| scheduler.0.is_possible())
}

/// Tells the checks in the background what they cannot read from the page, and starts or stops them
/// where that is up to the application.
#[command(async)]
pub fn set_background_checks<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    on: bool,
    language: Language,
) -> Result<()> {
    let folder = portfolio.folder()?;
    let settings = background::Settings { on, language };
    let Some(scheduler) = app.try_state::<Scheduler>() else {
        return settings.save(folder);
    };
    if !on {
        background::Settings::remove(folder)?;
        return scheduler.0.stop();
    }
    settings.save(folder)?;
    let started = scheduler.0.start();
    if started.is_err() {
        background::Settings::remove(folder)?;
    }
    started
}
