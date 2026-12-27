//! Location and access rights of the database file.

use std::{
    fs::{DirBuilder, OpenOptions, Permissions, set_permissions},
    io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

use jiff::Timestamp;
use portfolio_core::Store;

use crate::ApiError;

const FILE_NAME: &str = "portfolio.db";

/// Opens the database of the folder, creating both if needed. Only their owner can read them. The
/// content of a file that cannot be opened is left as it is.
pub fn open(folder: &Path) -> Result<Store, ApiError> {
    let file = folder.join(FILE_NAME);
    make_private(folder, &file).map_err(|_| ApiError::StoreUnavailable)?;
    Ok(Store::open(file, Box::new(Timestamp::now))?)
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
