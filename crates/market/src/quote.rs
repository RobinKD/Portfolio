//! The price of a listing at one moment.

use jiff::{Timestamp, ZonedDateTime, civil::Date};
use portfolio_core::domain::Minute;
use rust_decimal::Decimal;

use crate::{Error, Result};

/// When a purchase or sale took place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Day of the transaction where the user is. It tells which splits the quantity counts.
    pub(crate) date: Date,
    pub(crate) at: At,
    pub(crate) now: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum At {
    /// The latest price.
    Now,
    /// The close of the day.
    Close,
    Time(Timestamp),
}

impl Moment {
    /// Without a time, it is the close of the day, or the latest price if the day is today. `now` is
    /// in the time zone of the user. A moment in the future gives [`Error::Future`].
    pub fn new(date: Date, time: Option<Minute>, now: &ZonedDateTime) -> Result<Self> {
        let today = now.date();
        let at = match time {
            _ if date > today => return Err(Error::Future),
            Some(time) => {
                // When clocks go back, a time exists twice: this takes the first one, so that no
                // price is from after the moment. When they go forward, it takes the hour after.
                let time = now.time_zone().to_timestamp(date.to_datetime(time.get()));
                let time = time.map_err(|_| Error::Unexpected)?;
                if time > now.timestamp() {
                    return Err(Error::Future);
                }
                At::Time(time)
            }
            None if date == today => At::Now,
            None => At::Close,
        };
        Ok(Self {
            date,
            at,
            now: now.timestamp(),
        })
    }

    /// Nothing from after this can be the answer.
    pub(crate) fn limit(&self) -> Timestamp {
        match self.at {
            At::Time(time) => time,
            At::Now | At::Close => self.now,
        }
    }
}

/// The last price known at a [`Moment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    /// In the units of the day of the transaction, unlike the price histories. Not rounded.
    pub price: Decimal,
    pub time: QuoteTime,
    /// Whether the source reports a split since then, whose effect on the price was undone.
    pub before_split: bool,
}

/// When a price was the last one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteTime {
    /// At the close of this day, on the calendar of the exchange.
    Close(Date),
    /// At this moment, or at most one step earlier.
    At(Timestamp, Step),
}

/// How far apart the prices of the source are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step {
    /// The newest price of all.
    Latest,
    Minute,
    FiveMinutes,
    Hour,
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;

    fn moment(date: &str, time: Option<&str>) -> Result<Moment> {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-12-27T21:04:30+01:00".parse::<Timestamp>().unwrap();
        let time = time.map(|time| time.parse().unwrap());
        Moment::new(date.parse().unwrap(), time, &now.to_zoned_datetime(paris))
    }

    #[test]
    fn a_time_is_the_one_of_the_user() {
        for (date, time, expected) in [
            ("2026-12-24", "15:30", "2026-12-24T14:30:00Z"),
            ("2026-07-01", "15:30", "2026-07-01T13:30:00Z"),
            // It exists twice: the second is one hour later.
            ("2026-10-25", "02:30", "2026-10-25T00:30:00Z"),
            // It does not exist: clocks go from 2:00 to 3:00.
            ("2026-03-29", "02:30", "2026-03-29T01:30:00Z"),
            ("2026-12-27", "21:04", "2026-12-27T20:04:00Z"),
        ] {
            let expected = At::Time(expected.parse().unwrap());
            assert_eq!(moment(date, Some(time)).unwrap().at, expected, "{date}");
        }
        assert_eq!(moment("2026-12-27", None).unwrap().at, At::Now);
        assert_eq!(moment("2026-12-26", None).unwrap().at, At::Close);
        for (date, time) in [
            ("2026-12-27", Some("21:05")),
            ("2026-12-28", Some("00:00")),
            ("2026-12-28", None),
        ] {
            assert_eq!(moment(date, time), Err(Error::Future), "{date}");
        }
    }
}
