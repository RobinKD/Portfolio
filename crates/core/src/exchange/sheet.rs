//! Reads a text table of unknown origin: its encoding, its separator, its header and its rows.

use std::{collections::BTreeMap, io::Read, iter::Peekable, str::Chars};

use super::{
    tags::tag_text,
    text::{lines, unguard},
};
use crate::{Error, Result, domain::code_enum, tag::JOINERS};

/// Largest file: many times the events of a lifetime, and small enough for a phone.
const MAX_SIZE: u64 = 20 << 20;
pub(super) const MAX_ROWS: usize = 50_000;
const MAX_COLUMNS: usize = 200;
/// In all rows: each one takes many times its size in the file, and a phone has little memory.
const MAX_CELLS: usize = 2_000_000;
/// In characters.
pub(super) const MAX_CELL: usize = 10_000;
/// Rows that tell the separator and the header.
const SAMPLE: usize = 100;
/// Where to look for the header: banks put a few lines about the account before it.
const MAX_PREAMBLE: usize = 20;
/// From the least likely to be in a text or a number.
const SEPARATORS: [char; 4] = [';', '\t', '|', ','];

code_enum!(
    /// How the characters of a file are written.
    Encoding {
        Utf8 = "utf-8",
        Utf16 = "utf-16",
        /// Of older applications for Western Europe.
        Windows1252 = "windows-1252",
    }
);

/// What the user knows better than [`Sheet::read`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Layout {
    pub separator: Option<char>,
    /// Whether a line names the columns.
    pub has_header: Option<bool>,
}

/// A row, with the number of its first line in the file. Its texts are safe to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub number: u32,
    pub cells: Vec<String>,
}

impl Line {
    fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| cell.trim().is_empty())
    }
}

/// A table read from a file. Empty rows are left out.
#[derive(Debug)]
pub struct Sheet {
    pub encoding: Encoding,
    pub separator: char,
    /// Names of the columns, if the file has them.
    pub header: Option<Vec<String>>,
    /// Number of columns.
    pub width: usize,
    /// Rows before the header, which are left out.
    pub preamble: usize,
    pub rows: Vec<Line>,
    /// The cells that a [tag](super::tags) would read in another way, by line and column.
    joined: BTreeMap<(u32, usize), String>,
}

/// Reads a file up to the size allowed. A larger one gives [`Error::TooLarge`].
pub fn receive(source: impl Read) -> Result<Vec<u8>> {
    let mut content = Vec::new();
    source.take(MAX_SIZE + 1).read_to_end(&mut content)?;
    if content.len() as u64 > MAX_SIZE {
        return Err(Error::TooLarge);
    }
    Ok(content)
}

impl Sheet {
    /// Refuses what is no text ([`Error::NotATable`]), has too many rows ([`Error::TooLarge`]), or
    /// has a quote, a row or a cell without end ([`Error::MalformedTable`]).
    pub fn read(content: &[u8], layout: Layout) -> Result<Self> {
        let (encoding, text) = decode(content).ok_or(Error::NotATable)?;
        // A spreadsheet wrote this first line for another spreadsheet.
        let named = text.strip_prefix("sep=").and_then(|rest| {
            let separator = rest.chars().next()?;
            let after = rest.strip_prefix(separator)?;
            let is_line = after.starts_with(['\r', '\n']) && SEPARATORS.contains(&separator);
            is_line.then_some((separator, after))
        });
        let text = named.map_or(text.as_str(), |(_, after)| after);
        let separator = layout.separator.or(named.map(|(separator, _)| separator));
        let (separator, width) = match separator {
            Some(separator) => (
                separator,
                shape(text, separator)?.map_or(1, |(_, width)| width),
            ),
            None => find_separator(text)?,
        };
        let mut rows = Vec::new();
        let mut cells = 0;
        let mut joined = BTreeMap::new();
        for line in Lines::new(text, separator) {
            let mut line = line?;
            for (cell, column) in line.cells.iter_mut().zip(0..) {
                if cell.contains(JOINERS) {
                    joined.insert((line.number, column), tag_text(unguard(cell)));
                }
                *cell = lines(unguard(cell));
            }
            if line.is_empty() {
                continue;
            }
            cells += line.cells.len();
            if rows.len() > MAX_ROWS + MAX_PREAMBLE || cells > MAX_CELLS {
                return Err(Error::TooLarge);
            }
            rows.push(line);
        }
        let mut sheet = Self {
            encoding,
            separator,
            header: None,
            width,
            preamble: 0,
            rows,
            joined,
        };
        sheet.take_header(layout.has_header);
        if sheet.rows.len() > MAX_ROWS {
            return Err(Error::TooLarge);
        }
        Ok(sheet)
    }

