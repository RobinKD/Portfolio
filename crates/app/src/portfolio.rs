//! The open portfolio, shared by the commands.

use std::{
    fmt,
    fs::File,
    io::{self, Read},
    mem,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
};

use age::secrecy::SecretString;
use jiff::{SignedDuration, ZonedDateTime, civil::Date};
use portfolio_core::{Backup, Change, Merge, Store};
use serde::Deserialize;
use tauri_plugin_dialog::FilePath;
use tempfile::NamedTempFile;

use crate::{
    ApiError, data::Comparison, import_commands::Import, merge_commands::MergeData, password,
    store_file,
};

type Result<T> = std::result::Result<T, ApiError>;

/// More than the largest backup takes once encrypted.
const MAX_ENCRYPTED_SIZE: u64 = 300 << 20;

/// How far ahead of this one the clock of another device can be.
const CLOCK_TOLERANCE: SignedDuration = SignedDuration::from_mins(5);

/// What the last file chosen by the user gave.
enum Pending {
    Nothing,
    /// A private copy of an encrypted file, to try several passwords.
    Locked(NamedTempFile),
    /// Read and shown, it waits for the confirmation, which names its number.
    Ready(u32, Backup),
    /// What merging it would change, for the user to look at.
    Previewed(u32, Backup, Merge),
    /// What merging it changed.
    Merged(u32, Merge),
}

/// Another installation on this computer whose data can be copied.
#[derive(Debug, Clone, Deserialize)]
pub struct OtherInstallation {
    pub name: String,
    /// Tauri identifier, which is the name of its data folder next to the one of this application.
    pub identifier: String,
}

/// The open portfolio, or the reason why it could not be opened, which every command then returns.
pub struct Portfolio {
    store: Mutex<Result<Store>>,
    /// Folder of the database, unless it is in memory.
    folder: Option<PathBuf>,
    other: Option<OtherInstallation>,
    pending: Mutex<Pending>,
    import: Mutex<Option<Import>>,
    /// What the last synchronisation changed, with its number.
    received: Mutex<Option<(u32, Merge)>>,
    /// How often a backup replaced the portfolio.
    restores: AtomicU32,
    /// The last number given to a backup or to the plan of an import.
    last_number: AtomicU32,
    now: fn() -> ZonedDateTime,
    demo: bool,
}

impl fmt::Debug for Portfolio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Portfolio").finish_non_exhaustive()
    }
}

impl Portfolio {
    /// `now` is in the time zone of the user, and its day is the last one of the periods that end now.
    #[must_use]
    pub fn new(store: Result<Store>, now: fn() -> ZonedDateTime) -> Self {
        Self {
            store: Mutex::new(store),
            folder: None,
            other: None,
            pending: Mutex::new(Pending::Nothing),
            import: Mutex::new(None),
            received: Mutex::new(None),
            restores: AtomicU32::new(0),
            last_number: AtomicU32::new(0),
            now,
            demo: false,
        }
    }

    /// Opens the database of the folder, which can then be backed up and restored.
    #[must_use]
    pub fn in_folder(folder: PathBuf, now: fn() -> ZonedDateTime) -> Self {
        Self {
            store: Mutex::new(store_file::open(&folder)),
            folder: Some(folder),
            ..Self::new(Err(ApiError::StoreUnavailable), now)
        }
    }

    /// Allows copying the data of another installation.
    #[must_use]
    pub fn with_other(mut self, other: Option<OtherInstallation>) -> Self {
        self.other = other;
        self
    }

    /// Fictitious data in memory, shown as such.
    #[must_use]
    pub fn demo(now: fn() -> ZonedDateTime) -> Self {
        Self {
            demo: true,
            ..Self::new(crate::demo::store(now().date()), now)
        }
    }

    pub(crate) fn is_demo(&self) -> bool {
        self.demo
    }

