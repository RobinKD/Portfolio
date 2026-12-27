//! Commands to back up, exchange and restore the whole portfolio.

use std::fs::File;

use portfolio_core::AutomaticBackups;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    data::{AutomaticBackupData, Comparison},
    files::{self, Files},
    store_file,
};

type Result<T> = std::result::Result<T, ApiError>;

/// Writes a backup to a file the user chooses. `false` means that they cancelled.
#[command(async)]
pub fn export_backup<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    chooser: State<'_, Files>,
    title: &str,
) -> Result<bool> {
    let folder = portfolio.folder()?;
    // Nothing to export: say so before asking for a file.
    portfolio.with(|_| Ok(()))?;
    let name = format!("portfolio-{}.portfolio-backup", portfolio.today());
    let Some(target) = chooser.0.target(title, &name) else {
        return Ok(false);
    };
    let unavailable = |_| ApiError::StoreUnavailable;
    let workspace = store_file::workspace(folder).map_err(unavailable)?;
    let copy = tempfile::NamedTempFile::new_in(workspace).map_err(unavailable)?;
    portfolio.with(|store| Ok(store.back_up(copy.path())?))?;
    let content = File::open(copy.path()).map_err(unavailable)?;
    files::write(&app, target, content)?;
    Ok(true)
}

/// Reads a backup from a file the user chooses, to compare it with the current portfolio before
/// [`restore_backup`]. `None` means that they cancelled.
#[command(async)]
pub fn import_backup<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    chooser: State<'_, Files>,
    title: &str,
) -> Result<Option<Comparison>> {
    portfolio.folder()?;
    let Some(source) = chooser.0.source(title) else {
        return Ok(None);
    };
    Ok(Some(portfolio.prepare(files::open(&app, source)?)?))
}

/// Backups the application made by itself, from the newest.
#[command(async)]
pub fn automatic_backups(portfolio: State<'_, Portfolio>) -> Result<Vec<AutomaticBackupData>> {
    let backups = automatic(&portfolio)?.list()?;
    Ok(backups.into_iter().map(Into::into).collect())
}

/// Reads one of them, like [`import_backup`].
#[command(async)]
pub fn open_automatic_backup(portfolio: State<'_, Portfolio>, name: &str) -> Result<Comparison> {
    let file = automatic(&portfolio)?.open(name);
    portfolio.prepare(file.map_err(ApiError::from_backup)?)
}

/// Replaces the portfolio by the backup read last.
#[command(async)]
pub fn restore_backup(portfolio: State<'_, Portfolio>) -> Result<()> {
    portfolio.restore()
}

/// Deletes the private copy of the backup read last.
#[command(async)]
pub fn forget_backup(portfolio: State<'_, Portfolio>) {
    portfolio.forget_prepared();
}

fn automatic(portfolio: &Portfolio) -> Result<AutomaticBackups> {
    let folder = portfolio.folder()?;
    Ok(AutomaticBackups::of(&store_file::database(folder)))
}
