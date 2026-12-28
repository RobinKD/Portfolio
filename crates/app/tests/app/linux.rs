//! Checks without a window on Linux: the timer, the notifications and the program itself, with a
//! private D-Bus on which a fake desktop and a fake systemd answer. Unless it says otherwise, today
//! is 2025-03-31.

use std::{
    env,
    ffi::OsString,
    fs,
    io::{BufRead as _, BufReader},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use dbus::{MessageType, arg::messageitem::MessageItem, blocking::Connection};
use jiff::{Timestamp, ZonedDateTime, civil::Date};
use portfolio_app::{
    ApiError, Language, Portfolio,
    background::{Schedule as _, Scheduler, Settings},
    linux::{Application, Outcome, Program, Timer, check_alerts, show_open},
};
use portfolio_core::{
    Store,
    domain::{
        Alert, AlertId, AlertRule, Amount, Asset, AssetId, AssetKind, Currency, Name, Origin,
        PricePoint, PriceThreshold, Side, Sum,
    },
};
use portfolio_market::Client;
use serde_json::json;
use tempfile::TempDir;

use crate::common::{App, now};

const RELEASE: &str = "io.github.robinkd.portfolio";
pub const DESKTOP: &str = "org.freedesktop.Notifications";
const SYSTEMD: &str = "org.freedesktop.systemd1";

/// A private D-Bus. Dropping it ends it.
pub struct Bus {
    daemon: Child,
    address: String,
    is_over: Arc<AtomicBool>,
    services: Vec<JoinHandle<()>>,
    /// Method and arguments of every call to a fake service.
    calls: Arc<Mutex<Vec<String>>>,
    _folder: TempDir,
}

impl Bus {
    pub fn new(names: &[&'static str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("bus.conf");
        let policy = r#"<allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/>"#;
        let text = format!(
            r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
            "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
            <busconfig><listen>unix:dir={}</listen><auth>EXTERNAL</auth>
            <policy context="default">{policy}</policy></busconfig>"#,
            folder.path().display()
        );
        fs::write(&config, text).unwrap();
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon is needed for this test");
        let mut address = String::new();
        let output = daemon.stdout.take().unwrap();
        BufReader::new(output).read_line(&mut address).unwrap();
        let mut bus = Self {
            daemon,
            address: address.trim().to_owned(),
            is_over: Arc::default(),
            services: Vec::new(),
            calls: Arc::default(),
            _folder: folder,
        };
        for name in names {
            bus.serve(name);
        }
        bus
    }

    fn serve(&mut self, name: &'static str) {
        let connection = Connection::new_address(&self.address).unwrap();
        connection.request_name(name, false, false, true).unwrap();
        let (is_over, calls) = (Arc::clone(&self.is_over), Arc::clone(&self.calls));
        self.services.push(thread::spawn(move || {
            while !is_over.load(Ordering::SeqCst) {
                let channel = connection.channel();
                channel.read_write(Some(Duration::from_millis(20))).unwrap();
                while let Some(message) = channel.pop_message() {
                    if message.msg_type() != MessageType::MethodCall {
                        continue;
                    }
                    let member = message.member().unwrap().to_string();
                    let shown = message.get_items().iter().map(text).collect::<Vec<_>>();
                    let shown = shown.join("|");
                    calls.lock().unwrap().push(format!("{member} {shown}"));
                    let answer = message.method_return();
                    let answer = match member.as_str() {
                        "GetCapabilities" => answer.append1(vec!["body", "body-markup"]),
                        "Notify" => answer.append1(1_u32),
                        "Reload" => answer,
                        _ => answer.append1(dbus::Path::from("/job/1")),
                    };
                    channel.send(answer).unwrap();
                }
            }
        }));
    }

    /// What was called since the last time.
    pub fn calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::SeqCst);
        for service in self.services.drain(..) {
            let _ = service.join();
        }
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

fn text(item: &MessageItem) -> String {
    match item {
        MessageItem::Str(text) => text.clone(),
        other => format!("{other:?}"),
    }
}

fn application(identifier: &str) -> Application {
    Application {
        identifier: identifier.to_owned(),
        name: "Test build".to_owned(),
        binary: "portfolio".to_owned(),
    }
}

fn program(path: impl Into<PathBuf>) -> Option<Program> {
    Some(Program {
        path: path.into(),
        is_extracted: false,
    })
}

pub fn timer(config: &Path, bus: Option<&Bus>) -> Timer {
    let bus = bus.map(|bus| bus.address.clone());
    let program = program("/opt/portfolio");
    Timer::new(application(RELEASE), config, bus, program)
}

/// Every file and link below the folder.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() && !path.is_symlink() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap();
                found.push(name.to_str().unwrap().to_owned());
            }
        }
    }
    found.sort();
    found
}

