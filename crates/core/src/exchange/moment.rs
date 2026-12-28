//! Dates and times as banks, brokers and spreadsheets write them.

use jiff::civil::Date;

use super::Detected;
use crate::domain::{Minute, code_enum};

code_enum!(
    /// Which part of a date such as 03/04/2024 comes first.
    DateOrder {
        DayFirst = "day_first",
        MonthFirst = "month_first",
    }
);

/// Why a date was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateError {
    Invalid,
    /// It is another day if the month comes first.
    Ambiguous,
}

/// Dates outside are mistakes, such as a number taken for a date.
const YEARS: std::ops::RangeInclusive<i16> = 1900..=2100;

impl DateOrder {
    /// What the dates of a column show about it.
    pub fn detect<'a>(cells: impl Iterator<Item = &'a str>) -> Detected<Self> {
        let orders = [Self::DayFirst, Self::MonthFirst];
        let readings = cells.filter_map(|cell| {
            let [day_first, month_first] = orders.map(|order| read_date(cell, Some(order)).ok());
            // The fifth of May is the same in both, like a date that starts with its year.
            (day_first != month_first).then_some((day_first.is_some(), month_first.is_some()))
        });
        Detected::of(readings, orders)
    }
}

/// Reads a date, and the time after it if there is one: `2024-03-31`, `20240331`, `31/03/2024` or
/// `3-31-24`, then `T10:15` or ` 10:15:00`. Midnight, which spreadsheets add, and a time of another
/// time zone are left out.
pub fn read_date(
    cell: &str,
    order: Option<DateOrder>,
) -> Result<(Date, Option<Minute>), DateError> {
    let cell = cell.trim();
    let (date, time) = cell.split_once(['T', ' ']).unwrap_or((cell, ""));
    let date = match read_parts(date.trim_end_matches(',')).ok_or(DateError::Invalid)? {
        Parts::Year(date) => date,
        Parts::Short(first, second, year) => {
            let day_first = date_of(year, second, first);
            let month_first = date_of(year, first, second);
            match (order, day_first, month_first) {
                (Some(DateOrder::DayFirst), date, _) | (Some(DateOrder::MonthFirst), _, date) => {
                    date
                }
                (None, Some(date), Some(other)) if date != other => {
                    return Err(DateError::Ambiguous);
                }
                (None, date, other) => date.or(other),
            }
        }
    };
    let date = date.ok_or(DateError::Invalid)?;
    let time = match time.trim() {
        "" => None,
        time => clock_time(time).ok_or(DateError::Invalid)?,
    };
    Ok((date, time.filter(|time| time.to_string() != "00:00")))
}

/// Reads a time, with or without its seconds or AM and PM.
#[must_use]
pub fn read_time(cell: &str) -> Option<Minute> {
    clock_time(cell.trim()).flatten()
}

enum Parts {
    /// It started with the year.
    Year(Option<Date>),
    /// Two parts to tell apart, then the year.
    Short(i8, i8, i16),
}

