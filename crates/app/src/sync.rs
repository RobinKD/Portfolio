//! Pairing with the other devices of the user, and synchronising with them over the local network.
//!
//! The commands change the [`State`] or start a thread, and the interface follows it through a
//! channel. This device listens only while the application is in front and either a device is paired or
//! the pairing is open. Nothing happens before the user opens the pairing for the first time.
//!
//! Locks: never take the portfolio while the state is locked.

mod copy;
mod devices;
mod exchange;
mod listening;

use std::{
    fmt,
    net::SocketAddr,
    sync::{Mutex, PoisonError},
};

use jiff::Timestamp;
use portfolio_sync::{
    Cancel, DeviceKey, Endpoint, Identity, Listener, PairingCode, QrImage, Settings, Stage,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, ipc::Channel};

use crate::{ApiError, Portfolio};
use devices::{Devices, device_name, own_name};

type Result<T> = std::result::Result<T, ApiError>;

/// This device among those of the user. Managed by Tauri, next to the [`Portfolio`].
pub struct Synchroniser {
    settings: Settings,
    state: Mutex<State>,
}

struct State {
    /// Android stops what is behind another application.
    is_in_front: bool,
    known: Option<Known>,
    /// Why the listener could not start.
    unreachable: Option<ApiError>,
    pairing: Option<Pairing>,
    /// The device paired since the pairing was opened.
    paired: Option<DeviceKey>,
    activity: Option<Activity>,
    last: Option<LastSync>,
    /// The last number given to an activity or a listener.
    number: u32,
    interface: Option<Channel<SyncData>>,
    /// What the interface knows.
    told: Option<SyncData>,
}

/// This device, once it has a key.
struct Known {
    devices: Devices,
    endpoint: Endpoint,
    /// With its number.
    listener: Option<(u32, Listener)>,
}

/// The pairing while it is open.
#[derive(Default)]
struct Pairing {
    code: Option<PairingCode>,
    /// Those of this device when the code was made.
    addresses: Vec<SocketAddr>,
    error: Option<ApiError>,
    /// Something on the network has another version of the protocol.
    is_other_version: bool,
    /// Of the code of the other device that is being tried.
    cancel: Cancel,
}

/// A synchronisation under way.
struct Activity {
    number: u32,
    peer: DeviceKey,
    /// Whether the other device started it.
    is_incoming: bool,
    step: Step,
    percent: Option<u8>,
    cancel: Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    Connecting,
    Searching,
    Preparing,
    Exchanging,
    /// Too late to cancel.
    Merging,
}

/// How the last synchronisation ended, on this device only.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct LastSync {
    number: u32,
    /// To try again.
    id: String,
    device: String,
    is_incoming: bool,
    /// Number of the merge, if it succeeded.
    merge: Option<u32>,
    error: Option<ApiError>,
}

/// The state as the interface shows it. It holds no key but in the identifiers, which are not shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncData {
    devices: Vec<DeviceData>,
    unreachable: Option<ApiError>,
    pairing: Option<PairingData>,
    /// Identifier of the device just paired.
    paired: Option<String>,
    activity: Option<ActivityData>,
    last: Option<LastSync>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct DeviceData {
    id: String,
    name: String,
    /// UTC time of the last success.
    synchronised: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairingData {
    /// For each address of this device, the best first. Empty while there is no valid code.
    codes: Vec<CodeData>,
    /// One for all addresses.
    qr: Option<QrData>,
    error: Option<ApiError>,
    is_other_version: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct CodeData {
    address: String,
    written: String,
}

/// A QR code as the interface draws it.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct QrData {
    size: usize,
    path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ActivityData {
    device: String,
    is_incoming: bool,
    step: Step,
    percent: Option<u8>,
}

impl Synchroniser {
    /// `settings` tell which network and ports to use.
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        let state = State {
            is_in_front: true,
            known: None,
            unreachable: None,
            pairing: None,
            paired: None,
            activity: None,
            last: None,
            number: 0,
            interface: None,
            told: None,
        };
        Self {
            settings,
            state: Mutex::new(state),
        }
    }

    /// Whether a synchronisation is under way.
    #[cfg(target_os = "linux")]
    pub(crate) fn is_busy(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.activity.is_some()
    }

    /// Changes the state, then tells the interface.
    fn update<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let result = change(&mut state);
        state.tell();
        result
    }
}

impl fmt::Debug for Synchroniser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Synchroniser").finish_non_exhaustive()
    }
}

impl State {
    fn next_number(&mut self) -> u32 {
        self.number += 1;
        self.number
    }

    /// This device, with a new key if it has none. The key is saved with the first paired device.
    fn known(&mut self, settings: &Settings) -> Result<&mut Known> {
        let known = match self.known.take() {
            Some(known) => known,
            None => Known::new(Devices::new()?, settings)?,
        };
        Ok(self.known.insert(known))
    }

