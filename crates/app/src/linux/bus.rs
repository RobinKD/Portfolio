//! What is asked of the desktop and of systemd through the D-Bus of the session.

use std::{env, path::Path, time::Duration};

use dbus::{
    Error,
    arg::{PropMap, Variant},
    blocking::{Connection, Proxy},
};

use super::Application;
use crate::Notices;

type Result<T> = std::result::Result<T, Error>;

/// Both answer at once, unless something is wrong.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Like on Android. The application shows them all.
const MOST: usize = 20;

const SYSTEMD: &str = "org.freedesktop.systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

/// Address of the D-Bus of the session, if there is one. Without the variable, the library would try
/// to start one, which needs a display.
pub fn session() -> Option<String> {
    let known = env::var("DBUS_SESSION_BUS_ADDRESS").ok();
    known.filter(|address| !address.is_empty()).or_else(|| {
        let folder = env::var("XDG_RUNTIME_DIR").ok()?;
        let socket = Path::new(&folder).join("bus");
        socket.exists().then(|| format!("unix:path={folder}/bus"))
    })
}

pub struct Bus(Connection);

impl Bus {
    pub fn open(address: Option<&str>) -> Result<Self> {
        let address = address.ok_or_else(|| Error::new_failed("no session"))?;
        Connection::new_address(address).map(Self)
    }

    /// Without starting it: only the system can.
    pub fn has_systemd(&self) -> bool {
        let name = "org.freedesktop.DBus";
        let bus = self.0.with_proxy(name, "/org/freedesktop/DBus", TIMEOUT);
        let answer: Result<(bool,)> = bus.method_call(name, "NameHasOwner", (SYSTEMD,));
        answer.is_ok_and(|(has_owner,)| has_owner)
    }

    fn systemd(&self) -> Proxy<'_, &Connection> {
        self.0
            .with_proxy(SYSTEMD, "/org/freedesktop/systemd1", TIMEOUT)
    }

    /// Makes systemd read the files again.
    pub fn reload(&self) -> Result<()> {
        self.systemd().method_call(MANAGER, "Reload", ())
    }

    /// Changes nothing if it is active.
    pub fn start(&self, unit: &str) -> Result<()> {
        let arguments = (unit, "replace");
        self.systemd().method_call(MANAGER, "StartUnit", arguments)
    }

    pub fn restart(&self, unit: &str) -> Result<()> {
        let arguments = (unit, "replace");
        self.systemd()
            .method_call(MANAGER, "RestartUnit", arguments)
    }

    pub fn stop(&self, unit: &str) -> Result<()> {
        let arguments = (unit, "replace");
        self.systemd().method_call(MANAGER, "StopUnit", arguments)
    }

    /// One notification for each alert.
    pub fn show(&self, notices: &Notices, application: &Application) -> Result<()> {
        let path = "/org/freedesktop/Notifications";
        let desktop = self.0.with_proxy(NOTIFICATIONS, path, TIMEOUT);
        let abilities: Result<(Vec<String>,)> =
            desktop.method_call(NOTIFICATIONS, "GetCapabilities", ());
        let (abilities,) = abilities?;
        let has_markup = abilities.iter().any(|ability| ability == "body-markup");
        for notice in notices.alerts.iter().take(MOST) {
            let mut hints = PropMap::new();
            let entry = Box::new(application.binary.clone());
            hints.insert("desktop-entry".to_owned(), Variant(entry));
            let title = without_nul(&notice.title);
            let text = without_nul(&notice.text);
            let text = if has_markup { escaped(&text) } else { text };
            let (replaced, buttons, duration) = (0_u32, Vec::<&str>::new(), -1_i32);
            let () = desktop.method_call(
                NOTIFICATIONS,
                "Notify",
                (
                    &application.name,
                    replaced,
                    &application.binary,
                    title,
                    text,
                    buttons,
                    hints,
                    duration,
                ),
            )?;
        }
        Ok(())
    }
}

/// D-Bus has no such text, and the library would panic.
fn without_nul(text: &str) -> String {
    text.replace('\0', "")
}

/// A note is text, whatever it looks like.
fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}
