//! Files that are either complete or absent.

use std::{
    fs::{self, File},
    path::Path,
};

use tempfile::NamedTempFile;

use crate::Result;

const PARTIAL_PREFIX: &str = ".portfolio-";
const PARTIAL_SUFFIX: &str = ".partial";

/// Creates or replaces a file in one step, readable by its owner only. `fill` writes a temporary
/// file next to it, which takes its name once the content is on the disk. After a failure, the
/// target is as it was.
pub fn replace_file(
    target: &Path,
    fill: impl FnOnce(&mut NamedTempFile) -> Result<()>,
) -> Result<()> {
    let folder = folder_of(target);
    let mut partial = tempfile::Builder::new()
        .prefix(PARTIAL_PREFIX)
        .suffix(PARTIAL_SUFFIX)
        .tempfile_in(folder)?;
    fill(&mut partial)?;
    partial.as_file().sync_all()?;
    partial.persist(target).map_err(|error| error.error)?;
    sync_folder(folder);
    Ok(())
}

/// A new name survives a power cut once its folder is written too. Not every file system can do
/// this on demand, and the files are complete either way.
pub(crate) fn sync_folder(folder: &Path) {
    let _ = File::open(folder).and_then(|folder| folder.sync_all());
}

/// Deletes what a killed [`replace_file`] left in the folder.
pub(crate) fn remove_partials(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let is_partial = name
            .to_str()
            // SQLite adds a journal next to the file it writes.
            .map(|name| name.strip_suffix("-journal").unwrap_or(name))
            .is_some_and(|name| name.starts_with(PARTIAL_PREFIX) && name.ends_with(PARTIAL_SUFFIX));
        if is_partial && entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

pub(crate) fn folder_of(file: &Path) -> &Path {
    match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}