    pub(crate) fn now(&self) -> ZonedDateTime {
        (self.now)()
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn clock(&self) -> fn() -> ZonedDateTime {
        self.now
    }

    pub(crate) fn today(&self) -> Date {
        self.now().date()
    }

    pub(crate) fn with<T>(&self, action: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        // A panic cannot leave a half-made change: the database rolls it back.
        match &mut *lock(&self.store) {
            Ok(store) => action(store),
            Err(error) => Err(error.clone()),
        }
    }

    /// Folder of the database, for what the demo cannot do.
    pub(crate) fn folder(&self) -> Result<&Path> {
        if self.demo {
            return Err(ApiError::Demo);
        }
        self.folder.as_deref().ok_or(ApiError::StoreUnavailable)
    }

    /// Name and database of the other installation, if it has one.
    pub(crate) fn other(&self) -> Result<Option<(&str, PathBuf)>> {
        let folder = self.folder()?;
        Ok(self.other.as_ref().and_then(|other| {
            let database = store_file::database(&folder.with_file_name(&other.identifier));
            database
                .is_file()
                .then_some((other.name.as_str(), database))
        }))
    }

    /// Whether the file is in the data folder of an installation. A backup written over an open
    /// database would take its place, and later changes would go to a file without a name.
    pub(crate) fn holds(&self, target: &FilePath) -> bool {
        let Some(own) = &self.folder else {
            return false;
        };
        let target = target.clone().into_path().ok();
        let Some(target) = target.and_then(|path| path.parent()?.canonicalize().ok()) else {
            return false;
        };
        let other = self.other.as_ref();
        let other = other.map(|other| own.with_file_name(&other.identifier));
        [Some(own.clone()), other]
            .into_iter()
            .flatten()
            .filter_map(|folder| folder.canonicalize().ok())
            .any(|folder| target.starts_with(folder))
    }

    /// Reads a backup and keeps it for [`Self::restore`]. An encrypted one is kept for
    /// [`Self::unlock`], with [`ApiError::PasswordNeeded`].
    pub(crate) fn prepare(&self, source: File) -> Result<Comparison> {
        let unreadable = |_| ApiError::FileUnreadable;
        let workspace = self.workspace()?;
        // Copied first, because a document of Android can't always be read twice.
        let mut copy = NamedTempFile::new_in(&workspace).map_err(unreadable)?;
        let mut source = source.take(MAX_ENCRYPTED_SIZE);
        if io::copy(&mut source, &mut copy).map_err(unreadable)? == MAX_ENCRYPTED_SIZE {
            return Err(ApiError::BackupTooLarge);
        }
        let content = copy.reopen().map_err(unreadable)?;
        if password::is_encrypted(&content).map_err(unreadable)? {
            *lock(&self.pending) = Pending::Locked(copy);
            return Err(ApiError::PasswordNeeded);
        }
        let content = copy.reopen().map_err(unreadable)?;
        self.keep(Backup::read(content, &workspace))
    }

    /// Reads the encrypted backup. After a wrong password, another can be tried.
    pub(crate) fn unlock(&self, password: SecretString) -> Result<Comparison> {
        let file = match &*lock(&self.pending) {
            Pending::Locked(file) => file.reopen().map_err(|_| ApiError::FileUnreadable)?,
            _ => return Err(ApiError::NotFound { entity: "backup" }),
        };
        let content = password::decrypt(file, password)?;
        self.keep(Backup::read(content, &self.workspace()?))
    }

    /// Reads the data of the other installation, like a backup.
    pub(crate) fn prepare_other(&self) -> Result<Comparison> {
        let missing = ApiError::NotFound { entity: "backup" };
        let (_, database) = self.other()?.ok_or(missing)?;
        self.keep(Backup::of_database(&database, &self.workspace()?))
    }

    fn keep(&self, backup: portfolio_core::Result<Backup>) -> Result<Comparison> {
        let backup = backup.map_err(ApiError::from_backup)?;
        let id = self.next_number();
        let comparison = Comparison {
            id,
            backup: backup.summary().into(),
            // A portfolio that cannot be read can still be replaced.
            current: self.with(|store| Ok(store.summary()?)).ok().map(Into::into),
        };
        *lock(&self.pending) = Pending::Ready(id, backup);
        Ok(comparison)
    }

    /// A number that no other backup and no other plan had.
    pub(crate) fn next_number(&self) -> u32 {
        self.last_number.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// The file being imported. Commands that also need the store take this first.
    pub(crate) fn import(&self) -> MutexGuard<'_, Option<Import>> {
        lock(&self.import)
    }

    /// Whether a file to import, to restore or to merge is open, until the user decides or closes it.
    #[cfg(target_os = "linux")]
    pub(crate) fn is_receiving(&self) -> bool {
        let is_prepared = !matches!(
            &*lock(&self.pending),
            Pending::Nothing | Pending::Merged(..)
        );
        is_prepared || self.import().is_some()
    }

    /// How often a backup replaced the portfolio. It only changes while the store is locked.
    pub(crate) fn restores(&self) -> u32 {
        self.restores.load(Ordering::Relaxed)
    }

    pub(crate) fn forget_prepared(&self) {
        *lock(&self.pending) = Pending::Nothing;
    }

    /// Replaces the portfolio by the prepared backup with this number, and never by one read since.
    /// After a failure, both are as they were.
    pub(crate) fn restore(&self, id: u32) -> Result<()> {
        let folder = self.folder()?;
        let mut pending = lock(&self.pending);
        let backup = match &*pending {
            Pending::Ready(ready, backup) | Pending::Previewed(ready, backup, _)
                if *ready == id =>
            {
                backup
            }
            _ => return Err(ApiError::NotFound { entity: "backup" }),
        };
        // Held to the end, so that no other command writes to a portfolio about to be replaced.
        let mut store = lock(&self.store);
        *store = Ok(store_file::restore(folder, backup)?);
        self.restores.fetch_add(1, Ordering::Relaxed);
        *pending = Pending::Nothing;
        Ok(())
    }

    /// What merging the prepared backup with this number would change now.
    pub(crate) fn preview_merge(&self, id: u32) -> Result<MergeData> {
        let mut pending = lock(&self.pending);
        let backup = match mem::replace(&mut *pending, Pending::Nothing) {
            Pending::Ready(ready, backup) | Pending::Previewed(ready, backup, _) if ready == id => {
                backup
            }
            other => {
                *pending = other;
                return Err(ApiError::NotFound { entity: "backup" });
            }
        };
        match self.with(|store| store.preview_merge(&backup).map_err(from_merge)) {
            Ok(merge) => {
                let data = (&merge).into();
                *pending = Pending::Previewed(id, backup, merge);
                Ok(data)
            }
            Err(error) => {
                *pending = Pending::Ready(id, backup);
                Err(error)
            }
        }
    }

    /// Reads the changes of the last preview or merge of the backup with this number.
    pub(crate) fn merge_changes<T>(&self, id: u32, read: impl FnOnce(&[Change]) -> T) -> Result<T> {
        match &*lock(&self.pending) {
            Pending::Previewed(ready, _, merge) | Pending::Merged(ready, merge) if *ready == id => {
                return Ok(read(&merge.changes));
            }
            _ => {}
        }
        self.with_received(id, |merge| read(&merge.changes))
    }

    fn with_received<T>(&self, id: u32, read: impl FnOnce(&Merge) -> T) -> Result<T> {
        match &*lock(&self.received) {
            Some((number, merge)) if *number == id => Ok(read(merge)),
            _ => Err(ApiError::NotFound { entity: "backup" }),
        }
    }

    /// Writes a complete copy, and returns how often the portfolio was replaced before.
    pub(crate) fn copy_to(&self, target: &Path) -> Result<u32> {
        self.with(|store| {
            store.back_up(target)?;
            Ok(self.restores())
        })
    }

    /// Merges the portfolio of another device, which has received a copy of this one. If a backup was
    /// restored since that copy, merging would bring back what the user has just replaced.
    pub(crate) fn merge_received(&self, backup: &Backup, restores: u32) -> Result<u32> {
        let database = store_file::database(self.folder()?);
        let merge = self.with(|store| {
            if self.restores() != restores {
                return Err(ApiError::ReplacedMeanwhile);
            }
            store
                .merge(&database, backup)
                .map_err(|error| match from_merge(error) {
                    ApiError::BackupDamaged => ApiError::PeerData,
                    error => error,
                })
        })?;
        let id = self.next_number();
        *lock(&self.received) = Some((id, merge));
        Ok(id)
    }

    /// What the last synchronisation changed, if it has this number.
    pub(crate) fn received_merge(&self, id: u32) -> Result<MergeData> {
        // An edit made just now on a device whose clock is a little ahead is nothing to worry about.
        let limit = self.now().timestamp().saturating_add(CLOCK_TOLERANCE);
        self.with_received(id, |merge| {
            let is_wrong = merge.ahead.zip(limit.ok());
            let is_wrong = is_wrong.is_none_or(|(ahead, limit)| ahead > limit);
            MergeData::from(merge).without_clock_unless(is_wrong)
        })
    }

    /// Merges the backup of the last preview into the portfolio. After a failure, both are as they
    /// were.
    pub(crate) fn merge(&self, id: u32) -> Result<MergeData> {
        let database = store_file::database(self.folder()?);
        let mut pending = lock(&self.pending);
        let backup = match &*pending {
            Pending::Previewed(ready, backup, _) if *ready == id => backup,
            _ => return Err(ApiError::NotFound { entity: "backup" }),
        };
        let merge = self.with(|store| store.merge(&database, backup).map_err(from_merge))?;
        let data = (&merge).into();
        *pending = Pending::Merged(id, merge);
        Ok(data)
    }

    /// Private folder for temporary copies.
    pub(crate) fn workspace(&self) -> Result<PathBuf> {
        let workspace = store_file::workspace(self.folder()?);
        workspace.map_err(|_| ApiError::StoreUnavailable)
    }
}

/// The open portfolio was already read: only the backup can hold what no application writes.
fn from_merge(error: portfolio_core::Error) -> ApiError {
    match error {
        portfolio_core::Error::Corrupt { .. } => ApiError::BackupDamaged,
        error => error.into(),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
