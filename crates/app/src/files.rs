//! Files the user chooses in a dialog of the system. The interface never sees their path.

use std::{fmt, fs::File, io::Read};

use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::ApiError;

type Result<T> = std::result::Result<T, ApiError>;

/// Asks the user for a file. `None` means that they cancelled.
pub trait FileChooser: Send + Sync {
    /// Where to write a new file, with a name to propose.
    fn target(&self, title: &str, name: &str) -> Option<FilePath>;
    /// Which file to read.
    fn source(&self, title: &str) -> Option<FilePath>;
}

/// The chooser the commands use.
pub struct Files(pub Box<dyn FileChooser>);

impl fmt::Debug for Files {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Files").finish_non_exhaustive()
    }
}

/// Dialogs of the desktop, or Android's document picker, which needs no permission on the storage.
pub struct SystemChooser<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> FileChooser for SystemChooser<R> {
    fn target(&self, title: &str, name: &str) -> Option<FilePath> {
        let dialog = self.0.dialog().file().set_title(title).set_file_name(name);
        dialog.blocking_save_file()
    }

    fn source(&self, title: &str) -> Option<FilePath> {
        self.0.dialog().file().set_title(title).blocking_pick_file()
    }
}

/// Writes the content to the chosen file, which appears only once it is complete.
#[cfg(not(target_os = "android"))]
pub fn write<R: Runtime>(
    _app: &AppHandle<R>,
    target: FilePath,
    mut content: impl Read,
) -> Result<()> {
    let target = target.into_path().map_err(|_| ApiError::FileNotWritten)?;
    let written = portfolio_core::replace_file(&target, |file| {
        std::io::copy(&mut content, file)?;
        Ok(())
    });
    written.map_err(|_| ApiError::FileNotWritten)
}

/// Writes the content to the chosen document. Android has already created it, and an application
/// can't replace it in one step: after a failure, it is emptied, so that nobody takes it for a
/// backup. If the application is killed meanwhile, a restore refuses the incomplete file.
#[cfg(target_os = "android")]
pub fn write<R: Runtime>(
    app: &AppHandle<R>,
    target: FilePath,
    mut content: impl Read,
) -> Result<()> {
    use tauri_plugin_fs::{FsExt, OpenOptions};

    let mut options = OpenOptions::new();
    options.write(true).truncate(true);
    let file = app.fs().open(target, options);
    let mut file = file.map_err(|_| ApiError::FileNotWritten)?;
    std::io::copy(&mut content, &mut file).map_err(|_| {
        let _ = file.set_len(0);
        ApiError::FileNotWritten
    })?;
    // Not every provider of documents can do this.
    let _ = file.sync_all();
    Ok(())
}

#[cfg(not(target_os = "android"))]
pub fn open<R: Runtime>(_app: &AppHandle<R>, source: FilePath) -> Result<File> {
    let source = source.into_path().map_err(|_| ApiError::FileUnreadable)?;
    // Opening a pipe would wait for its other end.
    match std::fs::metadata(&source) {
        Ok(metadata) if metadata.is_file() => {
            File::open(source).map_err(|_| ApiError::FileUnreadable)
        }
        _ => Err(ApiError::FileUnreadable),
    }
}

#[cfg(target_os = "android")]
pub fn open<R: Runtime>(app: &AppHandle<R>, source: FilePath) -> Result<File> {
    use tauri_plugin_fs::{FsExt, OpenOptions};

    let mut options = OpenOptions::new();
    options.read(true);
    let file = app.fs().open(source, options);
    file.map_err(|_| ApiError::FileUnreadable)
}
