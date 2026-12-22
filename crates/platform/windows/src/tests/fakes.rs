/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.956019
+ Revised: 	2026/12/22 15:48:38.423016
*/

//! Stand-ins for the registry and the process starter, as the Python tests' fake `winreg` and `Popen`.

use crate::{
    process::{Launch, Spawner},
    registry::{Hive, RegKey, Registry, missing},
};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The process's environment is one for every test: those that set variables in it hold this.
pub(super) static ENVIRONMENT: Mutex<()> = Mutex::new(());

pub(super) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A registry in memory: keys, and text values by key and name. A broken hive refuses every read with "access
/// denied"; `refuse_writes` refuses every write.
#[derive(Default)]
pub(super) struct MemoryRegistry {
    /// Each key's path as written, by its path in lowercase (keys are matched whatever their case).
    keys: Mutex<BTreeMap<(Hive, String), String>>,
    values: Mutex<BTreeMap<(Hive, String, String), String>>,
    numbers: Mutex<BTreeMap<(Hive, String, String), u32>>,
    pub broken: Mutex<Vec<Hive>>,
    pub refuse_writes: Mutex<bool>,
    /// Every key a value was read or written under, in order.
    pub touched: Mutex<Vec<(Hive, String)>>,
}

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "access denied")
}

impl MemoryRegistry {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Makes `key` (and the keys above it).
    pub fn key(&self, key: RegKey<'_>) -> &Self {
        let mut keys = locked(&self.keys);
        let mut path = String::new();
        for part in key.path.split('\\') {
            if !path.is_empty() {
                path.push('\\');
            }
            path.push_str(part);
            keys.entry((key.hive, path.to_lowercase()))
                .or_insert_with(|| path.clone());
        }
        self
    }

    /// Sets the value `name` of `key`, making the key.
    pub fn set(&self, key: RegKey<'_>, name: &str, value: &str) -> &Self {
        self.key(key);
        locked(&self.values).insert(
            (key.hive, key.path.to_lowercase(), name.to_lowercase()),
            value.to_owned(),
        );
        self
    }

    pub fn value(&self, key: RegKey<'_>, name: &str) -> Option<String> {
        locked(&self.values)
            .get(&(key.hive, key.path.to_lowercase(), name.to_lowercase()))
            .cloned()
    }

    /// The number value `name` of `key`, when one was written.
    pub fn number(&self, key: RegKey<'_>, name: &str) -> Option<u32> {
        locked(&self.numbers)
            .get(&(key.hive, key.path.to_lowercase(), name.to_lowercase()))
            .copied()
    }

    fn check(&self, key: RegKey<'_>) -> io::Result<()> {
        locked(&self.touched).push((key.hive, key.path.to_owned()));
        if locked(&self.broken).contains(&key.hive) {
            return Err(denied());
        }
        let known = locked(&self.keys).contains_key(&(key.hive, key.path.to_lowercase()));
        if known { Ok(()) } else { Err(missing()) }
    }
}

impl Registry for MemoryRegistry {
    fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String> {
        self.check(key)?;
        self.value(key, name).ok_or_else(missing)
    }

    fn write(&self, key: RegKey<'_>, name: &str, value: &str) -> io::Result<()> {
        self.check(key)?;
        if *locked(&self.refuse_writes) {
            return Err(denied());
        }
        self.set(key, name, value);
        Ok(())
    }

    fn write_number(&self, key: RegKey<'_>, name: &str, value: u32) -> io::Result<()> {
        self.check(key)?;
        if *locked(&self.refuse_writes) {
            return Err(denied());
        }
        let place = (key.hive, key.path.to_lowercase(), name.to_lowercase());
        locked(&self.numbers).insert(place, value);
        Ok(())
    }

    fn delete(&self, key: RegKey<'_>, name: &str) -> io::Result<()> {
        self.check(key)?;
        let removed =
            locked(&self.values).remove(&(key.hive, key.path.to_lowercase(), name.to_lowercase()));
        removed.map(drop).ok_or_else(missing)
    }

    fn subkeys(&self, key: RegKey<'_>) -> io::Result<Vec<String>> {
        self.check(key)?;
        let prefix = format!("{}\\", key.path.to_lowercase());
        let keys = locked(&self.keys);
        let under = keys
            .iter()
            .filter(|((hive, lower), _)| *hive == key.hive && lower.starts_with(&prefix));
        let names = under.filter_map(|(_, path)| {
            let rest = &path[prefix.len()..];
            (!rest.contains('\\')).then(|| rest.to_owned())
        });
        Ok(names.collect())
    }
}

/// Records each start; fails every one with `error` when given.
#[derive(Default)]
pub(super) struct RecordingSpawner {
    pub starts: Mutex<Vec<Launch>>,
    pub error: Mutex<Option<io::ErrorKind>>,
}

impl RecordingSpawner {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn failing(kind: io::ErrorKind) -> Arc<Self> {
        let spawner = Self::default();
        *locked(&spawner.error) = Some(kind);
        Arc::new(spawner)
    }

    pub fn starts(&self) -> Vec<Launch> {
        locked(&self.starts).clone()
    }
}

impl Spawner for RecordingSpawner {
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        if let Some(kind) = *locked(&self.error) {
            return Err(io::Error::new(kind, "no such file"));
        }
        locked(&self.starts).push(launch.clone());
        Ok(())
    }
}
