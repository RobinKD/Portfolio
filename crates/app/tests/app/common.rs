//! The application on Tauri's test runtime, without a window system.

use jiff::{Timestamp, civil::Date};
use portfolio_app::{ApiError, Portfolio, with_commands};
use portfolio_core::Store;
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

/// The day the tests run on.
fn today() -> Date {
    Date::constant(2025, 3, 31)
}

pub struct App {
    window: WebviewWindow<MockRuntime>,
    _app: tauri::App<MockRuntime>,
}

impl App {
    pub fn new(store: Result<Store, ApiError>) -> Self {
        Self::with(Portfolio::new(store, today))
    }

    pub fn demo() -> Self {
        Self::with(Portfolio::demo(today))
    }

    fn with(portfolio: Portfolio) -> Self {
        let mut context = mock_context(noop_assets());
        context.package_info_mut().name = "Test build".to_owned();
        let app = with_commands(mock_builder())
            .manage(portfolio)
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

    pub fn call(&self, command: &str, arguments: Value) -> Result<Value, Value> {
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