fn read_parts(date: &str) -> Option<Parts> {
    let is_digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    if date.len() == 8 && is_digits(date) {
        let (year, rest) = date.split_at(4);
        let (month, day) = rest.split_at(2);
        let date = date_of(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        return Some(Parts::Year(date));
    }
    let separator = date.chars().find(|c| !c.is_ascii_digit())?;
    if !['/', '-', '.'].contains(&separator) {
        return None;
    }
    let parts: Vec<_> = date.split(separator).collect();
    let &[first, second, third] = parts.as_slice() else {
        return None;
    };
    if !parts.iter().all(|part| is_digits(part)) {
        return None;
    }
    if first.len() == 4 {
        let date = date_of(
            first.parse().ok()?,
            second.parse().ok()?,
            third.parse().ok()?,
        );
        return Some(Parts::Year(date));
    }
    let year: i16 = third.parse().ok()?;
    let year = match third.len() {
        2 => 2000 + year,
        4 => year,
        _ => return None,
    };
    Some(Parts::Short(
        first.parse().ok()?,
        second.parse().ok()?,
        year,
    ))
}

fn date_of(year: i16, month: i8, day: i8) -> Option<Date> {
    let date = Date::new(year, month, day).ok()?;
    YEARS.contains(&year).then_some(date)
}

/// `Some(None)` for a time of a stated time zone, which may not be the one of the user.
fn clock_time(text: &str) -> Option<Option<Minute>> {
    let text = text.to_ascii_uppercase();
    let (time, half) = if let Some(time) = text.strip_suffix("AM") {
        (time.trim_end(), Some(0))
    } else if let Some(time) = text.strip_suffix("PM") {
        (time.trim_end(), Some(12))
    } else {
        (text.as_str(), None)
    };
    let end = time.find(|c: char| !(c.is_ascii_digit() || c == ':' || c == '.'));
    let (time, zone) = time.split_at(end.unwrap_or(time.len()));
    let is_zone =
        |zone: &str| zone == "Z" || zone == "UTC" || zone == "GMT" || zone.starts_with(['+', '-']);
    if !zone.is_empty() && !is_zone(zone.trim()) {
        return None;
    }
    let mut parts = time.split(':');
    let hour: u8 = parts.next()?.parse().ok()?;
    let minute: u8 = parts.next()?.parse().ok()?;
    let seconds = parts
        .next()
        .is_none_or(|seconds| seconds.parse::<f32>().is_ok_and(|seconds| seconds < 61.0));
    if !seconds || parts.next().is_some() {
        return None;
    }
    let hour = match half {
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(half) => hour % 12 + half,
        None => hour,
    };
    let minute = format!("{hour:02}:{minute:02}").parse().ok()?;
    Some(zone.is_empty().then_some(minute))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(cell: &str, order: Option<DateOrder>) -> Result<String, DateError> {
        let (date, time) = read_date(cell, order)?;
        let time = time.map(|time| format!(" {time}")).unwrap_or_default();
        Ok(format!("{date}{time}"))
    }

    #[test]
    fn reads_the_usual_forms() {
        for (cell, expected) in [
            ("2024-03-31", "2024-03-31"),
            (" 2024/3/1 ", "2024-03-01"),
            ("20240331", "2024-03-31"),
            ("31/03/2024", "2024-03-31"),
            ("3-31-24", "2024-03-31"),
            ("05.05.2024", "2024-05-05"),
            ("2024-03-31T10:15:59.123", "2024-03-31 10:15"),
            ("31/03/2024 9:05", "2024-03-31 09:05"),
            ("2024-03-31 00:00:00", "2024-03-31"),
            ("2024-03-31T10:15:00Z", "2024-03-31"),
            ("2024-03-31T10:15:00+02:00", "2024-03-31"),
            ("03/31/2024, 12:30 AM", "2024-03-31 00:30"),
            ("03/31/2024 1:30:00 PM", "2024-03-31 13:30"),
        ] {
            assert_eq!(read(cell, None).as_deref(), Ok(expected), "{cell}");
        }
        assert_eq!(read_time("9:05").unwrap().to_string(), "09:05");
        assert_eq!(read_time("24:00"), None);
    }

    #[test]
    fn never_guesses_which_part_is_the_month() {
        let cell = "03/04/2024";
        assert_eq!(read(cell, None), Err(DateError::Ambiguous));
        let (day, month) = (DateOrder::DayFirst, DateOrder::MonthFirst);
        assert_eq!(read(cell, Some(day)).as_deref(), Ok("2024-04-03"));
        assert_eq!(read(cell, Some(month)).as_deref(), Ok("2024-03-04"));
        assert_eq!(read("31/03/2024", Some(month)), Err(DateError::Invalid));

        let detect = |cells: &[&str]| DateOrder::detect(cells.iter().copied());
        assert_eq!(
            detect(&["2024-01-02", "Total", "05/05/2024"]),
            Detected::Irrelevant
        );
        assert_eq!(detect(&[cell]), Detected::Ambiguous);
        assert_eq!(detect(&[cell, "31/03/2024"]), Detected::Sure(day));
        assert_eq!(detect(&[cell, "03/31/2024"]), Detected::Sure(month));
        assert_eq!(detect(&["31/03/2024", "03/31/2024"]), Detected::Ambiguous);
    }

    #[test]
    fn refuses_what_is_no_date() {
        for cell in [
            "",
            "Total",
            "45381",
            "2024-02-30",
            "2024-13-01",
            "31/03",
            "1/2/3",
            "31/03/024",
            "31/03-2024",
            "0024-01-01",
            "2024-03-31 25:00",
            "2024-03-31 noon",
            "2024-03-31 10",
            "1899-12-31",
            "999/999/2024",
            "\u{661}/1/2024",
        ] {
            assert_eq!(read(cell, None), Err(DateError::Invalid), "{cell}");
        }
    }
}
