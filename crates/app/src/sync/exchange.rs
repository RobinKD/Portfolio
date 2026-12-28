//! One synchronisation: both devices send their whole portfolio, then each merges what it received.
//!
//! Each device commits by itself, after it has received everything. An interruption leaves each
//! portfolio as it was or merged, and the next synchronisation repairs the difference.

use std::{
    io::{BufWriter, empty, sink},
    panic::{AssertUnwindSafe, catch_unwind},
    thread,
    time::{Duration, Instant, SystemTime},
};

use portfolio_core::Store;
use portfolio_sync::{Cancel, Error, Offer, Progress, Session};
use tauri::{AppHandle, Manager, Runtime};

use super::{
    Activity, LastSync, Result, Step, Synchroniser,
    copy::{self, Copy, MAX_LENGTH, PURPOSE},
    now,
};
use crate::{ApiError, Portfolio};

/// Beyond, the latest change may not be the last one: nothing is merged. The difference is only known
/// to about a minute.
const MAX_CLOCK_DIFFERENCE: u64 = 5 * 60;
/// For the merge before to end. The other device waits longer.
const TURN: Duration = Duration::from_secs(45);
/// For a session that came in at the same time to be announced.
const ANNOUNCED: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(50);

/// Calls a device in a thread. The interface follows the state.
pub(super) fn start<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<()> {
    app.state::<Portfolio>().folder()?;
    let cancel = Cancel::default();
    let (number, endpoint, key, address) = app.state::<Synchroniser>().update(|state| {
        if state.activity.is_some() {
            return Err(ApiError::SyncBusy);
        }
        let number = state.next_number();
        let missing = ApiError::NotFound { entity: "device" };
        let known = state.known.as_ref().ok_or(missing.clone())?;
        let key = known.devices.key_of(id)?;
        let address = known.devices.find(&key).ok_or(missing)?.address;
        let endpoint = known.endpoint.clone();
        state.activity = Some(Activity {
            number,
            peer: key,
            is_incoming: false,
            step: Step::Connecting,
            percent: None,
            cancel: cancel.clone(),
        });
        state.last = None;
        Ok((number, endpoint, key, address))
    })?;
    in_thread(app, number, move |app| {
        let stage = |stage| set_step(app, number, Step::from(stage));
        match endpoint.connect(&key, &[address], &cancel, &stage) {
            Ok(session) => run(app, number, session, &cancel),
            Err(Error::Busy) => {
                // The same device called just before: its session replaces this one.
                wait(ANNOUNCED, || (!runs(app, number)).then_some(()));
                Err(ApiError::SyncBusy)
            }
            Err(error) => Err(error.into()),
        }
    });
    Ok(())
}

/// Takes a session that the other device started.
pub(super) fn answer<R: Runtime>(app: &AppHandle<R>, session: Session) {
    let app = app.clone();
    // Without a thread, the session is dropped, which the other device notices.
    let _ = thread::Builder::new().spawn(move || {
        let cancel = Cancel::default();
        let peer = session.peer();
        let turn = wait(TURN, || {
            app.state::<Synchroniser>().update(|state| {
                let is_free = state.activity.as_ref().is_none_or(|activity| {
                    // This device called the same one, too late.
                    activity.peer == peer
                        && matches!(activity.step, Step::Connecting | Step::Searching)
                });
                if !is_free {
                    return None;
                }
                let number = state.next_number();
                state.activity = Some(Activity {
                    number,
                    peer,
                    is_incoming: true,
                    step: Step::Preparing,
                    percent: None,
                    cancel: cancel.clone(),
                });
                state.last = None;
                Some(number)
            })
        });
        match turn {
            Some(number) => in_thread(&app, number, move |app| run(app, number, session, &cancel)),
            None => stop(session),
        }
    });
}

/// Runs a synchronisation to its end, which it records.
fn in_thread<R: Runtime>(
    app: &AppHandle<R>,
    number: u32,
    work: impl FnOnce(&AppHandle<R>) -> Result<u32> + Send + 'static,
) {
    let running = app.clone();
    let started = thread::Builder::new().spawn(move || {
        // After a panic, the next synchronisation must still be possible.
        let done = catch_unwind(AssertUnwindSafe(|| work(&running)));
        end(&running, number, done.unwrap_or(Err(ApiError::SyncFailed)));
    });
    if started.is_err() {
        end(app, number, Err(ApiError::SyncFailed));
    }
}

