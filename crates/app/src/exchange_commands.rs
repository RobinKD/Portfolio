//! Commands to exchange events with a spreadsheet or another application.

use portfolio_core::exchange::Format;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    files::{self, Files},
};

type Result<T> = std::result::Result<T, ApiError>;

/// Writes what the user entered to a file they choose. `false` means that they cancelled.
#[command(async)]
pub fn export_data<R: Runtime>(
    app: AppHandle<R>,
    portfolio: State<'_, Portfolio>,
    chooser: State<'_, Files>,
    title: &str,
    format: &str,
) -> Result<bool> {
    let format = Format::from_code(format).ok_or(ApiError::Invalid { field: "kind" })?;
    // Nothing to export: say so before asking for a file.
    portfolio.with(|_| Ok(()))?;
    let name = format!("portfolio-{}.{}", portfolio.today(), format.extension());
    let Some(target) = chooser.0.target(title, &name) else {
        return Ok(false);
    };
    if portfolio.holds(&target) {
        return Err(ApiError::FileNotWritten);
    }
    let content = portfolio.with(|store| Ok(store.export(format)?))?;
    files::write(&app, target, content.as_bytes())?;
    Ok(true)
}
