//! Commands to back up, exchange and restore the whole portfolio.

use std::fs::File;

use age::secrecy::SecretString;
use portfolio_core::AutomaticBackups;
use tauri::{AppHandle, Runtime, State, command};
use tempfile::NamedTempFile;

use crate::{
    ApiError, Portfolio,
    data::{AutomaticBackupData, Comparison},
    files::{self, Files},
    password, store_file,
};

type Result<T> = std::result::Result<T, ApiError>;

/// Writes a backup to a file the user chooses, encrypted if there is a password. `false` means that
/// they cancelled.
#[command(async)]
pub fn export_backup<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    chooser: State<'_, Files>,
    title: &str,
    password: Option<String>,
) -> Result<bool> {
    let password = password.map(SecretString::from);
    let workspace = portfolio.workspace()?;
    // Nothing to export: say so before asking for a file.
    portfolio.with(|_| Ok(()))?;
    let suffix = if password.is_some() { ".age" } else { "" };
    let name = format!("portfolio-{}.portfolio-backup{suffix}", portfolio.today());
    let Some(target) = chooser.0.target(title, &name) else {
        return Ok(false);
    };
    if portfolio.holds(&target) {
        return Err(ApiError::FileNotWritten);
    }
    let unavailable = |_| ApiError::StoreUnavailable;
    let copy = NamedTempFile::new_in(&workspace).map_err(unavailable)?;
    portfolio.with(|store| Ok(store.back_up(copy.path())?))?;
    let content = File::open(copy.path()).map_err(unavailable)?;
    if let Some(password) = password {
        let encrypted = NamedTempFile::new_in(&workspace).map_err(unavailable)?;
        password::encrypt(content, &encrypted, password)?;
        files::write(&app, target, encrypted.reopen().map_err(unavailable)?)?;
    } else {
        files::write(&app, target, content)?;
    }
    Ok(true)
}

/// Reads a backup from a file the user chooses, to compare it with the current portfolio before
/// [`restore_backup`]. `None` means that they cancelled; after [`ApiError::PasswordNeeded`],
/// [`unlock_backup`] reads the same file.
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

/// Reads the encrypted file chosen last, like [`import_backup`].
#[command(async)]
pub fn unlock_backup(portfolio: State<'_, Portfolio>, password: String) -> Result<Comparison> {
    portfolio.unlock(password.into())
}

/// Name of the other installation whose data can be copied, if there is one.
#[command(async)]
pub fn other_installation(portfolio: State<'_, Portfolio>) -> Result<Option<String>> {
    Ok(portfolio.other()?.map(|(name, _)| name.to_owned()))
}

/// Reads the data of the other installation, like [`import_backup`].
#[command(async)]
pub fn open_other_installation(portfolio: State<'_, Portfolio>) -> Result<Comparison> {
    portfolio.prepare_other()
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

/// Replaces the portfolio by the backup of this [`Comparison`], if no other was read since.
#[command(async)]
pub fn restore_backup(portfolio: State<'_, Portfolio>, id: u32) -> Result<()> {
    portfolio.restore(id)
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
