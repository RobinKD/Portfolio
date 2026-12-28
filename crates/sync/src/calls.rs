//! One session at a time on a device, also when both users press the button at once.
//!
//! Both devices then connect to each other, and must keep the same one of the two connections: the one
//! started by the device with the smaller key. The other device gives up its own call and takes the
//! connection that came in. A firewall can stop the preferred one: then the smaller key also takes what
//! came in, once its own call failed or lasted longer than [`PATIENCE`].

use std::{
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use crate::{
    Cancel, DeviceKey, Error, Result,
    channel::{Guard, POLL},
    endpoint::Inner,
    message::Message,
    session::{Link, Session},
};

const PATIENCE: Duration = Duration::from_millis(1500);
/// For the other thread to pass on a connection that came in.
const HANDOVER: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct Calls {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    slot: Slot,
    /// Since when a connection of the device called waits.
    waiting: Option<Instant>,
    /// The connection that came in, for the call to take.
    handed: Option<Result<Link>>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Slot {
    #[default]
    Free,
    Calling(DeviceKey),
    /// The call failed: a connection that waits can replace it.
    Yielding(DeviceKey),
    Taken,
}

impl Calls {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait_timeout(state, POLL)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    pub(crate) fn begin(&self, peer: DeviceKey) -> Result<()> {
        let mut state = self.lock();
        if state.slot != Slot::Free {
            return Err(Error::Busy);
        }
        *state = State {
            slot: Slot::Calling(peer),
            ..State::default()
        };
        Ok(())
    }

    /// Whether a call can go on.
    pub(crate) fn check(&self, cancel: &Cancel) -> Result<()> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let state = self.lock();
        let is_replaced = !matches!(state.slot, Slot::Calling(_));
        if is_replaced
            || state
                .waiting
                .is_some_and(|since| since.elapsed() > PATIENCE)
        {
            return Err(Error::Closed);
        }
        Ok(())
    }

    /// The connection to use, if any: the one of the call, or the one that came in meanwhile.
    pub(crate) fn end(&self, own: Result<Link>) -> Result<Link> {
        let mut state = self.lock();
        if let Slot::Calling(peer) = state.slot {
            match own {
                Ok(link) => {
                    state.slot = Slot::Taken;
                    self.changed.notify_all();
                    return Ok(link);
                }
                Err(error) if state.waiting.is_none() || error == Error::Cancelled => {
                    state.slot = Slot::Free;
                    self.changed.notify_all();
                    return Err(error);
                }
                Err(_) => {
                    state.slot = Slot::Yielding(peer);
                    self.changed.notify_all();
                }
            }
        }
        let end = Instant::now() + HANDOVER;
        while state.handed.is_none() && Instant::now() < end {
            state = self.wait(state);
        }
        let handed = state.handed.take().unwrap_or(Err(Error::Closed));
        if handed.is_err() {
            state.slot = Slot::Free;
        }
        handed
    }

    fn release(&self) {
        self.lock().slot = Slot::Free;
        self.changed.notify_all();
    }
}

/// The right to the only session, given back when dropped.
pub(crate) struct Lease(Arc<Inner>);

impl Lease {
    /// Of a slot already taken.
    pub(crate) fn new(inner: Arc<Inner>) -> Self {
        Self(inner)
    }

    pub(crate) fn inner(&self) -> &Arc<Inner> {
        &self.0
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.0.calls.release();
    }
}

/// Where a connection that came in goes.
enum Decision {
    /// It is a session of its own.
    New,
    /// It replaces the call to the same device.
    Handover,
    Refuse,
}

/// Accepts or refuses an authenticated connection of a paired device. Returns a session unless a call
/// under way took it.
pub(crate) fn admit(
    inner: &Arc<Inner>,
    mut link: Link,
    checks: &dyn Fn() -> Result<()>,
) -> Option<Session> {
    let guard = Guard::new(checks, inner.settings.message);
    match decide(inner, &link.peer, &guard) {
        Decision::New => {
            let lease = Lease::new(Arc::clone(inner));
            link.channel.send(&Message::Accept, &guard).ok()?;
            Some(Session::new(link, lease))
        }
        Decision::Handover => {
            let sent = link.channel.send(&Message::Accept, &guard);
            inner.calls.lock().handed = Some(sent.map(|()| link));
            inner.calls.changed.notify_all();
            None
        }
        Decision::Refuse => {
            link.channel.finish(&Message::Busy);
            None
        }
    }
}

/// Takes the slot unless the connection is refused.
fn decide(inner: &Inner, peer: &DeviceKey, guard: &Guard<'_>) -> Decision {
    let has_smaller_key = inner.identity.key() < *peer;
    let mut state = inner.calls.lock();
    let mut has_waited = false;
    loop {
        let decision = match state.slot {
            // After a wait, the user has cancelled the call.
            Slot::Free if !has_waited => Decision::New,
            Slot::Calling(called) if called == *peer && !has_smaller_key => Decision::Handover,
            Slot::Yielding(called) if called == *peer => Decision::Handover,
            Slot::Calling(called) if called == *peer && guard.check().is_ok() => {
                has_waited = true;
                state.waiting.get_or_insert_with(Instant::now);
                state = inner.calls.wait(state);
                continue;
            }
            _ => return Decision::Refuse,
        };
        state.slot = Slot::Taken;
        inner.calls.changed.notify_all();
        return decision;
    }
}

impl fmt::Debug for Calls {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Calls")
    }
}
