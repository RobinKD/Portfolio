//! The key of this device and the devices paired with it, in a file that only this application reads.
//!
//! It is next to the database and not in it: backups, exports and merges never contain it, and
//! restoring a backup does not change it.

use std::{
    fmt::Write as _,
    fs,
    io::{self, Write as _},
    net::SocketAddr,
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use portfolio_core::{domain::Name, replace_file};
use portfolio_sync::{DeviceKey, Identity, KEY_LENGTH, Paired};
use serde::{Deserialize, Serialize};

use crate::ApiError;

const FILE_NAME: &str = "devices.json";
/// More than any user types, and short enough for a phone.
const MAX_NAME: usize = 40;

/// A device paired with this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub key: DeviceKey,
    /// Given by the device itself, or its address, then chosen by the user.
    pub name: String,
    /// Where it was last.
    pub address: SocketAddr,
    pub synchronised: Option<Timestamp>,
}

impl Device {
    /// What the interface calls it, which is never shown.
    pub fn id(&self) -> String {
        to_hex(self.key.as_bytes())
    }
}

/// This device and those it knows.
#[derive(Debug)]
pub struct Devices {
    pub identity: Identity,
    pub paired: Vec<Device>,
}

#[derive(Serialize, Deserialize)]
struct StoredDevices {
    private_key: String,
    devices: Vec<StoredDevice>,
}

#[derive(Serialize, Deserialize)]
struct StoredDevice {
    key: String,
    name: String,
    address: SocketAddr,
    synchronised: Option<String>,
}

impl Devices {
    /// With a new key and no other device.
    pub fn new() -> Result<Self, ApiError> {
        Ok(Self {
            identity: Identity::generate()?,
            paired: Vec::new(),
        })
    }

