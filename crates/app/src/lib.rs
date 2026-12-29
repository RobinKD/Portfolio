//! Desktop and mobile application: opens the portfolio and exposes it to the interface in `ui/`.
//!
//! The name and the data folder come from the Tauri configuration, because a build can override
//! them.

mod alert_commands;
mod allocation;
#[cfg(target_os = "android")]
mod android;
pub mod background;
mod backup_commands;
mod benchmark;
mod commands;
mod correction_commands;
mod data;
mod demo;
mod error;
mod evolution;
mod exchange_commands;
mod files;
mod fire_commands;
mod import_commands;
mod links;
#[cfg(target_os = "linux")]
pub mod linux;
mod manual_commands;
mod market_commands;
mod merge_commands;
mod mood;
mod notice;
mod overview;
mod password;
mod portfolio;
mod proposal;
mod ranking;
mod risk_commands;
mod store_file;
mod streak;
mod sync;
mod sync_commands;
mod tag_commands;
mod update;
mod watch_commands;

use std::path::Path;

use files::SystemChooser;
use jiff::ZonedDateTime;
use portfolio_market::Client;
use serde::Deserialize;
use tauri::{
    App, Builder, Context, Manager, RunEvent, Runtime, WebviewWindowBuilder,
    webview::{PermissionKind, PermissionResponse},
};

pub use error::ApiError;
pub use files::{FileChooser, Files};
pub use links::Browser;
pub use notice::{Language, Notice, Notices};
pub use portfolio::{OtherInstallation, Portfolio};
pub use store_file::open as open_store;
pub use sync::{Synchroniser, set_in_front, start as start_synchroniser};

/// Option to try the application on fictitious data, without touching its data folder.
const DEMO_OPTION: &str = "--demo";

/// Where the Tauri configuration names the installation to copy data from.
const OTHER_INSTALLATION: &str = "other-installation";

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

/// Checks the alerts once and returns the exit code if the command line asks for it. It needs no
/// display, and nothing of Tauri runs but its configuration.
#[cfg(target_os = "linux")]
#[must_use]
pub fn check_alerts() -> Option<u8> {
    let has = |option| std::env::args_os().any(|argument| argument == option);
    if !has(linux::CHECK_OPTION) || has(DEMO_OPTION) {
        return None;
    }
    let application = linux::Application::new(context().config());
    Some(linux::check_once(application) as u8)
}

/// With the interface, which is only embedded once this way.
fn context() -> Context {
    tauri::generate_context!()
}

/// Starts the application and returns when it is closed.
pub fn run() -> tauri::Result<()> {
    let demo = std::env::args().any(|argument| argument == DEMO_OPTION);
    // The web engine creates cache files even for a private window: they go to a temporary folder.
    let mut demo_folder = demo.then(tempfile::tempdir).transpose()?;
    let demo_path = demo_folder.as_ref().map(|folder| folder.path().to_owned());
    let builder = Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_fs::init());
    with_commands(builder)
        .setup(move |app| Ok(setup(app, demo_path.as_deref())?))
        .build(context())?
        .run(move |_app, event| {
            #[cfg(mobile)]
            if let RunEvent::WindowEvent { event, .. } = &event {
                follow_window(_app, event);
            }
            if matches!(event, RunEvent::Exit) {
                // Deletes it now, because the process ends without dropping its values.
                drop(demo_folder.take());
            }
        });
    Ok(())
}

/// Nobody can reach a phone whose user does something else.
#[cfg(mobile)]
fn follow_window(app: &tauri::AppHandle, event: &tauri::WindowEvent) {
    match event {
        tauri::WindowEvent::Suspended => sync::set_in_front(app, false),
        tauri::WindowEvent::Resumed => sync::set_in_front(app, true),
        _ => {}
    }
}

