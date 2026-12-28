//! The timer of the user's systemd that starts a check about every hour. It is made of two files and
//! a link, which only exist while the checks are on, and which end by themselves once the program is
//! gone.

use std::{
    env,
    ffi::{OsStr, OsString},
    fmt::Write as _,
    fs::{self, DirBuilder},
    io::{self, ErrorKind, Write as _},
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
};

use portfolio_core::replace_file;

use super::{
    Application, CHECK_OPTION, base_folder,
    bus::{self, Bus},
    chosen_folder,
};
use crate::{ApiError, Notices, background::Schedule};

/// Where Nix keeps its packages, each version in its own folder.
const NIX_STORE: &str = "/nix/store";

/// How an AppImage names its temporary folder if it is not mounted.
const EXTRACTED: &str = "appimage_extracted_";

/// What the service runs, with the program, then its files and the name of the timer. A program that
/// is gone does not come back at the same place, or the application repairs this when it is opened.
const SCRIPT: &str = r#"if [ -x "$0" ]; then exec "$0" "$1"; fi; rm -f "$2" "$3" "$4"; systemctl --user stop "$5"; systemctl --user daemon-reload; true"#;

/// Starts and stops the checks of one application, for one user.
#[derive(Debug)]
pub struct Timer {
    application: Application,
    /// Where systemd looks for the units of the user.
    folder: PathBuf,
    /// Of the session, if it has a D-Bus.
    bus: Option<String>,
    program: Option<Program>,
    /// Where the data of the user is, if a variable says so. systemd may not have this variable.
    data: Option<PathBuf>,
}

/// What to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    /// An AppImage started this way cannot be mounted.
    pub is_extracted: bool,
}

/// A file of the timer and what it holds.
type Unit = (PathBuf, String);

impl Timer {
    /// `config` is the folder of the settings of the user.
    #[must_use]
    pub fn new(
        application: Application,
        config: &Path,
        bus: Option<String>,
        program: Option<Program>,
    ) -> Self {
        Self {
            application,
            folder: config.join("systemd/user"),
            bus,
            program,
            data: None,
        }
    }

    /// With the folder that `XDG_DATA_HOME` gives to the window.
    #[must_use]
    pub fn with_data(self, data: Option<PathBuf>) -> Self {
        Self { data, ..self }
    }

    pub(crate) fn of_user(application: Application) -> Self {
        // Without a home, there is nowhere to write.
        let config = base_folder("XDG_CONFIG_HOME", ".config");
        let running = env::current_exe().ok();
        let program = running.filter(|_| config.is_some()).map(|running| {
            let variable = |name: &str| env::var_os(name);
            Program::lasting(running, &variable)
        });
        let config = config.unwrap_or_default();
        Self::new(application, &config, bus::session(), program)
            .with_data(chosen_folder("XDG_DATA_HOME"))
    }

    pub(super) fn show(&self, notices: &Notices) -> Result<(), dbus::Error> {
        Bus::open(self.bus.as_deref())?.show(notices, &self.application)
    }

    fn unit(&self, kind: &str) -> String {
        format!("{}.alerts.{kind}", self.application.identifier)
    }

    fn file(&self, kind: &str) -> PathBuf {
        self.folder.join(self.unit(kind))
    }

    /// What `systemctl --user enable` creates.
    fn link(&self) -> PathBuf {
        let folder = self.folder.join("timers.target.wants");
        folder.join(self.unit("timer"))
    }

    /// First line of the files, which tells them from those of the user.
    fn origin(&self) -> String {
        let name = &self.application.name;
        format!("# Written by {name}, which removes it when its checks are turned off.\n")
    }

    /// Whether the user has put something else there, such as the link of a masked unit.
    fn is_foreign(&self, file: &Path) -> bool {
        let Ok(found) = file.symlink_metadata() else {
            return false;
        };
        let is_ours = || fs::read_to_string(file).is_ok_and(|is| is.starts_with(&self.origin()));
        !found.is_file() || !is_ours()
    }

