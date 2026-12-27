//! Files that are either complete or absent.

use std::{fs::File, path::Path};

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
    // The new name survives a power cut once the folder is written too. Not every file system can
    // do this on demand, and the file is complete either way.
    let _ = File::open(folder).and_then(|folder| folder.sync_all());
    Ok(())
}

pub(crate) fn folder_of(file: &Path) -> &Path {
    match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}
