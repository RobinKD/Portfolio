//! Checks of the alerts while the window is open on Linux, with prices from a server on this
//! computer, a fake desktop and a clock that the tests move. The day starts at noon, 2025-03-31.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
};

use jiff::{Timestamp, ToSpan as _, ZonedDateTime};
use portfolio_app::{
    Portfolio,
    linux::{
        Outcome, Timer, check_alerts,
        open::{OpenChecks, check_if_due},
    },
};
use portfolio_core::domain::{Currency, Source};
use serde_json::{Value, json};
use tauri::Manager as _;
use tempfile::TempDir;

use crate::{
    background::{Data, chart, client},
    common::{App, Window, now},
    fake::Fake,
    linux::{self, Bus, DESKTOP},
    sync::pair,
};

/// Minutes since noon, for each test.
static CLOCKS: [AtomicI64; 10] = [const { AtomicI64::new(0) }; 10];

fn clock<const TEST: usize>() -> ZonedDateTime {
    let noon = now().with().hour(12).build().unwrap();
    noon + CLOCKS[TEST].load(Ordering::SeqCst).minutes()
}

/// What happens while the source answers.
type Meanwhile = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// An open window. The alert is above 120 euros, and the source says 130.
struct Open<const TEST: usize> {
    app: App,
    data: Data,
    fake: Fake,
    bus: Bus,
    timer: Timer,
    /// Chosen as a file to import or to restore.
    file: PathBuf,
    meanwhile: Meanwhile,
    _home: TempDir,
}

impl<const TEST: usize> Open<TEST> {
    /// With automatic updates, and checks without a window if `without_window`.
    fn new(without_window: bool) -> Self {
        let meanwhile = Meanwhile::default();
        let hook = Arc::clone(&meanwhile);
        let fake = Fake::new(move |_| {
            if let Some(happens) = hook.lock().unwrap().take() {
                happens();
            }
            chart("SHARE", "EUR", "130")
        });
        let mut data = Data::new();
        let share = data.asset("SHARE", Source::Yahoo, Currency::Eur);
        data.price_alert(share);
        data.arm();
        data.settings(without_window);
        let home = tempfile::tempdir().unwrap();
        let bus = Bus::new(&[DESKTOP]);
        let timer = linux::timer(home.path(), Some(&bus));
        let file = home.path().join("file");
        let app = window::<TEST>(&data, &fake, file.clone());
        app.follow(true);
        Self {
            app,
            data,
            fake,
            bus,
            timer,
            file,
            meanwhile,
            _home: home,
        }
    }

    /// Lets this time go by, then looks whether to check.
    fn after(&self, minutes: i64) {
        CLOCKS[TEST].fetch_add(minutes, Ordering::SeqCst);
        self.look(&self.app, false);
    }

    fn look(&self, app: &App, is_in_front: bool) {
        check_if_due(app.handle(), &self.timer, &|| is_in_front);
    }

    /// Number of requests so far.
    fn asked(&self) -> usize {
        self.fake.requests().len()
    }

    /// Number of notifications since the last time.
    fn shown(&self) -> usize {
        let calls = self.bus.calls();
        calls.iter().filter(|c| c.starts_with("Notify")).count()
    }

    fn unseen(&self) -> usize {
        let alerts = self.app.ok("alerts", json!({ "check": false }));
        let alerts = alerts.as_array().unwrap().iter();
        alerts.filter(|alert| !alert["unseen"].is_null()).count()
    }

    fn meanwhile(&self, happens: impl Fn(&Window) + Send + 'static) {
        let window = self.app.window.clone();
        *self.meanwhile.lock().unwrap() = Some(Box::new(move || happens(&window)));
    }
}

fn window<const TEST: usize>(data: &Data, fake: &Fake, file: PathBuf) -> App {
    let portfolio = Portfolio::in_folder(data.path().to_owned(), clock::<TEST>);
    let app = App::asking(client(fake), portfolio, Some(file));
    app.handle()
        .manage(OpenChecks::new(clock::<TEST>().timestamp()));
    app
}