/// A portfolio with an alert above 120 euros on an asset that no source knows: nothing is asked.
pub struct Data {
    folder: PathBuf,
    store: Store,
    asset: AssetId,
    today: Date,
}

impl Data {
    /// Checks are on, and the alert waits for a price.
    pub fn new(folder: &Path, today: Date) -> Self {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join("portfolio.db");
        let mut store = Store::open(path, Box::new(Timestamp::now)).unwrap();
        let asset = Asset {
            id: AssetId::random(),
            name: Name::new("Fish & <b>Chips</b>").unwrap(),
            symbol: None,
            kind: AssetKind::Other,
            currency: Currency::Eur,
        };
        store.add_asset(&asset).unwrap();
        let mut data = Self {
            folder: folder.to_owned(),
            store,
            asset: asset.id,
            today,
        };
        data.settings(true);
        data.price("100");
        data.alert(false);
        assert_eq!(data.store.check_alerts(today).unwrap(), []);
        data
    }

    fn settings(&self, on: bool) {
        let language = Language::En;
        Settings { on, language }.save(&self.folder).unwrap();
    }

    fn alert(&mut self, paused: bool) {
        let alert = Alert {
            id: AlertId::random(),
            rule: AlertRule::Price {
                asset: self.asset,
                side: Side::Above,
                threshold: PriceThreshold {
                    price: Sum::new("120".parse().unwrap()).unwrap(),
                    currency: Currency::Eur,
                    entered_on: self.today,
                },
            },
            paused,
            note: Some("<i>sell</i> & rest".to_owned()),
        };
        self.store.add_alert(&alert).unwrap();
    }

    pub fn price(&mut self, price: &str) {
        let price = PricePoint {
            asset: self.asset,
            date: self.today,
            price: Amount::new(price.parse().unwrap()).unwrap(),
            origin: Origin::Manual,
        };
        self.store.set_price(&price).unwrap();
    }

    pub fn unseen(&self) -> usize {
        let statuses = self.store.alert_statuses(self.today).unwrap();
        statuses
            .iter()
            .filter(|status| status.unseen.is_some())
            .count()
    }
}

fn check(data: &Data, timer: &Timer) -> Outcome {
    let nowhere = "http://127.0.0.1:9";
    let client = Client::with_servers(nowhere, nowhere, Duration::from_secs(5));
    check_alerts(&data.folder, &client, now, timer)
}

const NOTIFICATION: &str = "Notify Test build|UInt32(0)|portfolio|\
    Fish & <b>Chips</b>: price at or above €120.00|\
    Reached: €130.00\n&lt;i&gt;sell&lt;/i&gt; &amp; rest|";

