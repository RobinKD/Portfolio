//! When a row last changed, as the database stores it.
//!
//! The text has a fixed width, so that it sorts by time: `2024-01-31T12:00:00.123456Z`. What a
//! [merge](crate::Merge) must know about a row beyond its time follows as three more digits:
//!
//! | Digit | Meaning |
//! |---|---|
//! | 1st | `1`: the user gave this price back to its source at this time; each answer of the source since then adds a microsecond |
//! | 2nd | `1`: it was deleted because what it belongs to was, and the time is the one of its own last change |
//! | 3rd | `1`: a merge brought it back because something still needs it; `2`: a merge hides it because what it belongs to is deleted |
//!
//! Without the third digit, which is only a consequence of the other rows, the text is what the
//! devices agree on. A text without digits means that none applies, as in every older file.

use std::fmt;

use jiff::Timestamp;

/// Characters of the text before the additional digits.
const TIME_WIDTH: usize = 26;
pub(crate) const GIVEN_BACK: &str = "100";

/// What a merge made of a row because of other rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Merged {
    Unchanged,
    BroughtBack,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Stamp {
    /// To the microsecond.
    pub(crate) time: Timestamp,
    pub(crate) given_back: bool,
    pub(crate) with_parent: bool,
    pub(crate) merged: Merged,
}

impl Stamp {
    /// Reads what the application writes, and nothing else.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let digits = text.get(TIME_WIDTH..)?.strip_suffix('Z')?;
        let (given_back, with_parent, merged) = match digits.as_bytes() {
            [] => (b'0', b'0', b'0'),
            &[given_back, with_parent, merged] => (given_back, with_parent, merged),
            _ => return None,
        };
        let stamp = Self {
            time: format!("{}Z", text.get(..TIME_WIDTH)?).parse().ok()?,
            given_back: given_back == b'1',
            with_parent: with_parent == b'1',
            merged: match merged {
                b'1' => Merged::BroughtBack,
                b'2' => Merged::Hidden,
                _ => Merged::Unchanged,
            },
        };
        (stamp.to_string() == text).then_some(stamp)
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let time = format!("{:.6}", self.time);
        let merged = match self.merged {
            Merged::Unchanged => 0,
            Merged::BroughtBack => 1,
            Merged::Hidden => 2,
        };
        let digits = [self.given_back.into(), self.with_parent.into(), merged];
        if digits == [0; 3] {
            return f.write_str(&time);
        }
        let [first, second, third] = digits;
        write!(f, "{}{first}{second}{third}Z", time.trim_end_matches('Z'))
    }
}

/// SQL for the stamp of a change: `now`, or just after the stamp it replaces if this one is not
/// earlier. Another device, or this one before its clock was corrected, may have been ahead, and the
/// latest change must win everywhere.
pub(crate) fn later(now: &str, old: &str) -> String {
    let time = |stamp: &str| format!("substr({stamp}, 1, {TIME_WIDTH})");
    let (new, old) = (time(now), time(old));
    format!(
        "iif({new} > {old}, {now}, strftime('%Y-%m-%dT%H:%M:%S', {old}, '+1 second') || '.000000Z')"
    )
}

/// SQL for a stamp with these additional digits.
pub(crate) fn with_digits(stamp: &str, digits: &str) -> String {
    format!("substr({stamp}, 1, {TIME_WIDTH}) || '{digits}Z'")
}

/// SQL for the stamp of a row deleted with what it belongs to. It keeps its time and its first digit:
/// its own last change is still the one that counts if a merge brings it back.
pub(crate) fn with_parent(old: &str) -> String {
    format!(
        "substr({old}, 1, {TIME_WIDTH}) || iif({}, '110Z', '010Z')",
        is_given_back(old)
    )
}

/// SQL for the stamp of a fetched value that a source replaces or removes. One the user gave back
/// keeps that time, which still tells that it counts more than what they entered before, and only
/// moves by a microsecond, so that the last answer of the source wins.
pub(crate) fn of_fetched(now: &str, old: &str) -> String {
    let next = format!(
        "substr({old}, 1, 20) || printf('%06d', min(substr({old}, 21, 6) + 1, 999999)) || '{GIVEN_BACK}Z'"
    );
    format!("iif({}, {next}, {})", is_given_back(old), later(now, old))
}

fn is_given_back(stamp: &str) -> String {
    format!("substr({stamp}, 27, 1) = '1'")
}

/// SQL condition for a row that is only deleted because what it belongs to is, here or in a merge.
pub(crate) const WENT_WITH_PARENT: &str = "deleted_at IS NOT NULL
     AND (substr(updated_at, 28, 1) = '1' OR substr(updated_at, 29, 1) = '2')";

/// SQL for the stamp of such a row once it is back: the one of its own last change.
pub(crate) fn without_digits(stamp: &str) -> String {
    format!("substr({stamp}, 1, {TIME_WIDTH}) || 'Z'")
}

/// SQL condition for a row that a merge brought back.
pub(crate) const BROUGHT_BACK: &str = "deleted_at IS NULL AND substr(updated_at, 29, 1) = '1'";

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;

    #[test]
    fn a_stamp_has_one_text() {
        for text in [
            "2024-01-31T12:00:00.123456Z",
            "2024-01-31T12:00:00.000000100Z",
            "2024-01-31T12:00:00.123456011Z",
            "2024-01-31T12:00:00.123456002Z",
        ] {
            assert_eq!(Stamp::parse(text).unwrap().to_string(), text);
        }
        for text in [
            "",
            "yesterday",
            "2024-01-31T12:00:00Z",
            "2024-01-31T12:00:00.123456",
            "2024-01-31T12:00:00.123456000Z",
            "2024-01-31T12:00:00.123456200Z",
            "2024-01-31T12:00:00.123456003Z",
            "2024-01-31T12:00:00.1234561Z",
            "2024-01-31T12:00:00.12345é1Z",
            "2024-01-31 12:00:00.123456Z",
        ] {
            assert_eq!(Stamp::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_change_is_always_later_than_what_it_replaces() {
        let db = Connection::open_in_memory().unwrap();
        let sql = format!("SELECT {}", later("?1", "?2"));
        for (now, old, expected) in [
            ("00:00:02.000000Z", "00:00:01.999999Z", "00:00:02.000000Z"),
            ("00:00:02.000000Z", "00:00:02.000000Z", "00:00:03.000000Z"),
            // Once for the time, once because text sorts the other way there.
            (
                "00:00:02.000001Z",
                "00:00:02.000001100Z",
                "00:00:03.000000Z",
            ),
            ("00:00:02.000000Z", "23:59:59.000002Z", "24"),
        ] {
            let day = |time: &str| format!("2024-01-31T{time}");
            let new: String = db
                .query_row(&sql, [day(now), day(old)], |row| row.get(0))
                .unwrap();
            let expected = match expected {
                "24" => "2024-02-01T00:00:00.000000Z".to_owned(),
                expected => day(expected),
            };
            assert_eq!(new, expected);
            assert!(Stamp::parse(&new).unwrap() > Stamp::parse(&day(old)).unwrap());
        }
    }
}