    /// The files that are there and that this application may remove.
    fn own_files(&self) -> Vec<PathBuf> {
        let (service, timer) = (self.file("service"), self.file("timer"));
        let mut files = Vec::new();
        if !self.is_foreign(&timer) {
            files.extend([self.link(), timer]);
        }
        if !self.is_foreign(&service) {
            files.push(service);
        }
        files.retain(|file| file.symlink_metadata().is_ok());
        files
    }

    /// `None` if systemd could not read the path of a file.
    fn units(&self) -> Option<[Unit; 2]> {
        let name = &self.application.name;
        let origin = self.origin();
        let program = self.program.as_ref()?;
        let (service, timer) = (self.file("service"), self.file("timer"));
        let mut command = format!("ExecStart=:/bin/sh -c '{SCRIPT}'");
        let paths = [&service, &timer, &self.link()].map(|path| quoted(path));
        let [service_path, timer_path, link] = paths;
        for argument in [
            quoted(&program.path)?,
            CHECK_OPTION.to_owned(),
            service_path?,
            timer_path?,
            link?,
            self.unit("timer"),
        ] {
            let _ = write!(command, " {argument}");
        }
        // No display: an older version put at the same place would open its window every hour.
        let mut environment = "Environment=DISPLAY= WAYLAND_DISPLAY=none\n".to_owned();
        if program.is_extracted {
            environment += "Environment=APPIMAGE_EXTRACT_AND_RUN=1\n";
        }
        if let Some(data) = &self.data {
            let mut variable = OsString::from("XDG_DATA_HOME=");
            variable.push(data);
            let variable = quoted(Path::new(&variable))?;
            let _ = writeln!(environment, "Environment={variable}");
        }
        // A check that failed is no failure of the session: the next one is soon.
        let service_text = format!(
            "{origin}[Unit]\nDescription={name}: check of the alerts\n\n[Service]\nType=oneshot\n\
             {environment}{command}\nSuccessExitStatus=1 2 3\nTimeoutStartSec=5min\n"
        );
        // Every computer has its own minute, always the same, so that the sources are not asked by
        // all of them at once.
        let timer_text = format!(
            "{origin}[Unit]\nDescription={name}: check of the alerts about every hour\n\n[Timer]\n\
             OnCalendar=hourly\nRandomizedDelaySec=1h\nFixedRandomDelay=true\n\n[Install]\n\
             WantedBy=timers.target\n"
        );
        Some([(service, service_text), (timer, timer_text)])
    }

    /// Whether everything is as `start` leaves it.
    fn is_set(&self, units: &[Unit]) -> bool {
        let is_linked = fs::read_link(self.link()).is_ok_and(|to| to == self.file("timer"));
        let mut units = units.iter();
        is_linked && units.all(|(file, text)| fs::read_to_string(file).is_ok_and(|is| is == *text))
    }

    fn write(&self, units: &[Unit]) -> io::Result<()> {
        let link = self.link();
        let wanted = link.parent().unwrap_or(&self.folder);
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(wanted)?;
        for (file, text) in units {
            replace_file(file, |file| Ok(file.write_all(text.as_bytes())?))
                .map_err(io::Error::other)?;
        }
        remove(&link)?;
        symlink(self.file("timer"), link)
    }
}

impl Schedule for Timer {
    fn is_possible(&self) -> bool {
        let has_systemd = || Bus::open(self.bus.as_deref()).is_ok_and(|bus| bus.has_systemd());
        self.units().is_some() && has_systemd()
    }

    /// Also repairs what no longer fits, such as the path of a program that was moved.
    fn start(&self) -> Result<(), ApiError> {
        let units = self.units().ok_or(ApiError::ChecksNotScheduled)?;
        // The files can be there without the timer: it was stopped, or systemd has not read them yet.
        let resumed = || Bus::open(self.bus.as_deref())?.start(&self.unit("timer"));
        if self.is_set(&units) && resumed().is_ok() {
            return Ok(());
        }
        if units.iter().any(|(file, _)| self.is_foreign(file)) {
            return Err(ApiError::ChecksNotScheduled);
        }
        let started = || -> Result<(), dbus::Error> {
            let bus = Bus::open(self.bus.as_deref())?;
            if !bus.has_systemd() {
                return Err(dbus::Error::new_failed("no systemd"));
            }
            let written = self.write(&units);
            written.map_err(|error| dbus::Error::new_failed(&error.to_string()))?;
            bus.reload()?;
            bus.restart(&self.unit("timer"))
        };
        started().map_err(|_| {
            // The next try starts from nothing.
            let _ = self.stop();
            ApiError::ChecksNotScheduled
        })
    }