#[test]
fn a_timer_is_created_repaired_and_removed_with_nothing_else() {
    let home = tempfile::tempdir().unwrap();
    let units = home.path().join("systemd/user");
    fs::create_dir_all(&units).unwrap();
    fs::write(units.join("other.timer"), "of the user").unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    let timer = timer(home.path(), Some(&bus));
    assert!(timer.is_possible());
    timer.stop().unwrap();
    assert_eq!(files(home.path()), ["systemd/user/other.timer"]);
    assert_eq!(bus.calls(), [""; 0]);

    timer.start().unwrap();
    let unit = format!("{RELEASE}.alerts.timer");
    let created = [
        format!("systemd/user/{RELEASE}.alerts.service"),
        format!("systemd/user/{unit}"),
        "systemd/user/other.timer".to_owned(),
        format!("systemd/user/timers.target.wants/{unit}"),
    ];
    assert_eq!(files(home.path()), created);
    let restarted = ["Reload ".to_owned(), format!("RestartUnit {unit}|replace")];
    assert_eq!(bus.calls(), restarted);
    let link = units.join("timers.target.wants").join(&unit);
    assert_eq!(fs::read_link(link).unwrap(), units.join(&unit));
    let service = units.join(format!("{RELEASE}.alerts.service"));
    let mode = fs::metadata(&service).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    // Opening the application again writes nothing, but a timer that was stopped goes on.
    timer.start().unwrap();
    assert_eq!(bus.calls(), [format!("StartUnit {unit}|replace")]);

    // The program was moved.
    let address = Some(bus.address.clone());
    let moved = Timer::new(
        application(RELEASE),
        home.path(),
        address,
        program("/a/new"),
    );
    moved.start().unwrap();
    assert_eq!(bus.calls(), restarted);
    let text = fs::read_to_string(&service).unwrap();
    assert!(text.contains(r#" "/a/new" --check-alerts "#), "{text}");
    assert!(!text.contains("/opt/portfolio"));

    moved.stop().unwrap();
    assert_eq!(files(home.path()), ["systemd/user/other.timer"]);
    assert_eq!(
        bus.calls(),
        [format!("StopUnit {unit}|replace"), "Reload ".to_owned()]
    );
}

#[test]
fn files_of_the_user_with_the_same_names_are_left_alone() {
    let service = format!("{RELEASE}.alerts.service");
    let unit = format!("{RELEASE}.alerts.timer");
    let bus = Bus::new(&[SYSTEMD]);
    for name in [&service, &unit] {
        for is_link in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let units = home.path().join("systemd/user");
            fs::create_dir_all(&units).unwrap();
            let own = home.path().join("own");
            fs::write(&own, "of the user").unwrap();
            if is_link {
                // Like a unit that the user has masked, or that home-manager manages.
                symlink(&own, units.join(name)).unwrap();
            } else {
                fs::rename(&own, units.join(name)).unwrap();
            }
            let before = files(home.path());
            let timer = timer(home.path(), Some(&bus));
            timer.stop().unwrap();
            assert_eq!(timer.start(), Err(ApiError::ChecksNotScheduled));
            assert_eq!(files(home.path()), before);
            assert_eq!(units.join(name).is_symlink(), is_link);
            let kept = fs::read_to_string(units.join(name)).unwrap();
            assert_eq!(kept, "of the user");
            assert_eq!(bus.calls(), [""; 0]);
        }
    }
}

#[test]
fn both_applications_have_their_own_timer() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    let address = Some(bus.address.clone());
    let dev = application("io.github.robinkd.portfolio.dev");
    let dev = Timer::new(dev, home.path(), address, program("/opt/portfolio-dev"));
    let release = timer(home.path(), Some(&bus));
    release.start().unwrap();
    let only_release = files(home.path());
    dev.start().unwrap();
    assert_eq!(files(home.path()).len(), 6);
    dev.stop().unwrap();
    assert_eq!(files(home.path()), only_release);
}

#[test]
fn a_computer_without_systemd_is_told_and_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let desktop = Bus::new(&[DESKTOP]);
    let gone = Timer::new(
        application(RELEASE),
        home.path(),
        Some("unix:path=/nowhere".to_owned()),
        program("/opt/portfolio"),
    );
    // systemd reads a file line by line.
    let bus = Bus::new(&[SYSTEMD]);
    let address = Some(bus.address.clone());
    let odd = Timer::new(application(RELEASE), home.path(), address, program("/a\nb"));
    let unknown = Timer::new(application(RELEASE), home.path(), None, None);
    let without = [timer(home.path(), None), timer(home.path(), Some(&desktop))];
    for timer in without.into_iter().chain([gone, odd, unknown]) {
        assert!(!timer.is_possible());
        assert_eq!(timer.start(), Err(ApiError::ChecksNotScheduled));
        timer.stop().unwrap();
        assert!(files(home.path()).is_empty());
    }
    assert_eq!(desktop.calls(), [""; 0]);
    // What an earlier session left can still be removed.
    timer(home.path(), Some(&bus)).start().unwrap();
    timer(home.path(), None).stop().unwrap();
    assert!(files(home.path()).is_empty());
}

#[test]
fn a_folder_that_cannot_be_written_is_reported() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("systemd"), "").unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    let timer = timer(home.path(), Some(&bus));
    assert_eq!(timer.start(), Err(ApiError::ChecksNotScheduled));
    assert_eq!(files(home.path()), ["systemd"]);
}

