//! Files to exchange events with a spreadsheet or another application: a CSV table or JSON.
//!
//! They hold what the user entered. A [`Backup`](crate::Backup) also holds prices, rates, links,
//! deletions and dates of change, and is what a portfolio is restored from.

mod choices;
mod entry;
#[expect(dead_code, reason = "for the next change")]
mod event;
mod export;
mod moment;
mod number;
mod sheet;
mod source;
mod text;
#[cfg_attr(not(test), expect(dead_code, reason = "for the next change"))]
mod words;

pub use choices::{Choices, Meaning, Target};
pub use entry::{EventKind, Field};
pub use event::{Cause, Refusal};
pub use export::Format;
pub use moment::{DateError, DateOrder, read_date, read_time};
pub use number::{DecimalSign, WrittenNumber};
pub use sheet::{Encoding, Layout, Line, Sheet, receive};
pub use source::ImportFile;

/// What the cells of a column say about how they are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detected<T> {
    /// Every reading gives the same.
    Irrelevant,
    Sure(T),
    /// The cells can be read in two ways, or contradict each other: only the user knows.
    Ambiguous,
}

impl<T> Detected<T> {
    #[expect(dead_code, reason = "for the next change")]
    fn sure(self) -> Option<T> {
        match self {
            Self::Sure(value) => Some(value),
            Self::Irrelevant | Self::Ambiguous => None,
        }
    }

    /// Sums up the `(first, second)` readings that single cells allow. A cell that allows neither
    /// says nothing.
    fn of(readings: impl Iterator<Item = (bool, bool)>, [first, second]: [T; 2]) -> Self {
        let (mut only_first, mut only_second, mut both) = (false, false, false);
        for reading in readings {
            match reading {
                (true, false) => only_first = true,
                (false, true) => only_second = true,
                (true, true) => both = true,
                (false, false) => {}
            }
        }
        match (only_first, only_second) {
            (true, false) => Self::Sure(first),
            (false, true) => Self::Sure(second),
            (false, false) if !both => Self::Irrelevant,
            _ => Self::Ambiguous,
        }
    }
}
