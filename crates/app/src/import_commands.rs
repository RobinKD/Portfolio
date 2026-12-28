//! Commands to import a file of another application: open it, see what it would do with some
//! choices, then record exactly that. The file stays here, and is never sent back whole.

use std::collections::{BTreeMap, BTreeSet};

use portfolio_core::exchange::{
    Choices, Detected, Field, ImportFile, KindFound, Layout, PartyFound, Plan, ShownRow, receive,
};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    files::{self, Files},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Rows of a page, at most.
const MAX_PAGE: usize = 200;
/// Texts of a column that show what it holds, and their length.
const EXAMPLES: usize = 3;
const MAX_EXAMPLE: usize = 40;

/// The file that the user is importing.
pub(crate) struct Import {
    /// To read it again with another layout: a document of Android can't always be opened twice.
    content: Vec<u8>,
    file: ImportFile,
    /// With the number the confirmation names.
    plan: Option<(u32, Plan)>,
}

/// What the file is, before any choice.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportData {
    /// `None` for an export in JSON, which needs no choice about its columns.
    table: Option<TableData>,
    choices: Choices,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TableData {
    separator: char,
    has_header: bool,
    encoding: &'static str,
    rows: usize,
    columns: Vec<ColumnData>,
}

#[derive(Debug, Serialize)]
struct ColumnData {
    /// Empty without a header.
    name: String,
    /// Its first texts.
    examples: Vec<String>,
}

/// What importing the file would do.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanData {
    /// Number of this plan, to import this one and no other.
    id: u32,
    /// Rows with each status, by its code.
    counts: BTreeMap<&'static str, usize>,
    /// `sure`, `ambiguous` or `irrelevant`.
    dates: &'static str,
    numbers: &'static str,
    /// What the choices have to tell for some rows.
    untold: BTreeSet<Field>,
    kinds: Vec<KindFound>,
    accounts: Vec<PartyFound>,
    assets: Vec<PartyFound>,
    new_accounts: usize,
    new_assets: usize,
}

impl Import {
    fn read(content: Vec<u8>, layout: Layout) -> Result<Self> {
        let file = ImportFile::read(&content, layout).map_err(ApiError::from_table)?;
        Ok(Self {
            content,
            file,
            plan: None,
        })
    }

    fn data(&self) -> ImportData {
        let table = self.file.sheet().map(|sheet| {
            let column = |column: usize| {
                let name = sheet.header.as_ref().and_then(|names| names.get(column));
                let cells = sheet.rows.iter().filter_map(|row| row.cells.get(column));
                let texts = cells
                    .filter(|cell: &&String| !cell.is_empty())
                    .take(EXAMPLES);
                ColumnData {
                    name: name.cloned().unwrap_or_default(),
                    examples: texts.map(|text| shortened(text)).collect(),
                }
            };
            TableData {
                separator: sheet.separator,
                has_header: sheet.header.is_some(),
                encoding: sheet.encoding.code(),
                rows: sheet.rows.len(),
                columns: (0..sheet.width).map(column).collect(),
            }
        });
        ImportData {
            table,
            choices: self.file.proposed_choices(),
        }
    }
}

/// Asks for a file and reads it. `None` means that the user cancelled.
#[command(async)]
pub fn open_import<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    chooser: State<'_, Files>,
    title: &str,
) -> Result<Option<ImportData>> {
    // Nothing to import into: say so before asking for a file.
    portfolio.with(|_| Ok(()))?;
    let Some(source) = chooser.0.source(title) else {
        return Ok(None);
    };
    let content = receive(files::open(&app, source)?).map_err(ApiError::from_table)?;
    let import = Import::read(content, Layout::default())?;
    let data = import.data();
    *portfolio.import() = Some(import);
    Ok(Some(data))
}

/// Reads the same file again, with what the user knows about it. After a failure, it stays as it was.
#[command(async)]
pub fn read_import(
    portfolio: State<'_, Portfolio>,
    separator: char,
    has_header: bool,
) -> Result<ImportData> {
    let mut current = portfolio.import();
    let import = current.as_mut().ok_or(GONE)?;
    let layout = Layout {
        separator: Some(separator),
        has_header: Some(has_header),
    };
    import.file = ImportFile::read(&import.content, layout).map_err(ApiError::from_table)?;
    import.plan = None;
    Ok(import.data())
}

/// What the import would do with these choices. Replaces the plan before.
#[command(async)]
pub fn plan_import(portfolio: State<'_, Portfolio>, choices: Choices) -> Result<PlanData> {
    let mut current = portfolio.import();
    let import = current.as_mut().ok_or(GONE)?;
    let plan = portfolio.with(|store| Ok(store.plan_import(&import.file, &choices)?))?;
    let data = PlanData {
        id: portfolio.next_number(),
        counts: plan.counts(),
        dates: code_of(plan.dates),
        numbers: code_of(plan.numbers),
        untold: plan.untold.clone(),
        kinds: plan.kinds.clone(),
        accounts: plan.accounts.clone(),
        assets: plan.assets.clone(),
        new_accounts: plan.new_accounts.len(),
        new_assets: plan.new_assets.len(),
    };
    import.plan = Some((data.id, plan));
    Ok(data)
}

/// Rows of the plan with this number, all of them or those with this status, from `start` on.
#[command(async)]
pub fn import_rows(
    portfolio: State<'_, Portfolio>,
    id: u32,
    status: Option<&str>,
    start: usize,
    count: usize,
) -> Result<Vec<ShownRow>> {
    let current = portfolio.import();
    let plan = plan_of(current.as_ref(), id)?;
    Ok(plan.rows(status, start, count.min(MAX_PAGE)))
}

/// Records what the plan with this number adds, all of it or nothing.
#[command(async)]
pub fn run_import(portfolio: State<'_, Portfolio>, id: u32) -> Result<()> {
    let mut current = portfolio.import();
    let plan = plan_of(current.as_ref(), id)?;
    portfolio.with(|store| Ok(store.import(plan)?))?;
    *current = None;
    Ok(())
}

#[command(async)]
pub fn forget_import(portfolio: State<'_, Portfolio>) {
    *portfolio.import() = None;
}

/// The file was closed, or the choices changed since.
const GONE: ApiError = ApiError::Outdated;

fn plan_of(import: Option<&Import>, id: u32) -> Result<&Plan> {
    match import.and_then(|import| import.plan.as_ref()) {
        Some((number, plan)) if *number == id => Ok(plan),
        _ => Err(GONE),
    }
}

const fn code_of<T: Copy>(detected: Detected<T>) -> &'static str {
    match detected {
        Detected::Irrelevant => "irrelevant",
        Detected::Sure(_) => "sure",
        Detected::Ambiguous => "ambiguous",
    }
}

fn shortened(text: &str) -> String {
    let mut start: String = text.chars().take(MAX_EXAMPLE).collect();
    if start.len() < text.len() {
        start.push('\u{2026}');
    }
    start
}