    fn stop(&self) -> Result<(), ApiError> {
        let files = self.own_files();
        if files.is_empty() {
            return Ok(());
        }
        // Without systemd, nothing runs them.
        let bus = Bus::open(self.bus.as_deref()).ok();
        let bus = bus.filter(Bus::has_systemd);
        if let Some(bus) = bus
            .as_ref()
            .filter(|_| !self.is_foreign(&self.file("timer")))
        {
            // It can have ended already.
            let _ = bus.stop(&self.unit("timer"));
        }
        let removed = files.iter().try_for_each(|file| remove(file));
        if let Some(bus) = &bus {
            let _ = bus.reload();
        }
        removed.map_err(|_| ApiError::ChecksNotScheduled)
    }
}

impl Program {
    /// The path of the running program that stays the same as long as possible.
    #[must_use]
    pub fn lasting(running: PathBuf, variable: &dyn Fn(&str) -> Option<OsString>) -> Self {
        // An AppImage runs from a temporary folder. Another one can have started this program, which
        // then has its variables.
        if let (Some(image), Some(folder)) = (variable("APPIMAGE"), variable("APPDIR"))
            && running.starts_with(&folder)
        {
            let folder = PathBuf::from(folder);
            let name = folder.file_name().map(OsStr::to_string_lossy);
            return Self {
                path: image.into(),
                is_extracted: name.is_some_and(|name| name.starts_with(EXTRACTED)),
            };
        }
        let path = if running.starts_with(NIX_STORE) {
            installed(&running, variable("PATH").as_deref()).unwrap_or(running)
        } else {
            running
        };
        Self {
            path,
            is_extracted: false,
        }
    }
}

/// How the user finds a package of Nix: the profile leads to another version after an update, and the
/// folder of the store is deleted some day. A program run without being installed is in no profile.
fn installed(running: &Path, path: Option<&OsStr>) -> Option<PathBuf> {
    // The package starts the program with a script next to it.
    let name = running.file_name()?.to_str()?;
    let wrapped = name
        .strip_prefix('.')
        .and_then(|name| name.strip_suffix("-wrapped"));
    let name = wrapped.unwrap_or(name);
    let command = running.with_file_name(name);
    let mut places = env::split_paths(path?).map(|folder| folder.join(name));
    places.find(|place| {
        !place.starts_with(NIX_STORE) && place.canonicalize().is_ok_and(|to| to == command)
    })
}

/// As an argument for systemd. No path that a user would choose has a line break.
fn quoted(path: &Path) -> Option<String> {
    let path = path
        .to_str()
        .filter(|path| !path.contains(char::is_control))?;
    let path = path.replace('\\', r"\\").replace('"', "\\\"");
    Some(format!("\"{}\"", path.replace('%', "%%")))
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_of_nix_is_found_through_the_profile() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let folder = |name: &str| {
            let folder = root.join(name).join("bin");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("portfolio"), "").unwrap();
            folder
        };
        let (old, new) = (folder("old"), folder("new"));
        symlink(root.join("new"), root.join("profile")).unwrap();
        let profile = root.join("profile/bin");
        let path = env::join_paths([&old, &profile]).unwrap();
        for name in [".portfolio-wrapped", "portfolio"] {
            let found = installed(&new.join(name), Some(&path));
            assert_eq!(found, Some(profile.join("portfolio")));
        }
        // Run without being installed.
        assert_eq!(
            installed(&new.join("portfolio"), Some(old.as_os_str())),
            None
        );
        assert_eq!(installed(&new.join("portfolio"), None), None);
    }
}