    /// Those of the folder. `None` before the first pairing, and for a file that is damaged: the
    /// devices must then be paired again.
    pub fn load(folder: &Path) -> Result<Option<Self>, ApiError> {
        match fs::read(path(folder)) {
            Ok(content) => Ok(serde_json::from_slice(&content).ok().and_then(Self::read)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(ApiError::StoreUnavailable),
        }
    }

    fn read(stored: StoredDevices) -> Option<Self> {
        let paired = stored.devices.into_iter().map(|device| {
            Some(Device {
                key: DeviceKey::from_bytes(from_hex(&device.key)?),
                name: device.name,
                address: device.address,
                synchronised: device.synchronised.and_then(|time| time.parse().ok()),
            })
        });
        Some(Self {
            identity: Identity::from_bytes(&from_hex(&stored.private_key)?).ok()?,
            paired: paired.collect::<Option<_>>()?,
        })
    }

    /// Without any device left, the key goes too: those forgotten can no longer recognise this one.
    pub fn save(&self, folder: &Path) -> Result<(), ApiError> {
        let failed = |_| ApiError::StoreUnavailable;
        if self.paired.is_empty() {
            return match fs::remove_file(path(folder)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(failed(error)),
                _ => Ok(()),
            };
        }
        let devices = self.paired.iter().map(|device| StoredDevice {
            key: device.id(),
            name: device.name.clone(),
            address: device.address,
            synchronised: device.synchronised.map(|time| time.to_string()),
        });
        let stored = StoredDevices {
            private_key: to_hex(self.identity.private_bytes()),
            devices: devices.collect(),
        };
        let content = serde_json::to_vec(&stored).map_err(|_| ApiError::StoreUnavailable)?;
        // Readable by its owner only, and complete or absent.
        replace_file(&path(folder), |file| Ok(file.write_all(&content)?))
            .map_err(|_| ApiError::StoreUnavailable)
    }

    /// Adds a device, or follows one paired again, which keeps the name the user chose. One that was
    /// installed again or forgot its only device has a new key: only the user can tell it from another
    /// one, so names are never the same.
    pub fn add(&mut self, new: Paired) {
        if let Some(known) = self.find_mut(&new.key) {
            known.address = new.address;
            return;
        }
        let name = if new.name.is_empty() {
            new.address.ip().to_string()
        } else {
            new.name
        };
        let others = (2..).map(|number| format!("{name} ({number})"));
        let is_taken = |name: &String| self.paired.iter().any(|device| device.name == *name);
        let name = std::iter::once(name.clone())
            .chain(others)
            .find(|name| !is_taken(name))
            .unwrap_or(name);
        self.paired.push(Device {
            key: new.key,
            name,
            address: new.address,
            synchronised: None,
        });
    }

    pub fn find(&self, key: &DeviceKey) -> Option<&Device> {
        self.paired.iter().find(|device| device.key == *key)
    }

    pub fn find_mut(&mut self, key: &DeviceKey) -> Option<&mut Device> {
        self.paired.iter_mut().find(|device| device.key == *key)
    }

    /// The key of the device that the interface calls so.
    pub fn key_of(&self, id: &str) -> Result<DeviceKey, ApiError> {
        let device = self.paired.iter().find(|device| device.id() == id);
        let device = device.ok_or(ApiError::NotFound { entity: "device" })?;
        Ok(device.key)
    }
}

/// A name the user typed for a device.
pub fn device_name(text: &str) -> Result<String, ApiError> {
    let short: String = text.trim().chars().take(MAX_NAME).collect();
    Ok(Name::new(&short)?.as_str().to_owned())
}

/// What this device calls itself when it is paired. The user of the other one can change it there.
pub fn own_name() -> String {
    #[cfg(target_os = "android")]
    let name = std::process::Command::new("/system/bin/getprop")
        .arg("ro.product.model")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    #[cfg(not(target_os = "android"))]
    let name = fs::read_to_string("/proc/sys/kernel/hostname");
    name.unwrap_or_default().trim().to_owned()
}

fn path(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string cannot fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn from_hex(text: &str) -> Option<[u8; KEY_LENGTH]> {
    if text.len() != 2 * KEY_LENGTH || !text.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; KEY_LENGTH];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn paired(name: &str) -> Paired {
        Paired {
            key: Identity::generate().unwrap().key(),
            name: name.to_owned(),
            address: "192.168.1.20:27483".parse().unwrap(),
        }
    }

    #[test]
    fn the_file_keeps_the_devices_for_its_owner_only() {
        let folder = tempfile::tempdir().unwrap();
        assert!(Devices::load(folder.path()).unwrap().is_none());
        let mut devices = Devices::new().unwrap();
        devices.save(folder.path()).unwrap();
        assert!(!path(folder.path()).exists(), "nothing before a pairing");

        let phone = paired("Phone");
        devices.add(phone.clone());
        devices.find_mut(&phone.key).unwrap().name = "Mine".to_owned();
        devices.paired[0].synchronised = Some("2025-03-31T20:00:00Z".parse().unwrap());
        // Again, from another address.
        devices.add(Paired {
            address: "192.168.1.30:27484".parse().unwrap(),
            ..phone
        });
        devices.save(folder.path()).unwrap();
        let mode = fs::metadata(path(folder.path())).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);

        let loaded = Devices::load(folder.path()).unwrap().unwrap();
        assert_eq!(loaded.identity.key(), devices.identity.key());
        assert_eq!(loaded.paired, devices.paired);
        assert_eq!(loaded.paired.len(), 1);
        assert_eq!(loaded.paired[0].name, "Mine");
        assert_eq!(loaded.paired[0].address.port(), 27484);
        assert_eq!(loaded.key_of(&loaded.paired[0].id()), Ok(phone.key));

        devices.paired.clear();
        devices.save(folder.path()).unwrap();
        assert!(!path(folder.path()).exists());
        devices.save(folder.path()).unwrap();
    }

    #[test]
    fn a_new_device_has_a_name_of_its_own() {
        let mut devices = Devices::new().unwrap();
        for name in ["Phone", "Phone", "", "Phone", ""] {
            devices.add(paired(name));
        }
        let names: Vec<_> = devices.paired.iter().map(|d| d.name.as_str()).collect();
        let address = "192.168.1.20";
        let second = format!("{address} (2)");
        assert_eq!(names, ["Phone", "Phone (2)", address, "Phone (3)", &second]);
    }

    #[test]
    fn a_damaged_file_is_no_pairing() {
        let folder = tempfile::tempdir().unwrap();
        let mut devices = Devices::new().unwrap();
        devices.add(paired("Phone"));
        devices.save(folder.path()).unwrap();
        let content = fs::read_to_string(path(folder.path())).unwrap();
        let key = devices.paired[0].id();
        for damaged in [
            String::new(),
            content.replace(&key, &key[2..]),
            content.replace(&key, &"\u{e9}".repeat(KEY_LENGTH)),
            content[..content.len() - 1].to_owned(),
        ] {
            fs::write(path(folder.path()), damaged).unwrap();
            assert!(Devices::load(folder.path()).unwrap().is_none());
        }
    }

    #[test]
    fn a_typed_name_is_short_and_not_empty() {
        assert_eq!(device_name(" My phone "), Ok("My phone".to_owned()));
        assert_eq!(device_name(&"a".repeat(100)).unwrap().len(), MAX_NAME);
        assert_eq!(device_name("  "), Err(ApiError::EmptyName));
    }
}