impl App {
    fn follow(&self, automatic: bool) {
        let arguments = json!({ "automatic": automatic, "interface": "__CHANNEL__:9" });
        self.ok("follow_checks", arguments);
    }

    /// What the page was told since the last time.
    fn told(&self) -> Value {
        std::mem::take(&mut *self.told.lock().unwrap())
    }
}

#[test]
fn an_open_window_checks_after_an_hour_and_tells_once() {
    let open = Open::<0>::new(true);
    open.after(59);
    assert_eq!((open.asked(), open.shown()), (0, 0));
    assert_eq!(open.app.told(), Value::Null);
    open.after(1);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 1, 1));
    assert_eq!(open.app.told(), true);
    // The page reads the new price, and finds nothing more to tell.
    let list = open.app.ok("alerts", json!({ "check": true }));
    assert_eq!(list[0]["now"]["reading"]["value"], "130");
    open.after(59);
    assert_eq!(open.asked(), 1);
    open.after(1);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (2, 0, 1));
}

#[test]
fn a_window_in_front_or_without_notifications_only_tells_the_page() {
    let open = Open::<1>::new(true);
    CLOCKS[1].store(60, Ordering::SeqCst);
    open.look(&open.app, true);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 1));
    assert_eq!(open.app.told(), true);

    let open = Open::<2>::new(false);
    open.after(60);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 1));
    assert_eq!(open.app.told(), true);
}

#[test]
fn either_setting_is_enough_and_nothing_is_asked_without() {
    let open = Open::<3>::new(false);
    open.app.follow(false);
    open.after(180);
    assert_eq!((open.asked(), open.unseen()), (0, 0));
    assert_eq!(open.app.told(), Value::Null);
    open.data.settings(true);
    open.after(0);
    assert_eq!((open.asked(), open.shown()), (1, 1));
    open.data.settings(false);
    open.app.follow(true);
    open.after(60);
    assert_eq!(open.asked(), 2);
    // Without an active alert, neither.
    let alert = open.app.ok("alerts", json!({ "check": false }))[0]["alert"]["id"].clone();
    open.app.ok("delete_alert", json!({ "id": alert }));
    open.after(60);
    assert_eq!(open.asked(), 2);
}

#[test]
fn a_sleep_and_a_clock_set_back_give_one_check() {
    let open = Open::<4>::new(true);
    open.after(9 * 60);
    open.after(1);
    assert_eq!((open.asked(), open.shown()), (1, 1));
    open.after(-300);
    open.after(1);
    assert_eq!(open.asked(), 2);
    open.after(59);
    assert_eq!((open.asked(), open.shown()), (3, 0));
}

#[test]
fn an_update_of_the_page_comes_first() {
    let open = Open::<5>::new(true);
    open.app.ok("begin_update", json!({}));
    open.after(60);
    assert_eq!(open.asked(), 0);
    // Of one asset only.
    open.app.ok("end_update", json!({ "whole": false }));
    // The next one starts while the source answers: nothing is recorded.
    open.meanwhile(|window| {
        window.ok("begin_update", json!({}));
    });
    open.after(0);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 0));
    assert_eq!(open.app.told(), Value::Null);
    open.app.ok("end_update", json!({ "whole": true }));
    open.after(59);
    assert_eq!(open.asked(), 1);
    open.after(1);
    assert_eq!((open.asked(), open.shown()), (2, 1));
}

#[test]
fn answers_older_than_an_update_of_the_page_are_left_out() {
    let open = Open::<9>::new(true);
    // From beginning to end while the source answers. The page then has a newer price.
    open.meanwhile(|window| {
        window.ok("begin_update", json!({}));
        window.ok("end_update", json!({ "whole": true }));
    });
    open.after(60);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 0));
    assert_eq!(open.app.told(), Value::Null);
    open.after(59);
    assert_eq!(open.asked(), 1);
    open.after(1);
    assert_eq!((open.asked(), open.shown()), (2, 1));
}

