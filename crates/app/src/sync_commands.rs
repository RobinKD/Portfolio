//! Commands to pair devices and to synchronise with them.

use tauri::{AppHandle, Runtime, State, async_runtime::spawn_blocking, command, ipc::Channel};

use crate::{
    ApiError, Portfolio,
    merge_commands::MergeData,
    sync::{self, SyncData},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Sends the state of the synchronisation now and after each change.
#[command(async)]
pub fn watch_sync<R: Runtime>(app: AppHandle<R>, interface: Channel<SyncData>) -> Result<()> {
    sync::watch(&app, interface)
}

/// Shows a new code until [`close_pairing`].
#[command(async)]
pub fn open_pairing<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    sync::open_pairing(&app)
}

/// Also gives up a code being tried.
#[command(async)]
pub fn close_pairing<R: Runtime>(app: AppHandle<R>) {
    sync::close_pairing(&app);
}

/// Pairs with the device that shows this code, while the pairing is open.
#[command]
pub async fn enter_pairing_code<R: Runtime>(app: AppHandle<R>, code: String) -> Result<()> {
    // Outside the threads that answer the other commands: it can take some seconds.
    let done = spawn_blocking(move || sync::enter_code(&app, &code)).await;
    done.unwrap_or(Err(ApiError::SyncFailed))
}

#[command(async)]
pub fn rename_device<R: Runtime>(app: AppHandle<R>, id: &str, name: &str) -> Result<()> {
    sync::rename(&app, id, name)
}

#[command(async)]
pub fn forget_device<R: Runtime>(app: AppHandle<R>, id: &str) -> Result<()> {
    sync::forget(&app, id)
}

/// Starts a synchronisation. Its progress and its result are in the state.
#[command(async)]
pub fn start_sync<R: Runtime>(app: AppHandle<R>, id: &str) -> Result<()> {
    sync::synchronise(&app, id)
}

/// Stops the one under way, whoever started it, unless both devices already have everything.
#[command(async)]
pub fn cancel_sync<R: Runtime>(app: AppHandle<R>) {
    sync::cancel(&app);
}

/// What the last synchronisation changed on this device. `merge_changes` gives the details.
#[command(async)]
pub fn received_merge(portfolio: State<'_, Portfolio>, id: u32) -> Result<MergeData> {
    portfolio.received_merge(id)
}
