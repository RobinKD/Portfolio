//! Checking the alerts on Linux. While the window is open, `open` does. While it is closed, a timer of
//! the user's systemd starts this program about every hour, without a window. It shows what fired as a
//! notification of the desktop, then ends.

mod bus;
pub mod open;
mod timer;

use std::{
    env,
    fs::{File, TryLockError},
    mem,
    path::{Path, PathBuf},
    thread,
};

use jiff::ZonedDateTime;
use portfolio_market::Client;
use tauri::Config;

use crate::background::{self, Checked, Schedule as _, TIME_LIMIT};

pub use timer::{Program, Timer};

/// Option to check the alerts once without a window.
pub(crate) const CHECK_OPTION: &str = "--check-alerts";

/// How a check ended, as the exit code of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Outcome {
    /// Everything that fired was told, or the window is open and checks by itself.
    Checked = 0,
    /// The portfolio could not be read or written.
    Failed = 1,
    /// Something fired and no notification could be shown: it waits in the overview.
    Untold = 2,
    /// The checks are off, or no alert is left.
    Useless = 3,
}

/// What the Tauri configuration says of this application, which the pre-releases change.
#[derive(Debug, Clone)]
pub struct Application {
    pub identifier: String,
    pub name: String,
    /// Name of the program, of its desktop entry and of its icon.
    pub binary: String,
}

impl Application {
    pub(crate) fn new(config: &Config) -> Self {
        let binary = config.main_binary_name.as_deref();
        Self {
            identifier: config.identifier.clone(),
            name: config.product_name.clone().unwrap_or_default(),
            binary: binary.unwrap_or("portfolio").to_owned(),
        }
    }
}

/// Checks the alerts of this user, for the option of the command line.
pub(crate) fn check_once(application: Application) -> Outcome {
    // The one Tauri gives to the window.
    let Some(data) = base_folder("XDG_DATA_HOME", ".local/share") else {
        return Outcome::Failed;
    };
    let folder = data.join(&application.identifier);
    let timer = Timer::of_user(application);
    check_alerts(&folder, &Client::default(), ZonedDateTime::now, &timer)
}

/// Checks the alerts of the portfolio in the folder and shows those that fire. If the next checks are
/// useless, ends them.
pub fn check_alerts(
    folder: &Path,
    client: &Client,
    now: fn() -> ZonedDateTime,
    timer: &Timer,
) -> Outcome {
    let Ok(opened) = File::open(folder) else {
        return Outcome::Useless;
    };
    if is_window_open(&opened) {
        return Outcome::Checked;
    }
    let is_stopped = || is_window_open(&opened);
    match background::check(folder, client, now, TIME_LIMIT, &is_stopped) {
        Checked::Useless => {
            // Unless the user has just opened the application, and may have turned the checks on.
            if !is_window_open(&opened) {
                // A timer that stays finds nothing to do either.
                let _ = timer.stop();
            }
            Outcome::Useless
        }
        Checked::Failed => Outcome::Failed,
        Checked::Done(notices) if notices.alerts.is_empty() => Outcome::Checked,
        Checked::Done(notices) => match timer.show(&notices) {
            Ok(()) => Outcome::Checked,
            Err(_) => Outcome::Untold,
        },
    }
}

/// Tells the checks, as long as this process lives, that the window is open. The lock is on the
/// folder of the portfolio: no file is created.
pub fn show_open(folder: &Path) {
    let folder = folder.to_owned();
    // A check holds its own lock for a moment only, but the window never waits for it.
    thread::spawn(move || {
        if let Ok(folder) = File::open(folder)
            && folder.lock_shared().is_ok()
        {
            // The system releases it with the process, however that ends.
            mem::forget(folder);
        }
    });
}

/// Another check at the same moment counts as a window: one of them goes on.
fn is_window_open(folder: &File) -> bool {
    match folder.try_lock() {
        Ok(()) => {
            let _ = folder.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        // This file system has no locks: an alert is only told once even so.
        Err(TryLockError::Error(_)) => false,
    }
}

/// A folder of the user, where the variable says or at its usual place.
fn base_folder(variable: &str, usual: &str) -> Option<PathBuf> {
    chosen_folder(variable).or_else(|| Some(env::home_dir()?.join(usual)))
}

fn chosen_folder(variable: &str) -> Option<PathBuf> {
    let chosen = env::var_os(variable).map(PathBuf::from);
    chosen.filter(|folder| folder.is_absolute())
}
