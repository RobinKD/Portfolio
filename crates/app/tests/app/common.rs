//! The application on Tauri's test runtime, without a window system.

use std::{
    ops::Deref,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use portfolio_app::{
    ApiError, Browser, FileChooser, Files, OtherInstallation, Portfolio, Synchroniser,
    background::Scheduler, set_in_front, start_synchroniser, with_commands,
};
use portfolio_core::{Store, domain::AccountId};
use portfolio_market::Client;
use portfolio_sync::{Reach, Settings};
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};
use tauri_plugin_dialog::FilePath;

/// When the tests run: 2025-03-31 at 22:00 in Paris.
pub fn now() -> ZonedDateTime {
    let now: Timestamp = "2025-03-31T20:00:00Z".parse().unwrap();
    now.to_zoned_datetime(TimeZone::get("Europe/Paris").unwrap())
}

/// Chooses the same file every time, or cancels.
struct Chooser {
    file: Option<PathBuf>,
}

impl FileChooser for Chooser {
    fn target(&self, _title: &str, name: &str) -> Option<FilePath> {
        let extension = name.strip_prefix("portfolio-2025-03-31.").unwrap();
        let known = ["portfolio-backup", "portfolio-backup.age", "csv", "json"];
        assert!(known.contains(&extension), "{name}");
        self.source("")
    }

    fn source(&self, _title: &str) -> Option<FilePath> {
        self.file.clone().map(FilePath::Path)
    }
}

pub struct App {
    pub window: Window,
    /// The last thing sent through a channel.
    pub told: Arc<Mutex<Value>>,
    /// Addresses given to the browser.
    pub opened: Arc<Mutex<Vec<String>>>,
    app: tauri::App<MockRuntime>,
}

/// What calls the commands, from any thread.
#[derive(Clone)]
pub struct Window(WebviewWindow<MockRuntime>);

impl Deref for App {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

impl App {
    pub fn new(store: Result<Store, ApiError>) -> Self {
        Self::with(Portfolio::new(store, now), None)
    }

    pub fn demo() -> Self {
        Self::with(Portfolio::demo(now), None)
    }

    /// The demo, with a user who always chooses this file.
    pub fn demo_choosing(file: PathBuf) -> Self {
        Self::with(Portfolio::demo(now), Some(file))
    }

    /// With the database of this folder, and a user who always chooses this file.
    pub fn in_folder(folder: &Path, file: Option<PathBuf>) -> Self {
        Self::with(Portfolio::in_folder(folder.to_owned(), now), file)
    }

    /// With the database of this folder, and the folder `release` next to it to copy data from.
    pub fn next_to_release(folder: &Path, file: Option<PathBuf>) -> Self {
        let release = OtherInstallation {
            name: "Release".to_owned(),
            identifier: "release".to_owned(),
        };
        let portfolio = Portfolio::in_folder(folder.to_owned(), now);
        Self::with(portfolio.with_other(Some(release)), file)
    }

    fn with(portfolio: Portfolio, file: Option<PathBuf>) -> Self {
        // Nothing answers on this port: a test never reaches the real sources.
        let nowhere = "http://127.0.0.1:9";
        let client = Client::with_servers(nowhere, nowhere, Duration::from_secs(5));
        Self::asking(client, portfolio, file)
    }

    pub fn asking(client: Client, portfolio: Portfolio, file: Option<PathBuf>) -> Self {
        Self::on_ports(&[], client, portfolio, file)
    }

    /// With the database of this folder, for other devices on the loopback.
    pub fn synchronising(folder: &Path, ports: &[u16], file: Option<PathBuf>) -> Self {
        let portfolio = Portfolio::in_folder(folder.to_owned(), now);
        Self::on_ports(ports, Client::default(), portfolio, file)
    }

    pub fn on_ports(
        ports: &[u16],
        client: Client,
        portfolio: Portfolio,
        file: Option<PathBuf>,
    ) -> Self {
        Self::scheduling(None, ports, client, portfolio, file)
    }

    /// Starts and stops the checks without a window itself, as on Linux.
    pub fn scheduling(
        scheduler: Option<Scheduler>,
        ports: &[u16],
        client: Client,
        portfolio: Portfolio,
        file: Option<PathBuf>,
    ) -> Self {
        let settings = Settings {
            reach: Reach::Loopback,
            ports: ports.to_vec(),
            ..Settings::default()
        };
        let told = Arc::new(Mutex::new(Value::Null));
        let last = Arc::clone(&told);
        let opened = Arc::new(Mutex::new(Vec::new()));
        let addresses = Arc::clone(&opened);
        let browser = Browser(Box::new(move |address| {
            addresses.lock().unwrap().push(address.to_owned());
            true
        }));
        let mut context = mock_context(noop_assets());
        context.package_info_mut().name = "Test build".to_owned();
        let mut builder = with_commands(mock_builder());
        if let Some(scheduler) = scheduler {
            builder = builder.manage(scheduler);
        }
        let app = builder
            .manage(portfolio)
            .manage(client)
            .manage(browser)
            .manage(Synchroniser::new(settings))
            .channel_interceptor(move |_, _, _, body| {
                if let InvokeResponseBody::Json(text) = body {
                    *last.lock().unwrap() = serde_json::from_str(text).unwrap();
                }
                true
            })
            .manage(Files(Box::new(Chooser { file })))
            .build(context)
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .unwrap();
        start_synchroniser(app.handle());
        let window = Window(window);
        Self {
            window,
            told,
            opened,
            app,
        }
    }

    pub fn handle(&self) -> &tauri::AppHandle<MockRuntime> {
        self.app.handle()
    }

    pub fn in_memory() -> Self {
        Self::new(Ok(Store::open_in_memory(Box::new(|| {
            Timestamp::UNIX_EPOCH
        }))
        .unwrap()))
    }

    /// What Android tells when the user goes to another application and comes back.
    pub fn set_in_front(&self, is_in_front: bool) {
        set_in_front(self.app.handle(), is_in_front);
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
}

impl Window {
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
        get_ipc_response(&self.0, request).map(|body| body.deserialize().unwrap())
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