#[test]
fn a_restore_comes_first() {
    let open = Open::<6>::new(true);
    let (file, title) = (open.file.clone(), json!({ "title": "Backup" }));
    open.data.store.back_up(&file).unwrap();
    // As long as the user looks at it.
    open.app.ok("import_backup", title.clone());
    open.after(60);
    assert_eq!(open.asked(), 0);
    open.app.ok("forget_backup", json!({}));
    // From beginning to end while the source answers.
    open.meanwhile(move |window| {
        let id = window.ok("import_backup", title.clone())["id"].clone();
        window.ok("restore_backup", json!({ "id": id }));
    });
    open.after(0);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 0));
    // A restored alert starts anew: what is already true is not told.
    open.after(0);
    assert_eq!(open.asked(), 2);
}

#[test]
fn an_import_comes_first() {
    let open = Open::<7>::new(true);
    std::fs::write(&open.file, "Date,Asset\n2025-03-28,World\n").unwrap();
    open.app.ok("open_import", json!({ "title": "Import" }));
    open.after(60);
    assert_eq!(open.asked(), 0);
    open.app.ok("forget_import", json!({}));
    open.after(0);
    assert_eq!((open.asked(), open.shown()), (1, 1));
}

#[test]
fn two_windows_and_the_timer_tell_an_alert_once() {
    let open = Open::<8>::new(true);
    let other = window::<8>(&open.data, &open.fake, open.file.clone());
    other.follow(true);
    CLOCKS[8].store(60, Ordering::SeqCst);
    // The window is closed while the source answers: nothing was recorded, and the timer goes on.
    open.meanwhile(|window| {
        let closed = json!({ "automatic": false, "interface": "__CHANNEL__:9" });
        window.ok("follow_checks", closed);
    });
    open.data.settings(false);
    open.look(&open.app, false);
    assert_eq!((open.asked(), open.shown(), open.unseen()), (1, 0, 0));
    open.data.settings(true);
    let (path, source, timer) = (open.data.path(), client(&open.fake), &open.timer);
    let check_once = || check_alerts(path, &source, clock::<8>, timer);
    std::thread::scope(|scope| {
        for app in [&open.app, &other] {
            let app = app.handle().clone();
            scope.spawn(move || check_if_due(&app, timer, &|| false));
        }
        scope.spawn(check_once);
    });
    assert_eq!((open.shown(), open.unseen()), (1, 1));
    assert_eq!((check_once(), open.shown()), (Outcome::Checked, 0));
}

#[test]
fn a_synchronisation_comes_first() {
    let home = tempfile::tempdir().unwrap();
    let mut data = linux::Data::new(&home.path().join("one"), now().date());
    let (one, two) = pair(&home);
    let opened = now().timestamp() - 2.hours();
    one.app.handle().manage(OpenChecks::new(opened));
    data.price("130");
    let bus = Bus::new(&[DESKTOP]);
    let timer = linux::timer(home.path(), Some(&bus));
    let look = || check_if_due(one.app.handle(), &timer, &|| false);
    // The other device does not answer any more.
    two.app.set_in_front(false);
    one.start();
    look();
    assert_ne!(one.state()["activity"], Value::Null);
    assert_eq!((data.unseen(), bus.calls().len()), (0, 0));
    one.app.ok("cancel_sync", json!({}));
    one.wait(|state| state["activity"].is_null());
    look();
    assert_eq!((data.unseen(), bus.calls().len()), (1, 2));
}

#[test]
fn a_portfolio_without_a_folder_checks_nothing() {
    let app = App::demo();
    let opened = Timestamp::UNIX_EPOCH;
    app.handle().manage(OpenChecks::new(opened));
    app.follow(true);
    let home = tempfile::tempdir().unwrap();
    let timer = linux::timer(home.path(), None);
    check_if_due(app.handle(), &timer, &|| false);
    assert_eq!(app.told(), Value::Null);
}
