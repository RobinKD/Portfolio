//! The only page the interface can open outside the application, in the browser of the user.
//!
//! The interface never names an address. On Android, `MainActivity` opens the page instead.

use std::fmt;
#[cfg(not(target_os = "android"))]
use std::{
    env,
    ffi::OsString,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use tauri::{State, command};

use crate::ApiError;

/// Its index of the stock market. The application itself never contacts this site.
const FEAR_AND_GREED: &str = "https://edition.cnn.com/markets/fear-and-greed";

/// What an AppImage adds for itself besides its folders.
#[cfg(not(target_os = "android"))]
const OF_APPIMAGE: [&str; 4] = ["APPIMAGE", "ARGV0", "OWD", "GTK_THEME"];

/// Opens an address, and tells whether something did.
type Open = dyn Fn(&str) -> bool + Send + Sync;

/// What opens the addresses.
pub struct Browser(pub Box<Open>);

impl fmt::Debug for Browser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Browser").finish_non_exhaustive()
    }
}

#[cfg(target_os = "android")]
pub fn browser() -> Browser {
    Browser(Box::new(|_| false))
}

/// The one of the desktop, through the first of these programs that works.
#[cfg(not(target_os = "android"))]
pub fn browser() -> Browser {
    const PROGRAMS: [&[&str]; 2] = [&["xdg-open"], &["gio", "open"]];
    Browser(Box::new(|address| {
        PROGRAMS.iter().any(|program| start(program, address))
    }))
}

/// Waits one second for a failure and no longer: the program can last as long as the browser.
#[cfg(not(target_os = "android"))]
fn start(program: &[&str], address: &str) -> bool {
    let [name, options @ ..] = program else {
        return false;
    };
    let mut command = Command::new(name);
    command.args(options).arg(address);
    command.stdin(Stdio::null()).stdout(Stdio::null());
    if let Some(folder) = env::var_os("APPDIR") {
        // Its current folder is inside the image, which could not be released before the browser ends.
        command.current_dir("/");
        for (name, value) in without_appimage(Path::new(&folder), env::vars_os()) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
    let Ok(mut child) = command.stderr(Stdio::null()).spawn() else {
        return false;
    };
    for _ in 0..20 {
        if let Ok(Some(status)) = child.try_wait() {
            return status.success();
        }
        thread::sleep(Duration::from_millis(50));
    }
    // Otherwise it would stay in the list of processes once it has ended.
    thread::spawn(move || child.wait());
    true
}

/// The variables to change, or to remove, for a program of the system. An AppImage points several of
/// them, such as `LD_LIBRARY_PATH`, to its own libraries, with which a browser may not start.
#[cfg(not(target_os = "android"))]
fn without_appimage(
    folder: &Path,
    variables: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    // Every path would be in it.
    if folder.parent().is_none() {
        return Vec::new();
    }
    let change = |(name, value): (OsString, OsString)| {
        if OF_APPIMAGE.iter().any(|&other| name == other) {
            return Some((name, None));
        }
        let is_inside = |path: &Path| path.starts_with(folder);
        if !env::split_paths(&value).any(|path| is_inside(&path)) {
            return None;
        }
        // An empty part would stand for the current folder.
        let kept = env::split_paths(&value)
            .filter(|path| !is_inside(path) && !path.as_os_str().is_empty());
        let kept = env::join_paths(kept).ok();
        Some((name, kept.filter(|kept| !kept.is_empty())))
    };
    variables.filter_map(change).collect()
}

#[command(async)]
pub fn open_fear_and_greed(browser: State<'_, Browser>) -> Result<(), ApiError> {
    (browser.0)(FEAR_AND_GREED)
        .then_some(())
        .ok_or(ApiError::NoBrowser)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_failing_program_is_told() {
        assert!(!start(&["no-such-program"], FEAR_AND_GREED));
        assert!(!start(&["false"], FEAR_AND_GREED));
        assert!(start(&["true"], FEAR_AND_GREED));
        // Still running, like some browsers.
        assert!(start(&["sh", "-c", "sleep 2"], FEAR_AND_GREED));
    }

    /// The variables are those seen in the AppImage of 0.1.0-dev.14.
    #[test]
    fn a_program_of_the_system_gets_nothing_of_the_appimage() {
        let changed = |folder: &str, variables: &[(&str, &str)]| {
            let variables = variables.iter();
            let variables = variables.map(|&(name, value)| (name.into(), value.into()));
            without_appimage(Path::new(folder), variables)
        };
        let variables = [
            ("APPDIR", "/tmp/.mount_a"),
            ("APPIMAGE", "/home/me/a.AppImage"),
            ("GTK_THEME", "Adwaita:light"),
            ("GTK_PATH", "/tmp/.mount_a//usr/lib/gtk-3.0"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_a/usr/lib/:/tmp/.mount_a/lib/:",
            ),
            (
                "PATH",
                "/tmp/.mount_a/usr/bin/:/tmp/.mount_abc/bin:/usr/bin",
            ),
            ("PYTHONHOME", "/tmp/.mount_a/usr/"),
            ("DISPLAY", ":0"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
            ("XDG_DATA_DIRS", "/tmp/.mount_a/usr/share::/usr/share"),
        ];
        let expected = [
            ("APPDIR", None),
            ("APPIMAGE", None),
            ("GTK_THEME", None),
            ("GTK_PATH", None),
            ("LD_LIBRARY_PATH", None),
            ("PATH", Some("/tmp/.mount_abc/bin:/usr/bin")),
            ("PYTHONHOME", None),
            ("XDG_DATA_DIRS", Some("/usr/share")),
        ];
        let expected = expected.map(|(name, value)| (name.into(), value.map(Into::into)));
        assert_eq!(changed("/tmp/.mount_a", &variables), expected);
        for folder in ["", "/"] {
            assert_eq!(changed(folder, &variables), []);
        }
    }
}
