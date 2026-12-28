//! Backups the application makes by itself before it replaces, upgrades or merges the portfolio.

use std::{
    fs::{self, DirBuilder, File, Permissions},
    io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};

use jiff::{Timestamp, ToSpan, Unit, civil::DateTime, tz::TimeZone};
use rusqlite::{Connection, OpenFlags};

use crate::{
    Error, Result,
    backup::write_copy,
    file::{folder_of, remove_partials, replace_file, sync_folder},
};

const FOLDER: &str = "backups";
const PREFIX: &str = "automatic-";
const EXTENSION: &str = ".portfolio-backup";
/// UTC, with characters every file system accepts. Sorts by time.
const TIME_FORMAT: &str = "%Y-%m-%dT%H-%M-%S.%6fZ";
/// Only the owner can use the folder.
const PRIVATE: u32 = 0o700;
/// Automatic backups to keep.
const KEPT: usize = 10;
/// The last ones of each reason to keep among them: a synchronisation makes one each time it changes
/// something, and must not push out those made before an update or a restore.
const KEPT_OF_EACH_REASON: usize = 2;

/// Why an automatic backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// The portfolio was about to be replaced by a backup.
    Restore,
    /// A new version of the application was about to upgrade the schema.
    Update,
    /// Another portfolio was about to be merged into it.
    Merge,
    /// Events of a file were about to be added.
    Import,
}

impl Reason {
    const ALL: [Self; 4] = [Self::Restore, Self::Update, Self::Merge, Self::Import];

    /// Stable text code, used in the file names.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Restore => "before-restore",
            Self::Update => "before-update",
            Self::Merge => "before-merge",
            Self::Import => "before-import",
        }
    }
}

/// One automatic backup, known by its file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomaticBackup {
    pub time: Timestamp,
    pub reason: Reason,
}

impl AutomaticBackup {
    #[must_use]
    pub fn name(&self) -> String {
        format!(
            "{PREFIX}{}-{}{EXTENSION}",
            file_time(self.time),
            self.reason.code()
        )
    }

    /// Reads a file name, if it is exactly one that [`Self::name`] gives.
    fn from_name(name: &str) -> Option<Self> {
        let stem = name.strip_prefix(PREFIX)?.strip_suffix(EXTENSION)?;
        let (time, reason) = Reason::ALL.into_iter().find_map(|reason| {
            let time = stem.strip_suffix(reason.code())?.strip_suffix('-')?;
            Some((time, reason))
        })?;
        let time = DateTime::strptime(TIME_FORMAT, time).ok()?;
        let time = TimeZone::UTC.to_timestamp(time).ok()?;
        Some(Self { time, reason }).filter(|backup| backup.name() == name)
    }
}

/// The automatic backups of a database, in a folder next to it.
#[derive(Debug, Clone)]
pub struct AutomaticBackups {
    folder: PathBuf,
}

impl AutomaticBackups {
    #[must_use]
    pub fn of(database: &Path) -> Self {
        Self {
            folder: folder_of(database).join(FOLDER),
        }
    }

    /// From the newest to the oldest. Other files in the folder are left out.
    pub fn list(&self) -> Result<Vec<AutomaticBackup>> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut backups = Vec::new();
        for entry in entries {
            let entry = entry?;
            let backup = entry.file_name().to_str().map(AutomaticBackup::from_name);
            if let Some(Some(backup)) = backup
                && entry.file_type()?.is_file()
            {
                backups.push(backup);
            }
        }
        backups.sort_by_key(|backup| std::cmp::Reverse((backup.time, backup.reason.code())));
        Ok(backups)
    }

    /// Opens the backup with this file name, to read it.
    pub fn open(&self, name: &str) -> Result<File> {
        let backup = AutomaticBackup::from_name(name).ok_or(Error::NotFound("backup"))?;
        match File::open(self.path(backup)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(Error::NotFound("backup")),
            file => Ok(file?),
        }
    }

    /// Copies the database as other connections see it. The caller holds its write lock, so that
    /// the copy is what the next change replaces.
    pub(crate) fn make(
        &self,
        database: &Path,
        reason: Reason,
        now: Timestamp,
    ) -> Result<AutomaticBackup> {
        self.create_folder()?;
        let mut backup = AutomaticBackup {
            time: now.round(Unit::Microsecond).map_err(|_| Error::Overflow)?,
            reason,
        };
        // Names keep the order in which backups were made, even if the clock went back: otherwise,
        // the next one would push this one out instead of the oldest.
        if let Some(newest) = self.list()?.first()
            && let Ok(after) = newest.time.checked_add(1.microsecond())
        {
            backup.time = backup.time.max(after);
        }
        while self.path(backup).exists() {
            backup.time = backup
                .time
                .checked_add(1.microsecond())
                .map_err(|_| Error::Overflow)?;
        }
        let source = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        write_copy(&source, &self.path(backup))?;
        Ok(backup)
    }

    /// Deletes a backup of a change that did not happen.
    pub(crate) fn discard(&self, backup: AutomaticBackup) {
        // One file too many does no harm.
        let _ = fs::remove_file(self.path(backup));
    }

    /// Deletes the oldest ones beyond [`KEPT`], but never `newest`, even if the clock went back, nor
    /// the last ones of each reason.
    pub(crate) fn prune(&self, newest: AutomaticBackup) {
        let mut others = self.list().unwrap_or_default();
        others.retain(|backup| *backup != newest);
        let mut seen = vec![newest.reason];
        let (spared, others): (Vec<_>, Vec<_>) = others.into_iter().partition(|backup| {
            let newer = seen.iter().filter(|reason| **reason == backup.reason);
            let is_spared = newer.count() < KEPT_OF_EACH_REASON;
            seen.push(backup.reason);
            is_spared
        });
        let excess = spared.into_iter().chain(others).skip(KEPT - 1);
        excess.for_each(|backup| self.discard(backup));
    }

    /// Copies files that cannot be opened as a database, byte for byte. These copies are never
    /// deleted.
    pub(crate) fn set_aside(&self, files: &[PathBuf], now: Timestamp) -> Result<()> {
        self.create_folder()?;
        let folder = tempfile::Builder::new()
            .prefix(&format!("unreadable-{}-", file_time(now)))
            .permissions(Permissions::from_mode(PRIVATE))
            .tempdir_in(&self.folder)?;
        for file in files {
            let Some(name) = file.file_name() else {
                continue;
            };
            let mut source = match File::open(file) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                source => source?,
            };
            replace_file(&folder.path().join(name), |copy| {
                io::copy(&mut source, copy)?;
                Ok(())
            })?;
        }
        // Only now does it stay: an incomplete copy would mislead.
        let _ = folder.keep();
        // The caller then replaces the original: these new folders must not vanish in a power cut.
        sync_folder(&self.folder);
        sync_folder(folder_of(&self.folder));
        Ok(())
    }

    fn create_folder(&self) -> Result<()> {
        DirBuilder::new()
            .recursive(true)
            .mode(PRIVATE)
            .create(&self.folder)?;
        fs::set_permissions(&self.folder, Permissions::from_mode(PRIVATE))?;
        remove_partials(&self.folder)
    }

    fn path(&self, backup: AutomaticBackup) -> PathBuf {
        self.folder.join(backup.name())
    }
}

fn file_time(time: Timestamp) -> String {
    time.strftime(TIME_FORMAT).to_string()
}