#[test]
fn the_program_keeps_a_path_that_lasts() {
    let none = |_: &str| None;
    let lasting = |running: &str, variable: &dyn Fn(&str) -> Option<OsString>| {
        Program::lasting(running.into(), variable)
    };
    let expected = |path: &str| program(path).unwrap();
    assert_eq!(
        lasting("/usr/bin/portfolio", &none),
        expected("/usr/bin/portfolio")
    );

    let image = |name: &str| match name {
        "APPIMAGE" => Some("/home/a/Portfolio.AppImage".into()),
        "APPDIR" => Some("/tmp/.mount_Port".into()),
        _ => None,
    };
    let running = "/tmp/.mount_Port/usr/bin/portfolio";
    assert_eq!(
        lasting(running, &image),
        expected("/home/a/Portfolio.AppImage")
    );
    // Started from a terminal that is itself an AppImage.
    assert_eq!(
        lasting("/usr/bin/portfolio", &image),
        expected("/usr/bin/portfolio")
    );
    let extracted = |name: &str| match name {
        "APPDIR" => Some("/tmp/appimage_extracted_1".into()),
        name => image(name),
    };
    let running = "/tmp/appimage_extracted_1/usr/bin/portfolio";
    let extracted = lasting(running, &extracted);
    assert!(extracted.is_extracted);
    assert_eq!(extracted.path, Path::new("/home/a/Portfolio.AppImage"));
    // Not installed: the package stays until it is collected.
    let store = "/nix/store/x-portfolio/bin/.portfolio-wrapped";
    assert_eq!(lasting(store, &none), expected(store));
}

#[test]
fn the_service_starts_a_program_with_any_path() {
    let home = tempfile::tempdir().unwrap();
    // Every character that means something to systemd or to a shell.
    let folder = home.path().join(r#"100% "of" $HOME \x 'it' é"#);
    let program_path = folder.join("portfolio");
    fs::create_dir(&folder).unwrap();
    let record = home.path().join("ran");
    let script = format!("#!/bin/sh\necho \"$0 $*\" > {}\n", record.display());
    fs::write(&program_path, script).unwrap();
    fs::set_permissions(&program_path, fs::Permissions::from_mode(0o700)).unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    let address = Some(bus.address.clone());
    let timer = Timer::new(
        application(RELEASE),
        &folder,
        address,
        program(&program_path),
    );
    timer.start().unwrap();

    let units = folder.join("systemd/user");
    let service = units.join(format!("{RELEASE}.alerts.service"));
    let arguments = arguments(&fs::read_to_string(&service).unwrap());
    assert_eq!(arguments[3], program_path.to_str().unwrap());
    let run = || {
        // Without the systemd of this computer: only what is on the path given here.
        let mut command = Command::new(&arguments[0]);
        let status = command
            .args(&arguments[1..])
            .env("PATH", "/nowhere")
            .status();
        assert!(status.unwrap().success());
    };
    run();
    let ran = fs::read_to_string(&record).unwrap();
    assert_eq!(
        ran.trim(),
        format!("{} --check-alerts", program_path.display())
    );
}

#[test]
fn the_service_reads_the_data_of_the_window_and_shows_none() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    let service = format!("systemd/user/{RELEASE}.alerts.service");
    let service = home.path().join(service);
    let text = |data: Option<&str>| {
        let timer = timer(home.path(), Some(&bus)).with_data(data.map(PathBuf::from));
        timer.start().unwrap();
        fs::read_to_string(&service).unwrap()
    };
    let usual = text(None);
    assert!(!usual.contains("XDG_DATA_HOME"), "{usual}");
    // An older version at the same place, which does not know the option, would open its window.
    assert!(usual.contains("\nEnvironment=DISPLAY= WAYLAND_DISPLAY=none\n"));
    // systemd does not have the variables of a terminal.
    let chosen = text(Some(r#"/my "data" 100%"#));
    let expected = r#"Environment="XDG_DATA_HOME=/my \"data\" 100%%""#;
    assert!(chosen.contains(expected), "{chosen}");
}

/// Splits `ExecStart` as systemd does. Single quotes hold no escape here.
fn arguments(service: &str) -> Vec<String> {
    let line = service
        .lines()
        .find_map(|line| line.strip_prefix("ExecStart=:"));
    let mut rest = line.unwrap();
    let mut found = Vec::new();
    while !rest.is_empty() {
        let mut argument = String::new();
        let quote = rest.chars().next().filter(|first| "'\"".contains(*first));
        let mut characters = rest[quote.map_or(0, char::len_utf8)..].char_indices();
        let end = loop {
            match characters.next() {
                None => break rest.len(),
                Some((_, '\\')) if quote == Some('"') => {
                    argument.push(characters.next().unwrap().1);
                }
                Some((_, '%')) => argument.push(characters.next().unwrap().1),
                Some((index, next)) if Some(next) == quote => break index + 2,
                Some((index, ' ')) if quote.is_none() => break index,
                Some((_, next)) => argument.push(next),
            }
        };
        found.push(argument);
        rest = rest[end..].trim_start();
    }
    found
}

#[test]
fn the_timer_ends_by_itself_once_the_program_is_gone() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[SYSTEMD]);
    timer(home.path(), Some(&bus)).start().unwrap();
    let service = format!("systemd/user/{RELEASE}.alerts.service");
    let arguments = arguments(&fs::read_to_string(home.path().join(service)).unwrap());
    assert!(!Path::new(&arguments[3]).exists());
    // With a `systemctl` that writes down what it is asked.
    let tools = tempfile::tempdir().unwrap();
    let systemctl = tools.path().join("systemctl");
    let log = tools.path().join("log");
    fs::write(
        &systemctl,
        format!("#!/bin/sh\necho \"$*\" >> {}\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&systemctl, fs::Permissions::from_mode(0o700)).unwrap();
    let mut path = OsString::from(tools.path());
    path.push(":");
    path.push(env::var_os("PATH").unwrap());
    let mut command = Command::new(&arguments[0]);
    let ended = command.args(&arguments[1..]).env("PATH", path).output();
    let ended = ended.unwrap();
    assert!(ended.status.success() && ended.stderr.is_empty());
    assert!(files(home.path()).is_empty());
    let asked = fs::read_to_string(log).unwrap();
    let stopped = format!("--user stop {RELEASE}.alerts.timer\n--user daemon-reload\n");
    assert_eq!(asked, stopped);
}

#[test]
fn an_alert_is_shown_once_as_plain_text() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[DESKTOP]);
    let timer = timer(home.path(), Some(&bus));
    let mut data = Data::new(&home.path().join("data"), now().date());
    assert_eq!(check(&data, &timer), Outcome::Checked);
    assert_eq!(bus.calls(), [""; 0]);
    data.price("130");
    assert_eq!(check(&data, &timer), Outcome::Checked);
    let calls = bus.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[1].starts_with(NOTIFICATION), "{calls:?}");
    assert_eq!(check(&data, &timer), Outcome::Checked);
    assert_eq!(bus.calls(), [""; 0]);
    // The overview keeps it until the user has seen it.
    assert_eq!(data.unseen(), 1);
}

