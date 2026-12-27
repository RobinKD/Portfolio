//! The open portfolio, shared by the commands.

use std::{
    fmt,
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::civil::Date;
use portfolio_core::{Backup, Store};

use crate::{ApiError, data::Comparison, store_file};

type Result<T> = std::result::Result<T, ApiError>;

/// The open portfolio, or the reason why it could not be opened, which every command then returns.
pub struct Portfolio {
    store: Mutex<Result<Store>>,
    /// Folder of the database, unless it is in memory.
    folder: Option<PathBuf>,
    /// Backup that was read and shown, and waits for the confirmation of the user.
    pending: Mutex<Option<Backup>>,
    today: fn() -> Date,
    demo: bool,
}

impl fmt::Debug for Portfolio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Portfolio").finish_non_exhaustive()
    }
}

impl Portfolio {
    /// `today` gives the last day of the periods that end now.
    #[must_use]
    pub fn new(store: Result<Store>, today: fn() -> Date) -> Self {
        Self {
            store: Mutex::new(store),
            folder: None,
            pending: Mutex::new(None),
            today,
            demo: false,
        }
    }

    /// Opens the database of the folder, which can then be backed up and restored.
    #[must_use]
    pub fn in_folder(folder: PathBuf, today: fn() -> Date) -> Self {
        Self {
            store: Mutex::new(store_file::open(&folder)),
            folder: Some(folder),
            ..Self::new(Err(ApiError::StoreUnavailable), today)
        }
    }

    /// Fictitious data in memory, shown as such.
    #[must_use]
    pub fn demo(today: fn() -> Date) -> Self {
        Self {
            demo: true,
            ..Self::new(crate::demo::store(today()), today)
        }
    }

    pub(crate) fn is_demo(&self) -> bool {
        self.demo
    }

    pub(crate) fn today(&self) -> Date {
        (self.today)()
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

    /// Reads a backup and keeps it for [`Self::restore`].
    pub(crate) fn prepare(&self, source: impl Read) -> Result<Comparison> {
        let workspace = store_file::workspace(self.folder()?);
        let workspace = workspace.map_err(|_| ApiError::StoreUnavailable)?;
        let backup = Backup::read(source, &workspace).map_err(ApiError::from_backup)?;
        let comparison = Comparison {
            backup: backup.summary().into(),
            // A portfolio that cannot be read can still be replaced.
            current: self.with(|store| Ok(store.summary()?)).ok().map(Into::into),
        };
        *lock(&self.pending) = Some(backup);
        Ok(comparison)
    }

    pub(crate) fn forget_prepared(&self) {
        *lock(&self.pending) = None;
    }

    /// Replaces the portfolio by the prepared backup. After a failure, both are as they were.
    pub(crate) fn restore(&self) -> Result<()> {
        let folder = self.folder()?;
        let mut pending = lock(&self.pending);
        let backup = pending
            .as_ref()
            .ok_or(ApiError::NotFound { entity: "backup" })?;
        // Held to the end, so that no other command writes to a portfolio about to be replaced.
        let mut store = lock(&self.store);
        *store = Ok(store_file::restore(folder, backup)?);
        *pending = None;
        Ok(())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
