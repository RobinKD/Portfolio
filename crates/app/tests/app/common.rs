//! The application on Tauri's test runtime, without a window system.

use std::path::{Path, PathBuf};

use jiff::{Timestamp, civil::Date};
use portfolio_app::{ApiError, FileChooser, Files, OtherInstallation, Portfolio, with_commands};
use portfolio_core::{Store, domain::AccountId};
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};
use tauri_plugin_dialog::FilePath;

/// The day the tests run on.
fn today() -> Date {
    Date::constant(2025, 3, 31)
}

/// Chooses the same file every time, or cancels.
struct Chooser {
    file: Option<PathBuf>,
}

impl FileChooser for Chooser {
    fn target(&self, _title: &str, name: &str) -> Option<FilePath> {
        let name = name.strip_suffix(".age").unwrap_or(name);
        assert_eq!(name, "portfolio-2025-03-31.portfolio-backup");
        self.source("")
    }

    fn source(&self, _title: &str) -> Option<FilePath> {
        self.file.clone().map(FilePath::Path)
    }
}

pub struct App {
    window: WebviewWindow<MockRuntime>,
    _app: tauri::App<MockRuntime>,
}

impl App {
    pub fn new(store: Result<Store, ApiError>) -> Self {
        Self::with(Portfolio::new(store, today), None)
    }

    pub fn demo() -> Self {
        Self::with(Portfolio::demo(today), None)
    }

    /// With the database of this folder, and a user who always chooses this file.
    pub fn in_folder(folder: &Path, file: Option<PathBuf>) -> Self {
        Self::with(Portfolio::in_folder(folder.to_owned(), today), file)
    }

    /// With the database of this folder, and the folder `release` next to it to copy data from.
    pub fn next_to_release(folder: &Path, file: Option<PathBuf>) -> Self {
        let release = OtherInstallation {
            name: "Release".to_owned(),
            identifier: "release".to_owned(),
        };
        let portfolio = Portfolio::in_folder(folder.to_owned(), today);
        Self::with(portfolio.with_other(Some(release)), file)
    }

    fn with(portfolio: Portfolio, file: Option<PathBuf>) -> Self {
        let mut context = mock_context(noop_assets());
        context.package_info_mut().name = "Test build".to_owned();
        let app = with_commands(mock_builder())
            .manage(portfolio)
            .manage(Files(Box::new(Chooser { file })))
            .build(context)
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .unwrap();
        Self { window, _app: app }
    }

    pub fn in_memory() -> Self {
        Self::new(Ok(Store::open_in_memory(Box::new(|| {
            Timestamp::UNIX_EPOCH
        }))
        .unwrap()))
    }

    /// With one account and one asset, both in euros.
    pub fn with_holding() -> Self {
        let app = Self::in_memory();
        app.ok(
            "save_account",
            json!({ "account": { "name": "Broker", "currency": "EUR" } }),
        );
        app.ok(
            "save_asset",
            json!({
                "asset": { "name": "World", "symbol": "WRLD", "kind": "etf", "currency": "EUR" },
                "currencyConfirmed": false,
            }),
        );
        app
    }

    /// Without an identifier, an entity to save is a new one and gets a random one.
    pub fn call(&self, command: &str, mut arguments: Value) -> Result<Value, Value> {
        if let Some(entity) = command.strip_prefix("save_")
            && arguments["isNew"].is_null()
        {
            let is_new = arguments[entity]["id"].is_null();
            if is_new {
                arguments[entity]["id"] = json!(AccountId::random().to_string());
            }
            arguments["isNew"] = json!(is_new);
        }
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(arguments),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(&self.window, request).map(|body| body.deserialize().unwrap())
    }

    #[track_caller]
    pub fn ok(&self, command: &str, arguments: Value) -> Value {
        self.call(command, arguments).unwrap()
    }

    #[track_caller]
    pub fn err(&self, command: &str, arguments: Value) -> Value {
        self.call(command, arguments).unwrap_err()
    }
}

pub fn id_of(entity: &Value) -> &str {
    entity["id"].as_str().unwrap()
}