#[test]
fn several_checks_at_once_show_an_alert_once() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[DESKTOP]);
    let timer = timer(home.path(), Some(&bus));
    let mut data = Data::new(&home.path().join("data"), now().date());
    data.price("130");
    let folder = &data.folder;
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let client = Client::default();
                check_alerts(folder, &client, now, &timer)
            });
        }
    });
    // Each can have taken another for the window: then the next one tells it.
    check(&data, &timer);
    let calls = bus.calls();
    let shown = calls.iter().filter(|call| call.starts_with("Notify"));
    assert_eq!(shown.count(), 1);
}

#[test]
fn without_notifications_the_alert_waits_in_the_overview() {
    let home = tempfile::tempdir().unwrap();
    let empty = Bus::new(&[]);
    for bus in [None, Some(&empty)] {
        let folder = tempfile::tempdir().unwrap();
        let mut data = Data::new(folder.path(), now().date());
        data.price("130");
        assert_eq!(check(&data, &timer(home.path(), bus)), Outcome::Untold);
        assert_eq!(data.unseen(), 1);
    }
}

#[test]
fn many_alerts_are_limited_like_on_android() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[DESKTOP]);
    let mut data = Data::new(&home.path().join("data"), now().date());
    for _ in 0..24 {
        data.alert(false);
    }
    data.store.check_alerts(data.today).unwrap();
    data.price("130");
    check(&data, &timer(home.path(), Some(&bus)));
    let calls = bus.calls();
    let shown = calls.iter().filter(|call| call.starts_with("Notify"));
    assert_eq!(shown.count(), 20);
    assert_eq!(data.unseen(), 25);
}