/// Unless another one has replaced it.
fn end<R: Runtime>(app: &AppHandle<R>, number: u32, done: Result<u32>) {
    let time = now(app).to_string();
    app.state::<Synchroniser>().update(|state| {
        let Some(activity) = state.activity.take_if(|activity| activity.number == number) else {
            return;
        };
        let (merge, error) = match done {
            Ok(merge) => (Some(merge), None),
            Err(error) => (None, Some(error)),
        };
        let device = state
            .devices()
            .iter()
            .find(|device| device.key == activity.peer);
        state.last = Some(LastSync {
            number,
            id: device.map(super::devices::Device::id).unwrap_or_default(),
            device: state.name_of(&activity.peer),
            is_incoming: activity.is_incoming,
            time,
            merge,
            error,
        });
    });
}

/// Exchanges both portfolios and merges the one received. Returns the number of the merge.
fn run<R: Runtime>(
    app: &AppHandle<R>,
    number: u32,
    session: Session,
    cancel: &Cancel,
) -> Result<u32> {
    let portfolio = app.state::<Portfolio>();
    let peer = session.peer();
    set_step(app, number, Step::Preparing);
    let prepared = portfolio.workspace().and_then(|workspace| {
        let target = tempfile::tempfile_in(&workspace).map_err(|_| ApiError::StoreUnavailable)?;
        Ok((Copy::of(&portfolio)?, target, workspace))
    });
    let (mut copy, target, workspace) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            stop(session);
            return Err(error);
        }
    };
    let offer = Offer {
        purpose: PURPOSE,
        version: Store::SCHEMA_VERSION,
        length: copy.length,
        accept: MAX_LENGTH,
        now: SystemTime::now(),
    };
    set_step(app, number, Step::Exchanging);
    let mut target = BufWriter::new(target);
    let mut shown = None;
    let received = session.exchange(
        &offer,
        &mut copy.content,
        &mut target,
        cancel,
        &mut |done| {
            let percent = percent(done);
            // Not at each message.
            if shown != Some(percent) {
                shown = Some(percent);
                change(app, number, |activity| activity.percent = Some(percent));
            }
        },
    )?;
    if received.clock_ahead.unsigned_abs() > MAX_CLOCK_DIFFERENCE {
        return Err(ApiError::ClocksDiffer {
            minutes: received.clock_ahead / 60,
        });
    }
    set_step(app, number, Step::Merging);
    let target = target
        .into_inner()
        .map_err(|_| ApiError::StoreUnavailable)?;
    let merge = portfolio.merge_received(&copy::read(target, &workspace)?, copy.restores)?;
    let folder = portfolio.folder()?;
    let time = now(app);
    app.state::<Synchroniser>().update(|state| {
        let devices = state.known.as_mut().map(|known| &mut known.devices);
        if let Some(devices) = devices
            && let Some(device) = devices.find_mut(&peer)
        {
            device.address = received.address;
            device.synchronised = Some(time);
            // The merge counts, even if this cannot be saved.
            let _ = devices.save(folder);
        }
    });
    Ok(merge)
}

/// Tells the other device that this one cannot go on. Dropping the session would look like a broken
/// connection.
fn stop(session: Session) {
    let cancel = Cancel::default();
    cancel.cancel();
    let offer = Offer {
        purpose: PURPOSE,
        version: Store::SCHEMA_VERSION,
        length: 0,
        accept: 0,
        now: SystemTime::now(),
    };
    let _ = session.exchange(&offer, &mut empty(), &mut sink(), &cancel, &mut |_| {});
}

fn percent(progress: Progress) -> u8 {
    let all = progress.to_send.saturating_add(progress.to_receive).max(1);
    let done = progress.sent.saturating_add(progress.received);
    u8::try_from(done.saturating_mul(100) / all).unwrap_or(100)
}

fn set_step<R: Runtime>(app: &AppHandle<R>, number: u32, step: Step) {
    change(app, number, |activity| {
        activity.step = step;
        activity.percent = None;
    });
}

fn change<R: Runtime>(app: &AppHandle<R>, number: u32, change: impl FnOnce(&mut Activity)) {
    app.state::<Synchroniser>().update(|state| {
        if let Some(activity) = state.activity.as_mut().filter(|now| now.number == number) {
            change(activity);
        }
    });
}

fn runs<R: Runtime>(app: &AppHandle<R>, number: u32) -> bool {
    app.state::<Synchroniser>()
        .update(|state| state.runs(number))
}

/// Asks again until there is an answer, at most for this time.
fn wait<T>(time: Duration, mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + time;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() >= end {
            return answer;
        }
        thread::sleep(POLL);
    }
}
