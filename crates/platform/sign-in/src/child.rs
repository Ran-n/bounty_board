/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.078179
+ Revised: 	2026/12/16 03:56:13.870983
*/

//! The window's own process (the Python `run_window` and `run_reader`): reads its settings from the first line of
//! its standard input, opens the window, and answers the app with one JSON line on its standard output, its error
//! included. `bounty-board.exe sign-in` and `bounty-board.exe read-page` run [`main`]; only the app starts them.

pub mod look;
pub mod place;
pub mod reader;
pub mod site;
pub mod view;
pub mod worker;

use crate::TARGET;
use bounty_board_entries::Area;
use look::{Look, dress, loading_page};
use place::{WINDOW_SIZE, place};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use site::Site;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use view::{Engine, EngineError, Flags, Showing, WindowSpec};
use worker::Worker;

/// The argument that starts the TCG+ window.
pub const SIGN_IN: &str = "sign-in";
/// The argument that starts the hidden page reader.
pub const READ_PAGE: &str = "read-page";

/// The TCG+ window's settings.
#[derive(Debug, Clone, Deserialize)]
pub struct SignInConfig {
    pub storage: PathBuf,
    pub look: Look,
    /// Where the app's window is: left, top, width, height.
    pub over: Option<[i32; 4]>,
    /// A page to show signed in, instead of signing in.
    pub visit: Option<VisitConfig>,
    #[serde(default)]
    pub site: Option<Site>,
    #[serde(default)]
    pub local_only: bool,
    #[serde(default)]
    pub cloaked: bool,
    /// How often the window looks, in milliseconds (a second by default).
    #[serde(default)]
    pub tick_ms: Option<u64>,
}

/// A page to show signed in as a player.
#[derive(Debug, Clone, Deserialize)]
pub struct VisitConfig {
    pub token: String,
    pub url: String,
}

/// The page reader's settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ReadConfig {
    pub storage: PathBuf,
    pub url: String,
    #[serde(default)]
    pub local_only: bool,
}

/// Writes the window's answers to the app, one JSON line each.
#[derive(Clone)]
pub struct Sender(Arc<Mutex<Box<dyn Write + Send>>>);

impl Sender {
    pub fn new(output: Box<dyn Write + Send>) -> Self {
        Self(Arc::new(Mutex::new(output)))
    }

    /// Sends one message; a failure is logged (the app is gone), never the message, which can hold a token.
    pub fn send(&self, message: Map<String, Value>) {
        let mut line = Value::Object(message).to_string();
        line.push('\n');
        let mut output = crate::process::locked(&self.0);
        if let Err(error) = output
            .write_all(line.as_bytes())
            .and_then(|()| output.flush())
        {
            tracing::error!(target: TARGET, "could not reach the app: {error}");
        }
    }
}

/// The settings on the first line of `input`; `None` (logged) when there are none or they can't be read.
fn settings<T: DeserializeOwned>(input: &mut dyn BufRead, what: &str) -> Option<T> {
    let mut line = String::new();
    let read = input
        .read_line(&mut line)
        .map_err(|error| error.to_string())
        .and_then(|size| {
            if size == 0 {
                return Err("no settings".to_owned());
            }
            let value: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
            if !value.is_object() {
                let kind = crate::process::json_kind(&value);
                return Err(format!("the settings are {kind}, not an object"));
            }
            serde_json::from_value::<T>(value).map_err(|error| error.to_string())
        });
    match read {
        Ok(config) => Some(config),
        Err(error) => {
            tracing::error!(target: TARGET, "started without the {what} settings ({error}); only the app starts this window");
            None
        }
    }
}

fn error_message(error: &EngineError) -> Map<String, Value> {
    Map::from_iter([("error".to_owned(), json!(error.to_string()))])
}