    /// The text of a cell as tags.
    pub(super) fn tags_in<'a>(&'a self, line: &'a Line, column: usize) -> Option<&'a str> {
        let joined = self.joined.get(&(line.number, column));
        joined.or(line.cells.get(column)).map(String::as_str)
    }

    fn take_header(&mut self, wanted: Option<bool>) {
        let mut first = self.rows.iter().take(MAX_PREAMBLE);
        let full = |line: &Line| line.cells.len() == self.width;
        let position = match wanted {
            Some(false) => None,
            Some(true) => first.position(full),
            None => first.position(|line| full(line) && is_header(line)),
        };
        let Some(position) = position else {
            return;
        };
        let mut before = self.rows.drain(..=position);
        let header = before.next_back();
        self.preamble = before.count();
        self.header = header.map(|line| line.cells);
    }
}

/// Most cells of a header are filled, and none is a number or a date.
fn is_header(line: &Line) -> bool {
    let filled: Vec<_> = line.cells.iter().map(|cell| cell.trim()).collect();
    let filled = filled.iter().filter(|cell| !cell.is_empty());
    let is_value = |cell: &&&str| cell.trim_start_matches(['-', '+']).starts_with(is_digit);
    filled.clone().count() * 2 > line.cells.len() && !filled.clone().any(|cell| is_value(&cell))
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn decode(content: &[u8]) -> Option<(Encoding, String)> {
    let (encoding, text) = if let Some(text) = content.strip_prefix(b"\xef\xbb\xbf") {
        (Encoding::Utf8, String::from_utf8(text.to_vec()).ok()?)
    } else if let Some(text) = content.strip_prefix(b"\xff\xfe") {
        (Encoding::Utf16, utf_16(text, u16::from_le_bytes)?)
    } else if let Some(text) = content.strip_prefix(b"\xfe\xff") {
        (Encoding::Utf16, utf_16(text, u16::from_be_bytes)?)
    } else if let Ok(text) = std::str::from_utf8(content) {
        (Encoding::Utf8, text.to_owned())
    } else {
        let text = content.iter().map(|&byte| windows_1252(byte)).collect();
        (Encoding::Windows1252, text)
    };
    // Every other kind of file has some within its first bytes.
    (!text.contains('\0')).then_some((encoding, text))
}

fn utf_16(content: &[u8], read: fn([u8; 2]) -> u16) -> Option<String> {
    let (units, []) = content.as_chunks() else {
        return None;
    };
    let units = units.iter().copied().map(read);
    char::decode_utf16(units)
        .collect::<std::result::Result<_, _>>()
        .ok()
}

fn windows_1252(byte: u8) -> char {
    /// What differs from Latin-1, from 0x80 on. The last ones without meaning are kept as they are.
    const HIGH: &str = "\u{20ac}\u{81}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\
        \u{2030}\u{160}\u{2039}\u{152}\u{8d}\u{17d}\u{8f}\u{90}\u{2018}\u{2019}\u{201c}\u{201d}\
        \u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{9d}\u{17e}\u{178}";
    let high = byte.checked_sub(0x80).map(usize::from);
    high.and_then(|index| HIGH.chars().nth(index))
        .unwrap_or(char::from(byte))
}

/// The separator that gives the most rows with one same number of columns, and this number.
fn find_separator(text: &str) -> Result<(char, usize)> {
    let mut best = None;
    let mut failure = None;
    for separator in SEPARATORS {
        match shape(text, separator) {
            Ok(Some(shape)) if best.is_none_or(|(best, _)| shape > best) => {
                best = Some((shape, separator));
            }
            Ok(_) => {}
            // Another separator can still give a table, but not one with fewer columns than this
            // one shows in the first line: it would be made of decimal commas.
            Err(error) => {
                let first = text.lines().next().unwrap_or_default();
                failure = Some((first.matches(separator).count() + 1, error));
            }
        }
    }
    match (best, failure) {
        (Some(((_, width), _)), Some((shown, error))) if shown > width => Err(error),
        (Some(((_, width), separator)), _) => Ok((separator, width)),
        (None, Some((_, error))) => Err(error),
        (None, None) => Err(Error::NotATable),
    }
}

/// The most common number of columns of the first rows, after how many of them have it. `None` if
/// it is one.
fn shape(text: &str, separator: char) -> Result<Option<(usize, usize)>> {
    let mut widths = BTreeMap::<usize, usize>::new();
    let mut sampled = 0;
    for line in Lines::new(text, separator) {
        let line = line?;
        if line.is_empty() {
            continue;
        }
        *widths.entry(line.cells.len()).or_default() += 1;
        sampled += 1;
        if sampled == SAMPLE {
            break;
        }
    }
    let shapes = widths.into_iter().map(|(width, rows)| (rows, width));
    Ok(shapes.filter(|&(_, width)| width > 1).max())
}

/// The rows of a text, following RFC 4180 and more lenient: a quote inside a cell without quotes is
/// part of it, and so is what follows a closing quote.
struct Lines<'a> {
    rest: Peekable<Chars<'a>>,
    separator: char,
    number: u32,
}

