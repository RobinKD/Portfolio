//! Desktop and mobile application: opens the portfolio and exposes it to the interface in `ui/`.
//!
//! The name and the data folder come from the Tauri configuration, because a build can override
//! them.

mod commands;
mod data;
mod demo;
mod error;
mod overview;
mod store_file;

use std::path::Path;

use jiff::{ZonedDateTime, civil::Date};
use tauri::{App, Builder, Manager, RunEvent, Runtime, WebviewWindowBuilder};

pub use commands::Portfolio;
pub use error::ApiError;
pub use store_file::open as open_store;

/// Option to try the application on fictitious data, without touching its data folder.
const DEMO_OPTION: &str = "--demo";

/// Entry point on Android, called by `MainActivity`.
#[cfg(mobile)]
#[tauri::mobile_entry_point]
fn run_on_mobile() {
    #[expect(
        clippy::expect_used,
        reason = "without a window there is no other way to report it: Tauri logs it and stops"
    )]
    run().expect("the application cannot start");
}

/// Starts the application and returns when it is closed.
pub fn run() -> tauri::Result<()> {
    let demo = std::env::args().any(|argument| argument == DEMO_OPTION);
    // The web engine creates cache files even for a private window: they go to a temporary folder.
    let mut demo_folder = demo.then(tempfile::tempdir).transpose()?;
    let demo_path = demo_folder.as_ref().map(|folder| folder.path().to_owned());
    with_commands(Builder::default())
        .setup(move |app| Ok(setup(app, demo_path.as_deref())?))
        .build(tauri::generate_context!())?
        .run(move |_, event| {
            if matches!(event, RunEvent::Exit) {
                // Deletes it now, because the process ends without dropping its values.
                drop(demo_folder.take());
            }
        });
    Ok(())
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
        commands::held_quantity,
        commands::splits,
        commands::save_split,
        commands::delete_split,
        commands::prices,
        commands::set_price,
        commands::delete_price,
        commands::exchange_rates,
        commands::set_exchange_rate,
        commands::delete_exchange_rate,
        commands::overview,
    ])
}

/// Opens the portfolio and the window. With a folder for the web engine, it is the demo.
fn setup(app: &App, demo_folder: Option<&Path>) -> tauri::Result<()> {
    // Before the window: the web engine writes to the same folder, which must be private by then.
    app.manage(if demo_folder.is_some() {
        Portfolio::demo(today)
    } else {
        let store = app
            .path()
            .app_data_dir()
            .map_err(|_| ApiError::StoreUnavailable)
            .and_then(|folder| open_store(&folder));
        Portfolio::new(store, today)
    });

    for window in &app.config().app.windows {
        let mut window = WebviewWindowBuilder::from_config(app.handle(), window)?
            .title(&app.package_info().name);
        if let Some(folder) = demo_folder {
            window = window.incognito(true).data_directory(folder.to_owned());
        }
        window.build()?;
    }
    Ok(())
}

fn today() -> Date {
    ZonedDateTime::now().date()
}
