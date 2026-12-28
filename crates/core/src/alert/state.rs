//! What one device knows of an alert.

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Row, params};
use rust_decimal::Decimal;

use super::{Fired, Reading, text_of};
use crate::{
    Error, Result,
    domain::{Alert, AlertId, AlertRule},
};

const TABLE: &str = "alert_state";

/// The dates are local days, except those of prices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) alert: AlertId,
    /// What the alert asked for when the rest was recorded.
    rule: String,
    /// Whether it fires once it is reached.
    armed: bool,
    pub(super) reached_on: Option<Date>,
    /// Day of the newest price it was checked with.
    price_day: Option<Date>,
    fired: Option<Fired>,
    /// Day of the price it last fired for.
    fired_price_day: Option<Date>,
    unseen: bool,
}

impl State {
    /// What was known of the alert, as far as it still holds. A new rule starts again, and so does a
    /// paused alert, but both keep when it last fired: this is not forgotten within the day.
    pub(super) fn of(known: Option<&Self>, alert: &Alert) -> Self {
        let rule = text_of(alert);
        let same_rule = known.filter(|known| known.rule == rule);
        if let Some(known) = same_rule
            && !alert.paused
        {
            return known.clone();
        }
        Self {
            alert: alert.id,
            rule,
            armed: false,
            reached_on: None,
            price_day: None,
            fired: known.and_then(|known| known.fired),
            fired_price_day: known.and_then(|known| known.fired_price_day),
            // What another rule told would be shown with the words of the new one.
            unseen: same_rule.is_some_and(|known| known.unseen),
        }
    }

    pub(super) fn unseen(&self) -> Option<Fired> {
        self.fired.filter(|_| self.unseen)
    }

    /// Goes on with a check, and tells whether the alert fires.
    pub(super) fn follow(
        &mut self,
        rule: &AlertRule,
        reading: &Reading,
        today: Date,
    ) -> Option<Fired> {
        let is_of_day = matches!(rule, AlertRule::DayChange { .. });
        let is_new_day = self.price_day.is_some() && reading.price_day > self.price_day;
        self.price_day = self.price_day.max(reading.price_day);
        // Whatever the change of the last day was, it is not the one of this day.
        if !reading.reached || (is_of_day && is_new_day) {
            self.armed = true;
            self.reached_on = None;
        }
        if !reading.reached {
            return None;
        }
        self.reached_on.get_or_insert(today);
        let told_today = self.fired.is_some_and(|fired| fired.on == today);
        let told_price = is_of_day && reading.price_day <= self.fired_price_day;
        if !self.armed || told_today || told_price {
            return None;
        }
        let fired = Fired {
            on: today,
            value: reading.value,
        };
        self.armed = false;
        self.fired = Some(fired);
        self.fired_price_day = reading.price_day;
        self.unseen = true;
        Some(fired)
    }
}

pub(super) fn read_state(db: &Connection, alert: AlertId) -> Result<Option<State>> {
    let mut statement = db.prepare("SELECT * FROM alert_state WHERE alert_id = ?1")?;
    let state = statement.query_row([alert.to_string()], |row| Ok(read(row)));
    state.optional()?.transpose()
}

pub(crate) fn read_states(db: &Connection) -> Result<Vec<State>> {
    let mut statement = db.prepare("SELECT * FROM alert_state")?;
    statement.query_and_then([], read)?.collect()
}

pub(crate) fn write_state(db: &Connection, state: &State) -> Result<()> {
    let text = |date: Option<Date>| date.map(|date| date.to_string());
    db.execute(
        "INSERT OR REPLACE INTO alert_state
         (alert_id, rule, armed, reached_on, price_day, fired_on, fired_price_day, fired_value,
          unseen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            state.alert.to_string(),
            state.rule,
            state.armed,
            text(state.reached_on),
            text(state.price_day),
            text(state.fired.map(|fired| fired.on)),
            text(state.fired_price_day),
            state.fired.map(|fired| fired.value.to_string()),
            state.unseen,
        ],
    )?;
    Ok(())
}

fn read(row: &Row<'_>) -> Result<State> {
    let corrupt = |column| Error::Corrupt {
        table: TABLE,
        column,
    };
    let date = |column| {
        let text: Option<String> = row.get(column)?;
        let date = text.map(|text| text.parse::<Date>().map_err(|_| corrupt(column)));
        date.transpose()
    };
    let id: String = row.get("alert_id")?;
    let value: Option<String> = row.get("fired_value")?;
    let value =
        value.map(|text| Decimal::from_str_exact(&text).map_err(|_| corrupt("fired_value")));
    let fired = date("fired_on")?.zip(value.transpose()?);
    Ok(State {
        alert: id.parse().map_err(|_| corrupt("alert_id"))?,
        rule: row.get("rule")?,
        armed: row.get("armed")?,
        reached_on: date("reached_on")?,
        price_day: date("price_day")?,
        fired: fired.map(|(on, value)| Fired { on, value }),
        fired_price_day: date("fired_price_day")?,
        unseen: row.get("unseen")?,
    })
}
