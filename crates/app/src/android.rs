//! What the job of Android calls, in `AlertJob.kt`. Its process may have no window, and then nothing
//! of Tauri runs; or the application is open in it.

use std::{
    panic::catch_unwind,
    path::Path,
    ptr,
    sync::{
        LazyLock,
        atomic::{AtomicI32, Ordering},
    },
};

use jiff::ZonedDateTime;
use portfolio_market::Client;
use tauri::{
    tao::platform::android::prelude::{JClass, JNIEnv, JString, android_fn},
    wry::prelude::{jint, jstring},
};

use crate::background::{self, Checked, TIME_LIMIT};

/// Kept as long as the process, to leave a source alone that asked to wait.
static CLIENT: LazyLock<Client> = LazyLock::new(Client::default);
/// Number of the last run that was stopped. Each run has a higher one.
static STOPPED: AtomicI32 = AtomicI32::new(0);

android_fn!(
    io_github_robinkd,
    portfolio,
    AlertCheck,
    check,
    [JString<'local>, jint],
    jstring
);
android_fn!(io_github_robinkd, portfolio, AlertCheck, stop, [jint]);

/// The notifications to show as JSON, an empty text if the next checks are useless, or null after a
/// failure.
#[expect(clippy::needless_pass_by_value, reason = "the macro passes values")]
fn check(mut env: JNIEnv<'_>, _class: JClass<'_>, folder: JString<'_>, run: jint) -> jstring {
    let Ok(folder) = env.get_string(&folder).map(String::from) else {
        return ptr::null_mut();
    };
    // A panic must neither reach Java nor end the application if it is open.
    let checked = catch_unwind(|| run_check(Path::new(&folder), run));
    let text = checked
        .ok()
        .flatten()
        .and_then(|text| env.new_string(text).ok());
    text.map_or(ptr::null_mut(), JString::into_raw)
}

fn run_check(folder: &Path, run: jint) -> Option<String> {
    let is_stopped = || STOPPED.load(Ordering::Relaxed) >= run;
    match background::check(folder, &CLIENT, ZonedDateTime::now, TIME_LIMIT, &is_stopped) {
        Checked::Useless => Some(String::new()),
        Checked::Done(notices) => serde_json::to_string(&notices).ok(),
        Checked::Failed => None,
    }
}

/// Nothing is recorded or told by this run any more.
fn stop(_env: JNIEnv<'_>, _class: JClass<'_>, run: jint) {
    STOPPED.fetch_max(run, Ordering::Relaxed);
}