/// Main of the TCG+ window: shows it, sends back the token or the error. 0 when it ran, 1 when the engine failed,
/// 2 when it was started without its settings.
pub fn run_window(input: &mut dyn BufRead, send: &Sender, engine: &dyn Engine) -> i32 {
    let Some(config) = settings::<SignInConfig>(input, "sign-in") else {
        return 2;
    };
    let over = config
        .over
        .map(|[left, top, width, height]| Area::new(left, top, width, height));
    let spec = WindowSpec {
        title: if config.visit.is_some() {
            &config.look.visit_title
        } else {
            &config.look.title
        }
        .clone(),
        html: Some(loading_page(&config.look.escaped())),
        url: None,
        area: place(WINDOW_SIZE, over, &engine.screens()),
        frameless: true,
        showing: if config.cloaked {
            Showing::Cloaked
        } else {
            Showing::Shown
        },
        background: config.look.bg.clone(),
        storage: config.storage.clone(),
        on_load: Some(dress(&config.look)),
        local_only: config.local_only,
    };
    let flags = Flags::default();
    let held = Arc::new(Mutex::new(Map::new()));
    let started = engine.start(&spec, &flags, sign_in_work(&config, &flags, send, &held));
    if let Err(error) = started {
        tracing::error!(target: TARGET, "TCG+ window failed: {error}");
        send.send(error_message(&error));
        return 1;
    }
    if config.visit.is_some() {
        // also when the window was closed some other way than its close button
        send.send(crate::process::locked(&held).clone());
    }
    0
}

/// What the TCG+ window does once open: signs in, or shows the visit's page keeping the token in `held`.
fn sign_in_work(
    config: &SignInConfig,
    flags: &Flags,
    send: &Sender,
    held: &Arc<Mutex<Map<String, Value>>>,
) -> view::Work {
    let (flags, send, held) = (flags.clone(), send.clone(), Arc::clone(held));
    let (dress, site) = (dress(&config.look), config.site.clone().unwrap_or_default());
    let tick = config
        .tick_ms
        .map_or(worker::READ_SECONDS, Duration::from_millis);
    let visit = config.visit.clone();
    if let Some(visit) = &visit {
        crate::process::locked(&held).insert("token".to_owned(), json!(visit.token));
    }
    Box::new(move |view| {
        let worker = Worker {
            view,
            flags: &flags,
            dress: &dress,
            site: &site,
            tick,
        };
        match visit {
            None => worker.watch(&|message| send.send(message)),
            Some(visit) => {
                let mut kept = crate::process::locked(&held).clone();
                worker.visit(&mut kept, &visit.token, &visit.url);
                *crate::process::locked(&held) = kept;
            }
        }
    })
}

/// Main of the hidden page reader: reads the page, sends back its HTML or the error.
pub fn run_reader(input: &mut dyn BufRead, send: &Sender, engine: &dyn Engine) -> i32 {
    let Some(config) = settings::<ReadConfig>(input, "page window") else {
        return 2;
    };
    let spec = WindowSpec {
        title: "Bounty Board".to_owned(),
        html: None,
        url: Some(config.url.clone()),
        area: Area::new(0, 0, 800, 600),
        frameless: false,
        showing: Showing::Hidden,
        background: String::new(),
        storage: config.storage.clone(),
        on_load: None,
        local_only: config.local_only,
    };
    let flags = Flags::default();
    let (worker_flags, worker_send) = (flags.clone(), send.clone());
    let work: view::Work = Box::new(move |view| {
        reader::read(
            view,
            &worker_flags,
            &|message| worker_send.send(message),
            reader::Timing::default(),
        );
    });
    if let Err(error) = engine.start(&spec, &flags, work) {
        tracing::error!(target: TARGET, "page window failed: {error}");
        send.send(error_message(&error));
        return 1;
    }
    0
}

/// Main of the window's process, for the app's `sign-in` and `read-page` arguments: its settings from standard
/// input, its answer to standard output; the exit code. Anything else is 2.
#[cfg(windows)]
pub fn main(mode: &str) -> i32 {
    let send = Sender::new(Box::new(std::io::stdout()));
    let mut input = std::io::stdin().lock();
    let engine = crate::engine::WryEngine;
    match mode {
        SIGN_IN => run_window(&mut input, &send, &engine),
        READ_PAGE => run_reader(&mut input, &send, &engine),
        other => {
            tracing::error!(target: TARGET, "no window is called {other:?}");
            2
        }
    }
}
