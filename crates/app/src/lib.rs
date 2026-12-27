//! Desktop and mobile application: opens the portfolio and exposes it to the interface in `ui/`.
//!
//! The name and the data folder come from the Tauri configuration, because a build can override
//! them.

mod commands;
mod data;
mod error;
mod store_file;

use tauri::{App, Builder, Manager, Runtime, WebviewWindowBuilder};

pub use commands::Portfolio;
pub use error::ApiError;
pub use store_file::open as open_store;

/// Starts the application and returns when it is closed.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    with_commands(Builder::default())
        .setup(|app| Ok(setup(app)?))
        .run(tauri::generate_context!())
}

/// Registers every command the interface can call. They need a managed [`Portfolio`].
pub fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::app_info,
        commands::accounts,
        commands::save_account,
        commands::delete_account,
        commands::assets,
        commands::save_asset,
        commands::delete_asset,
        commands::transactions,
        commands::save_transaction,
        commands::delete_transaction,
    ])
}

fn setup(app: &App) -> tauri::Result<()> {
    // Before the window: the web engine writes to the same folder, which must be private by then.
    let store = app
        .path()
        .app_data_dir()
        .map_err(|_| ApiError::StoreUnavailable)
        .and_then(|folder| open_store(&folder));
    app.manage(Portfolio::new(store));

    for window in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app.handle(), window)?
            .title(&app.package_info().name)
            .build()?;
    }
    Ok(())
}
