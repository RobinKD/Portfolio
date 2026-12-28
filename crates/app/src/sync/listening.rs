//! Being reachable by the other devices, and what comes from them.

use std::{
    net::SocketAddr,
    sync::mpsc::{Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

use portfolio_sync::{Event, PairingEnd};
use tauri::{AppHandle, Manager, Runtime};

use super::{State, Synchroniser, exchange, remember};
use crate::ApiError;

/// Time to walk to the other device and type the code.
const PAIRING_TIME: Duration = Duration::from_secs(10 * 60);
/// How soon a code follows a new address of this device.
const TICK: Duration = Duration::from_secs(1);

/// Starts or stops listening, as the state asks for.
pub(super) fn follow<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Synchroniser>().update(|state| {
        let number = state.next_number();
        let is_open = state.pairing.is_some();
        let Some(known) = &mut state.known else {
            return;
        };
        let is_wanted = state.is_in_front && (is_open || !known.devices.paired.is_empty());
        if !is_wanted {
            known.listener = None;
            state.unreachable = None;
            if let Some(pairing) = &mut state.pairing {
                pairing.code = None;
            }
        } else if known.listener.is_none() {
            let started = known.endpoint.listen().map_err(ApiError::from);
            let started = started.and_then(|(listener, events)| {
                let app = app.clone();
                thread::Builder::new()
                    .spawn(move || receive(&app, number, &events))
                    .map_err(|_| ApiError::SyncFailed)?;
                Ok(listener)
            });
            match started {
                Ok(listener) => {
                    known.listener = Some((number, listener));
                    state.unreachable = None;
                }
                Err(error) => state.unreachable = Some(error),
            }
        }
    });
}

/// Shows a code that is good for the addresses of now. One that ended waits for the user.
pub(super) fn refresh_code(state: &mut State) {
    let Some(pairing) = state.pairing.as_mut().filter(|_| state.paired.is_none()) else {
        return;
    };
    let listener = state
        .known
        .as_ref()
        .and_then(|known| known.listener.as_ref());
    let Some((_, listener)) = listener else {
        pairing.code = None;
        pairing.error.clone_from(&state.unreachable);
        return;
    };
    if !matches!(pairing.error, None | Some(ApiError::NoNetwork)) {
        return;
    }
    let mut addresses: Vec<SocketAddr> = listener.addresses();
    addresses.sort_unstable();
    if pairing.code.is_some() && pairing.addresses == addresses {
        return;
    }
    pairing.addresses = addresses;
    match listener.open_pairing(PAIRING_TIME) {
        Ok(code) => {
            pairing.code = Some(code);
            pairing.error = None;
        }
        Err(error) => {
            listener.close_pairing();
            pairing.code = None;
            pairing.error = Some(error.into());
        }
    }
}

/// Takes all events of a listener until it is dropped.
fn receive<R: Runtime>(app: &AppHandle<R>, number: u32, events: &Receiver<Event>) {
    let synchroniser = app.state::<Synchroniser>();
    // Those already waiting when the listener is dropped still arrive.
    let is_current = |state: &State| {
        let listener = state
            .known
            .as_ref()
            .and_then(|known| known.listener.as_ref());
        listener.is_some_and(|(current, _)| *current == number)
    };
    loop {
        match events.recv_timeout(TICK) {
            Ok(Event::Session(session)) => {
                if synchroniser.update(|state| is_current(state)) {
                    exchange::answer(app, session);
                }
            }
            // Also just after the pairing was closed: the other device already counts on it.
            Ok(Event::Paired(paired)) => {
                if let Err(error) = remember(app, paired) {
                    end_code(app, error);
                }
            }
            Ok(Event::PairingEnded(end)) => end_code(
                app,
                match end {
                    PairingEnd::Expired => ApiError::PairingExpired,
                    PairingEnd::TooManyAttempts => ApiError::PairingAttempts,
                    PairingEnd::Interrupted => ApiError::PairingInterrupted,
                },
            ),
            Ok(Event::OtherVersion) => synchroniser.update(|state| {
                if let Some(pairing) = &mut state.pairing {
                    pairing.is_other_version = true;
                }
            }),
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => synchroniser.update(|state| {
                if is_current(state) {
                    refresh_code(state);
                }
            }),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn end_code<R: Runtime>(app: &AppHandle<R>, error: ApiError) {
    app.state::<Synchroniser>().update(|state| {
        if let Some(pairing) = &mut state.pairing {
            pairing.code = None;
            pairing.error = Some(error);
        }
    });
}