#[test]
fn an_open_window_checks_by_itself() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[DESKTOP]);
    let mut data = Data::new(&home.path().join("data"), now().date());
    data.price("130");
    let timer = timer(home.path(), Some(&bus));
    show_open(&data.folder);
    let opened = fs::File::open(&data.folder).unwrap();
    let started = Instant::now();
    while opened.try_lock().is_ok() {
        opened.unlock().unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(check(&data, &timer), Outcome::Checked);
    assert_eq!((bus.calls().len(), data.unseen()), (0, 0));
}

#[test]
fn useless_checks_end_the_timer() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[SYSTEMD, DESKTOP]);
    let timer = timer(home.path(), Some(&bus));
    let data = Data::new(&home.path().join("data"), now().date());
    timer.start().unwrap();
    assert_eq!(check(&data, &timer), Outcome::Checked);
    assert_eq!(files(&home.path().join("systemd")).len(), 3);
    data.settings(false);
    assert_eq!(check(&data, &timer), Outcome::Useless);
    assert!(files(&home.path().join("systemd")).is_empty());
}

#[test]
fn the_setting_starts_and_stops_the_timer() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("data");
    let config = home.path().join("config");
    let bus = Bus::new(&[SYSTEMD]);
    let open = |timer: Timer| {
        let portfolio = Portfolio::in_folder(folder.clone(), now);
        let scheduler = Some(Scheduler(Box::new(timer)));
        App::scheduling(scheduler, &[], Client::default(), portfolio, None)
    };
    let set = |on: bool| json!({ "on": on, "language": "fr" });
    let settings = folder.join("background.json");

    let app = open(timer(&config, Some(&bus)));
    assert_eq!(app.ok("can_schedule_checks", json!({})), true);
    // Off by default: nothing is created.
    app.ok("set_background_checks", set(false));
    assert!(!settings.exists() && !config.exists());
    app.ok("set_background_checks", set(true));
    assert!(settings.exists());
    assert_eq!(files(&config).len(), 3);
    app.ok("set_background_checks", set(false));
    assert!(!settings.exists() && files(&config).is_empty());

    let app = open(timer(&config, None));
    assert_eq!(app.ok("can_schedule_checks", json!({})), false);
    let error = app.err("set_background_checks", set(true));
    assert_eq!(error, json!({ "code": "checks_not_scheduled" }));
    assert!(!settings.exists() && files(&config).is_empty());
    // Android starts them itself.
    let android = App::in_memory();
    assert_eq!(android.ok("can_schedule_checks", json!({})), false);
}

/// The program itself, without a display, for the user whose home is this folder.
fn run(home: &Path, bus: Option<&Bus>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_portfolio"));
    command.arg("--check-alerts").env_clear().env("HOME", home);
    // Nothing else of this computer: no display, no session.
    for name in ["PATH", "TZDIR", "LD_LIBRARY_PATH"] {
        command.envs(env::var_os(name).map(|value| (name, value)));
    }
    if let Some(bus) = bus {
        command.env("DBUS_SESSION_BUS_ADDRESS", &bus.address);
    }
    command.output().unwrap()
}

#[test]
fn the_program_checks_without_a_display() {
    let home = tempfile::tempdir().unwrap();
    let bus = Bus::new(&[DESKTOP, SYSTEMD]);
    // Never opened, then off: nothing is created.
    assert_eq!(run(home.path(), Some(&bus)).status.code(), Some(3));
    assert!(files(home.path()).is_empty());

    // The program has the clock of this computer. Midnight can pass meanwhile.
    let today = ZonedDateTime::now().date();
    // Nix also tests Portfolio Dev, built with the variable `tauri build --config` sets.
    let identifier = match option_env!("TAURI_CONFIG") {
        Some(_) => format!("{RELEASE}.dev"),
        None => RELEASE.to_owned(),
    };
    let folder = home.path().join(".local/share").join(identifier);
    let mut data = Data::new(&folder, today);
    data.price("130");
    let output = run(home.path(), Some(&bus));
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    let calls = bus.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[1].contains("Reached: €130.00"), "{calls:?}");
    assert_eq!(run(home.path(), Some(&bus)).status.code(), Some(0));
    assert_eq!(bus.calls(), [""; 0]);

    // Neither a session nor a readable file.
    assert_eq!(run(home.path(), None).status.code(), Some(0));
    drop(data);
    fs::write(
        folder.join("portfolio.db"),
        "not a database, but long enough",
    )
    .unwrap();
    let output = run(home.path(), Some(&bus));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    Settings::remove(&folder).unwrap();
    assert_eq!(run(home.path(), Some(&bus)).status.code(), Some(3));
}
