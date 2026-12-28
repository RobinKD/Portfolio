//! Desktop entry point.

fn main() -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(code) = portfolio_app::check_alerts() {
        std::process::exit(code.into());
    }
    portfolio_app::run()
}