    /// Refuses the code from now on, and gives up one being tried.
    fn end_pairing(&mut self) {
        if let Some(pairing) = self.pairing.take() {
            pairing.cancel.cancel();
        }
        let listener = self
            .known
            .as_ref()
            .and_then(|known| known.listener.as_ref());
        if let Some((_, listener)) = listener {
            listener.close_pairing();
        }
        self.paired = None;
    }

    fn devices(&self) -> &[devices::Device] {
        self.known
            .as_ref()
            .map_or(&[], |known| &known.devices.paired)
    }

    fn name_of(&self, key: &DeviceKey) -> String {
        let device = self.devices().iter().find(|device| device.key == *key);
        device.map(|device| device.name.clone()).unwrap_or_default()
    }

    /// Whether this is still the synchronisation under way.
    fn runs(&self, number: u32) -> bool {
        self.activity
            .as_ref()
            .is_some_and(|activity| activity.number == number)
    }

    fn tell(&mut self) {
        let Some(interface) = &self.interface else {
            return;
        };
        let data = SyncData::from(&*self);
        if self.told.as_ref() != Some(&data) {
            // It fails only without a window.
            let _ = interface.send(data.clone());
            self.told = Some(data);
        }
    }
}

impl Known {
    fn new(devices: Devices, settings: &Settings) -> Result<Self> {
        let identity = Identity::from_bytes(devices.identity.private_bytes())?;
        let keys = devices.paired.iter().map(|device| device.key);
        let endpoint = Endpoint::new(identity, &own_name(), keys, settings.clone());
        Ok(Self {
            devices,
            endpoint,
            listener: None,
        })
    }
}

impl From<&State> for SyncData {
    fn from(state: &State) -> Self {
        let devices = state.devices().iter().map(|device| DeviceData {
            id: device.id(),
            name: device.name.clone(),
            synchronised: device.synchronised.map(|time| time.to_string()),
        });
        let pairing = state.pairing.as_ref().map(|pairing| PairingData {
            codes: pairing.code.as_ref().map(codes).unwrap_or_default(),
            // Without it, the written code is enough.
            qr: pairing.code.as_ref().and_then(|code| {
                let QrImage { size, path } = code.image().ok()?;
                Some(QrData { size, path })
            }),
            error: pairing.error.clone(),
            is_other_version: pairing.is_other_version,
        });
        let paired = state.devices().iter();
        let paired = paired.filter(|device| Some(device.key) == state.paired);
        let activity = state.activity.as_ref().map(|activity| ActivityData {
            device: state.name_of(&activity.peer),
            is_incoming: activity.is_incoming,
            step: activity.step,
            percent: activity.percent,
        });
        Self {
            devices: devices.collect(),
            unreachable: state.unreachable.clone(),
            pairing,
            paired: paired.map(devices::Device::id).next(),
            activity,
            last: state.last.clone(),
        }
    }
}

/// The written code holds one address: the user chooses which if there are several.
fn codes(code: &PairingCode) -> Vec<CodeData> {
    let codes = code.addresses().into_iter().filter_map(|address| {
        let SocketAddr::V4(address) = address else {
            return None;
        };
        Some(CodeData {
            address: address.ip().to_string(),
            written: code.with_first(*address.ip()).written(),
        })
    });
    codes.collect()
}

impl From<Stage> for Step {
    fn from(stage: Stage) -> Self {
        match stage {
            Stage::Connecting => Self::Connecting,
            Stage::Searching => Self::Searching,
        }
    }
}

/// Listens again if devices were paired before. Does nothing in the demo.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let synchroniser = app.state::<Synchroniser>();
    // Without its folder, the portfolio already says why nothing works.
    let Ok(folder) = app.state::<Portfolio>().folder().map(ToOwned::to_owned) else {
        return;
    };
    let loaded = Devices::load(&folder).and_then(|found| {
        found
            .map(|devices| Known::new(devices, &synchroniser.settings))
            .transpose()
    });
    synchroniser.update(|state| match loaded {
        Ok(known) => state.known = known,
        Err(error) => state.unreachable = Some(error),
    });
    listening::follow(app);
}

/// Tells the interface everything, now and after each change, until it asks again.
pub fn watch<R: Runtime>(app: &AppHandle<R>, interface: Channel<SyncData>) -> Result<()> {
    app.state::<Portfolio>().folder()?;
    app.state::<Synchroniser>().update(|state| {
        // A page that opens is in front, also in an activity that Android has made anew.
        state.is_in_front = true;
        // It has no dialog open: nobody would see that a code of the page before is still good.
        state.end_pairing();
        state.interface = Some(interface);
        state.told = None;
    });
    listening::follow(app);
    Ok(())
}