/// Registers every command the interface can call. They need a managed [`Portfolio`], [`Files`],
/// [`Browser`], [`Client`] and [`Synchroniser`].
pub fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    let builder = builder.manage(mood::Memory::default());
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
        commands::incomes,
        commands::save_income,
        commands::delete_income,
        commands::cash_entries,
        commands::save_cash,
        commands::delete_cash,
        commands::cash_balances,
        commands::cash_gap,
        correction_commands::blockers,
        correction_commands::save_with_sales,
        manual_commands::manual_items,
        manual_commands::add_manual_item,
        manual_commands::update_manual_item,
        manual_commands::delete_manual_item,
        manual_commands::manual_values,
        manual_commands::set_manual_value,
        manual_commands::delete_manual_value,
        manual_commands::manual_evolution,
        commands::confirm_dividends,
        commands::ignore_dividends,
        commands::held_units,
        commands::splits,
        commands::save_split,
        commands::delete_split,
        commands::prices,
        commands::set_price,
        commands::delete_price,
        commands::restore_price,
        commands::deleted_prices,
        commands::exchange_rates,
        commands::set_exchange_rate,
        commands::delete_exchange_rate,
        commands::overview,
        allocation::allocation,
        ranking::ranking,
        streak::streaks,
        alert_commands::alerts,
        alert_commands::read_alert,
        alert_commands::save_alert,
        alert_commands::delete_alert,
        alert_commands::dismiss_alert,
        alert_commands::can_schedule_checks,
        alert_commands::set_background_checks,
        #[cfg(target_os = "linux")]
        linux::open::follow_checks,
        #[cfg(target_os = "linux")]
        linux::open::begin_update,
        #[cfg(target_os = "linux")]
        linux::open::end_update,
        evolution::evolution,
        evolution::net_worth_evolution,
        evolution::price_evolution,
        benchmark::comparison,
        market_commands::search_listings,
        market_commands::links,
        market_commands::link_asset,
        market_commands::unlink_asset,
        market_commands::answer_reported_split,
        watch_commands::watched,
        watch_commands::watch_asset,
        watch_commands::watch_listing,
        mood::stock_mood,
        mood::coin_mood,
        links::open_fear_and_greed,
        proposal::propose_price,
        tag_commands::tags,
        tag_commands::save_tag,
        tag_commands::join_tags,
        tag_commands::delete_tag,
        tag_commands::record_tags,
        tag_commands::set_tags,
        tag_commands::notes,
        tag_commands::set_note,
        update::update_steps,
        update::run_update_step,
        exchange_commands::export_data,
        fire_commands::fire_start,
        fire_commands::simulate_fire,
        risk_commands::risks,
        risk_commands::check_risk_entries,
        import_commands::open_import,
        import_commands::read_import,
        import_commands::plan_import,
        import_commands::import_rows,
        import_commands::run_import,
        import_commands::forget_import,
        backup_commands::export_backup,
        backup_commands::import_backup,
        backup_commands::unlock_backup,
        backup_commands::other_installation,
        backup_commands::open_other_installation,
        backup_commands::automatic_backups,
        backup_commands::open_automatic_backup,
        backup_commands::restore_backup,
        backup_commands::forget_backup,
        merge_commands::preview_merge,
        merge_commands::merge_changes,
        merge_commands::merge_backup,
        sync_commands::watch_sync,
        sync_commands::open_pairing,
        sync_commands::close_pairing,
        sync_commands::enter_pairing_code,
        sync_commands::rename_device,
        sync_commands::forget_device,
        sync_commands::start_sync,
        sync_commands::cancel_sync,
        sync_commands::received_merge,
    ])
}

/// Opens the portfolio and the window. With a folder for the web engine, it is the demo.
fn setup(app: &App, demo_folder: Option<&Path>) -> tauri::Result<()> {
    // Before the window: the web engine writes to the same folder, which must be private by then.
    app.manage(if demo_folder.is_some() {
        Portfolio::demo(ZonedDateTime::now)
    } else {
        match app.path().app_data_dir() {
            Ok(folder) => {
                #[cfg(target_os = "linux")]
                schedule_checks(app);
                Portfolio::in_folder(folder, ZonedDateTime::now).with_other(other_installation(app))
            }
            Err(_) => Portfolio::new(Err(ApiError::StoreUnavailable), ZonedDateTime::now),
        }
    });
    #[cfg(target_os = "linux")]
    if let Ok(folder) = app.state::<Portfolio>().folder() {
        linux::show_open(folder);
    }
    app.manage(Client::default());
    app.manage(Synchroniser::new(portfolio_sync::Settings::default()));
    sync::start(app.handle());
    #[cfg(target_os = "linux")]
    linux::open::start(app.handle(), linux::Application::new(app.config()));
    app.manage(Files(Box::new(SystemChooser(app.handle().clone()))));
    app.manage(links::browser());

    for window in &app.config().app.windows {
        let mut window = WebviewWindowBuilder::from_config(app.handle(), window)?
            .title(&app.package_info().name)
            .on_permission_request(|_, kind| allow(kind, cfg!(target_os = "android")));
        if let Some(folder) = demo_folder {
            window = window.incognito(true).data_directory(folder.to_owned());
        }
        window.build()?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn schedule_checks(app: &App) {
    let application = linux::Application::new(app.config());
    let timer = linux::Timer::of_user(application);
    app.manage(background::Scheduler(Box::new(timer)));
}

/// What the page can ask the web engine for: only the camera of a phone, to scan the code of another
/// device. Android then asks the user. Without an answer here, some of the others would be allowed.
fn allow(kind: PermissionKind, is_phone: bool) -> PermissionResponse {
    match kind {
        PermissionKind::Camera if is_phone => PermissionResponse::Allow,
        _ => PermissionResponse::Deny,
    }
}

/// Only the configuration of the pre-releases names one: the application never reads from them.
fn other_installation(app: &App) -> Option<OtherInstallation> {
    let config = app.config().plugins.0.get(OTHER_INSTALLATION)?;
    OtherInstallation::deserialize(config.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_can_only_use_the_camera_of_a_phone() {
        use PermissionKind::{
            Camera, ClipboardRead, DisplayCapture, Geolocation, MediaKeySystemAccess, Microphone,
            Midi, Notifications, Other,
        };
        assert_eq!(allow(Camera, true), PermissionResponse::Allow);
        assert_eq!(allow(Camera, false), PermissionResponse::Deny);
        for kind in [
            ClipboardRead,
            DisplayCapture,
            Geolocation,
            MediaKeySystemAccess,
            Microphone,
            Midi,
            Notifications,
            Other,
        ] {
            assert_eq!(allow(kind, true), PermissionResponse::Deny, "{kind:?}");
        }
    }
}
