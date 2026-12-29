//! The only page the interface can open outside the application, in the browser of the user.
//!
//! The interface never names an address, and has no permission to use the plugin itself.

use std::fmt;
#[cfg(not(target_os = "android"))]
use std::{
    process::{Command, Stdio},
    thread,
};

use tauri::{AppHandle, Runtime, State, command};

use crate::ApiError;

/// Its index of the stock market. The application itself never contacts this site.
const FEAR_AND_GREED: &str = "https://edition.cnn.com/markets/fear-and-greed";

/// Opens an address, and tells whether something did.
type Open = dyn Fn(&str) -> bool + Send + Sync;

/// What opens the addresses.
pub struct Browser(pub Box<Open>);

impl fmt::Debug for Browser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Browser").finish_non_exhaustive()
    }
}

/// The one Android would choose for a link.
#[cfg(target_os = "android")]
pub fn browser<R: Runtime>(app: &AppHandle<R>) -> Browser {
    use tauri_plugin_opener::OpenerExt;

    let app = app.clone();
    Browser(Box::new(move |address| {
        app.opener().open_url(address, None::<&str>).is_ok()
    }))
}

/// The one of the desktop, through the first of these programs that is installed.
#[cfg(not(target_os = "android"))]
pub fn browser<R: Runtime>(_app: &AppHandle<R>) -> Browser {
    const PROGRAMS: [&[&str]; 2] = [&["xdg-open"], &["gio", "open"]];
    Browser(Box::new(|address| {
        PROGRAMS.iter().any(|program| start(program, address))
    }))
}

/// Does not wait: the program can last as long as the browser it starts.
#[cfg(not(target_os = "android"))]
fn start(program: &[&str], address: &str) -> bool {
    let [name, options @ ..] = program else {
        return false;
    };
    let mut command = Command::new(name);
    command.args(options).arg(address);
    command.stdin(Stdio::null()).stdout(Stdio::null());
    let started = command.stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else {
        return false;
    };
    // Otherwise it would stay in the list of processes once it has ended.
    thread::spawn(move || child.wait());
    true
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
    fn a_missing_program_is_told() {
        assert!(!start(&["no-such-program"], FEAR_AND_GREED));
        assert!(start(&["true"], FEAR_AND_GREED));
    }
}
