/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.145152
+ Revised: 	2026/12/21 09:00:27.499788
*/

//! What the app asked of the world outside its folder, written down by the stand-ins that answered.

use crate::paths::DataFolder;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

/// The record, in the data folder: one JSON line for each thing asked.
pub const FILE: &str = "outside.jsonl";

/// Where the stand-ins write.
pub struct Outside {
    path: PathBuf,
    /// One line at a time, whoever asks.
    writing: Mutex<()>,
}

impl Outside {
    pub fn of(folder: &DataFolder) -> Self {
        Self {
            path: folder.root().join(FILE),
            writing: Mutex::default(),
        }
    }

    /// `port` was asked for `what`. A secret is never part of it.
    pub fn note(&self, port: &str, what: &Value) {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = self.append(&json!({"port": port, "asked": what})) {
            tracing::error!(target: "bounty_board::demo", "{FILE}: {error}");
        }
    }

    /// The data folder it writes in.
    pub fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(&self.path)
    }

    fn append(&self, line: &Value) -> io::Result<()> {
        let mut file = File::options().create(true).append(true).open(&self.path)?;
        file.write_all(format!("{line}\n").as_bytes())
    }
}

/// Everything asked so far of the world of the data folder `home`: the port, and what it was asked.
pub fn asked(home: &Path) -> Vec<(String, Value)> {
    let Ok(text) = std::fs::read_to_string(home.join(FILE)) else {
        return Vec::new(); // nothing was asked yet
    };
    let lines = text.lines().filter_map(|line| {
        let line: Value = serde_json::from_str(line).ok()?;
        Some((line["port"].as_str()?.to_owned(), line["asked"].clone()))
    });
    lines.collect()
}

/// A stand-in that writes down what it is asked before it answers.
pub struct Noted<T> {
    outside: Arc<Outside>,
    port: &'static str,
    pub inner: T,
}

impl<T> Noted<T> {
    pub fn new(outside: &Arc<Outside>, port: &'static str, inner: T) -> Self {
        Self {
            outside: Arc::clone(outside),
            port,
            inner,
        }
    }

    /// The data folder of the world it stands in.
    pub fn folder(&self) -> &Path {
        self.outside.folder()
    }

    /// Writes `what` down; the stand-in's to answer.
    pub fn note(&self, what: impl Into<Value>) -> &T {
        self.outside.note(self.port, &what.into());
        &self.inner
    }
}