/// What ends a cell.
#[derive(PartialEq, Eq)]
enum End {
    Cell,
    Row,
    File,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str, separator: char) -> Self {
        Self {
            rest: text.chars().peekable(),
            separator,
            number: 1,
        }
    }

    fn cell(&mut self) -> Result<(String, End)> {
        let start = self.number;
        let mut text = String::new();
        let mut length = 0;
        let mut quoted = self.rest.next_if_eq(&'"').is_some();
        let end = loop {
            let Some(c) = self.rest.next() else {
                break End::File;
            };
            match c {
                '"' if quoted && self.rest.next_if_eq(&'"').is_none() => {
                    quoted = false;
                    continue;
                }
                c if !quoted && c == self.separator => break End::Cell,
                '\r' if !quoted => {
                    let _ = self.rest.next_if_eq(&'\n');
                    self.number += 1;
                    break End::Row;
                }
                '\n' => {
                    self.number += 1;
                    if !quoted {
                        break End::Row;
                    }
                }
                _ => {}
            }
            text.push(c);
            length += 1;
            if length > MAX_CELL {
                return Err(Error::MalformedTable(start));
            }
        };
        if quoted {
            return Err(Error::MalformedTable(start));
        }
        Ok((text, end))
    }
}

impl Iterator for Lines<'_> {
    type Item = Result<Line>;

    fn next(&mut self) -> Option<Self::Item> {
        self.rest.peek()?;
        let number = self.number;
        let mut cells = Vec::new();
        loop {
            match self.cell() {
                Ok((text, end)) => {
                    cells.push(text);
                    if end != End::Cell {
                        return Some(Ok(Line { number, cells }));
                    }
                }
                Err(error) => {
                    // Nothing after it can be trusted.
                    self.rest = "".chars().peekable();
                    return Some(Err(error));
                }
            }
            if cells.len() == MAX_COLUMNS {
                self.rest = "".chars().peekable();
                return Some(Err(Error::MalformedTable(number)));
            }
        }
    }
}

#[cfg(test)]
mod tests;
