//! Location and access rights of the database file and of temporary copies.

use std::{
    fs::{self, DirBuilder, OpenOptions, Permissions, set_permissions},
    io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use portfolio_core::{Backup, Store};

use crate::ApiError;

const FILE_NAME: &str = "portfolio.db";
const WORKSPACE_NAME: &str = "temporary";

/// Opens the database of the folder, creating both if needed. Only their owner can read them. The
/// content of a file that cannot be opened is left as it is.
pub fn open(folder: &Path) -> Result<Store, ApiError> {
    let file = database(folder);
    make_private(folder, &file).map_err(|_| ApiError::StoreUnavailable)?;
    // What a killed process left there.
    let _ = fs::remove_dir_all(folder.join(WORKSPACE_NAME));
    Ok(Store::open(file, Box::new(Timestamp::now))?)
}

/// Replaces the portfolio of the folder, even one that cannot be opened.
pub fn restore(folder: &Path, backup: &Backup) -> Result<Store, ApiError> {
    let file = database(folder);
    make_private(folder, &file).map_err(|_| ApiError::StoreUnavailable)?;
    Ok(Store::restore(&file, backup, Box::new(Timestamp::now))?)
}

pub fn database(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

/// Private folder for copies that are only needed for a moment.
pub fn workspace(folder: &Path) -> io::Result<PathBuf> {
    let workspace = folder.join(WORKSPACE_NAME);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&workspace)?;
    Ok(workspace)
}

fn make_private(folder: &Path, file: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    set_permissions(folder, Permissions::from_mode(0o700))?;
    // Created here rather than by SQLite, so that it is never readable by others. SQLite gives its
    // temporary files the same mode.
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(file)?;
    set_permissions(file, Permissions::from_mode(0o600))
}