/// Opens the pairing, or shows a new code.
pub fn open_pairing<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    app.state::<Portfolio>().folder()?;
    let synchroniser = app.state::<Synchroniser>();
    synchroniser.update(|state| {
        state.known(&synchroniser.settings)?;
        state.paired = None;
        state.pairing = Some(Pairing::default());
        Ok::<_, ApiError>(())
    })?;
    listening::follow(app);
    synchroniser.update(listening::refresh_code);
    Ok(())
}

pub fn close_pairing<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Synchroniser>().update(State::end_pairing);
    listening::follow(app);
}

/// Pairs with the device that shows this code. Blocks until it answers.
pub fn enter_code<R: Runtime>(app: &AppHandle<R>, text: &str) -> Result<()> {
    let code = PairingCode::parse(text)?;
    let synchroniser = app.state::<Synchroniser>();
    let (endpoint, cancel) = synchroniser.update(|state| {
        let pairing = state.pairing.as_ref().ok_or(ApiError::SyncCancelled)?;
        let cancel = pairing.cancel.clone();
        let known = state.known(&synchroniser.settings)?;
        Ok::<_, ApiError>((known.endpoint.clone(), cancel))
    })?;
    let paired = endpoint.pair(&code, &cancel)?;
    remember(app, paired)
}

/// Saves the key of the new device, and only then lets it in.
fn remember<R: Runtime>(app: &AppHandle<R>, paired: portfolio_sync::Paired) -> Result<()> {
    let folder = app.state::<Portfolio>().folder()?.to_owned();
    app.state::<Synchroniser>().update(|state| {
        let known = state.known.as_mut().ok_or(ApiError::SyncFailed)?;
        let key = paired.key;
        let is_new = known.devices.find(&key).is_none();
        known.devices.add(paired);
        if let Err(error) = known.devices.save(&folder) {
            if is_new {
                known.devices.paired.retain(|device| device.key != key);
            }
            return Err(error);
        }
        known.endpoint.trust(key);
        if let Some((_, listener)) = &known.listener {
            listener.close_pairing();
        }
        if let Some(pairing) = &mut state.pairing {
            pairing.code = None;
            pairing.error = None;
        }
        state.paired = Some(key);
        Ok(())
    })?;
    listening::follow(app);
    Ok(())
}

pub fn rename<R: Runtime>(app: &AppHandle<R>, id: &str, name: &str) -> Result<()> {
    let folder = app.state::<Portfolio>().folder()?.to_owned();
    let name = device_name(name)?;
    app.state::<Synchroniser>().update(|state| {
        let missing = ApiError::NotFound { entity: "device" };
        let devices = &mut state.known.as_mut().ok_or(missing.clone())?.devices;
        let key = devices.key_of(id)?;
        let device = devices.find_mut(&key).ok_or(missing)?;
        let before = std::mem::replace(&mut device.name, name);
        devices.save(&folder).inspect_err(|_| {
            if let Some(device) = devices.find_mut(&key) {
                device.name = before;
            }
        })
    })
}

/// Ends the access of a device at once, even if the file cannot be written.
pub fn forget<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<()> {
    let folder = app.state::<Portfolio>().folder()?.to_owned();
    let saved = app.state::<Synchroniser>().update(|state| {
        let missing = ApiError::NotFound { entity: "device" };
        let known = state.known.as_mut().ok_or(missing)?;
        let key = known.devices.key_of(id)?;
        known.endpoint.forget(&key);
        known.devices.paired.retain(|device| device.key != key);
        let saved = known.devices.save(&folder);
        if let Some(activity) = state.activity.as_ref().filter(|now| now.peer == key) {
            activity.cancel.cancel();
        }
        if known.devices.paired.is_empty() && state.pairing.is_none() {
            // Its file is gone: the next pairing starts with a new key.
            state.known = None;
        }
        saved
    });
    listening::follow(app);
    saved
}

/// Follows the window on Android. A computer stays reachable behind other windows.
pub fn set_in_front<R: Runtime>(app: &AppHandle<R>, is_in_front: bool) {
    let set = |state: &mut State| state.is_in_front = is_in_front;
    app.state::<Synchroniser>().update(set);
    listening::follow(app);
}

/// Starts a synchronisation, which goes on in a thread of its own.
pub fn synchronise<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<()> {
    exchange::start(app, id)
}

pub fn cancel<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Synchroniser>().update(|state| {
        if let Some(activity) = &state.activity {
            activity.cancel.cancel();
        }
    });
}

/// Of an activity that ends now.
fn now<R: Runtime>(app: &AppHandle<R>) -> Timestamp {
    app.state::<Portfolio>().now().timestamp()
}
