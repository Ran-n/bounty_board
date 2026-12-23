/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.053154
+ Revised: 	2026/12/23 15:00:24.145288
*/

//! The TCG+ window's work, on the engine's worker thread (the Python `_watch`, `_visit`, `_start_clean`,
//! `_forget` and `_log_calls`).
//!
//! The window keeps one profile so the site's 8 MB script comes from the cache after the first time and the site's
//! first-visit choices are asked only once. No session survives it: every TCG+ local-storage entry except those
//! choices ([`KEEP`](super::site::KEEP)) is removed and all cookies are deleted, Bandai Namco ID's included, before
//! the window closes, and again before each window opens (on the site's clean page, so no session is used before
//! it is gone), so a half-finished sign-in or a window ended early can't carry over to the next player.

use super::site::{ELSEWHERE, Site};
use super::view::{Flags, View};
use crate::TARGET;
use bounty_board_core::python::repr::str_of;
use serde_json::{Map, Value, json};
use std::time::Duration;

/// How often the window looks for the token.
pub const READ_SECONDS: Duration = Duration::from_secs(1);
/// How many times clearing the session is tried before it counts as stuck.
pub const FORGET_TRIES: usize = 5;
/// The same, once a tick, after sending a window left on another site back to TCG+ (a slow connection takes a while).
pub const BACK_TRIES: usize = 30;
/// What an earlier window left when its session would not clear: going on could sign the wrong player in.
pub const LEFTOVER: &str = "could not clear an earlier TCG+ session from the window's profile";

/// The window's work, driven from the engine's worker thread.
pub struct Worker<'a> {
    pub view: &'a dyn View,
    pub flags: &'a Flags,
    /// The title bar's script.
    pub dress: &'a str,
    pub site: &'a Site,
    /// How often it looks ([`READ_SECONDS`]; shorter in the tests).
    pub tick: Duration,
}

/// Sends the window's one message to the app.
pub type Send<'a> = &'a dyn Fn(Map<String, Value>);

impl Worker<'_> {
    /// Signing in: starts clean, opens TCG+, reads the token once a second until it appears; asked to close
    /// meanwhile (the title bar's button, Alt+F4), it leaves no session behind first.
    pub fn watch(&self, send: Send<'_>) {
        match self.start_clean() {
            Ok(true) => {}
            Ok(false) => return,
            Err(Leftover) => {
                send(message("error", LEFTOVER));
                self.flags.leave(self.view);
                return;
            }
        }
        self.view.load_url(&self.site.url);
        loop {
            self.flags.asked.wait(self.tick);
            if self.flags.closed.is_set() {
                return;
            }
            if self.flags.asked.is_set() {
                self.forget();
                self.flags.leave(self.view);
                return;
            }
            if let Some(token) = token_in(&self.view.evaluate(&self.site.read())) {
                self.forget();
                send(message("token", &token));
                self.flags.leave(self.view);
                return;
            }
        }
    }

    /// A visit: starts clean, signs the site in with `token`, opens `url`, and keeps the token the site holds in
    /// `held` (TCG+ may renew it) until the user closes the window; an `error` there when the window can't start
    /// clean.
    pub fn visit(&self, held: &mut Map<String, Value>, token: &str, url: &str) {
        match self.start_clean() {
            Ok(true) => {}
            Ok(false) => return,
            Err(Leftover) => {
                held.insert("error".to_owned(), json!(LEFTOVER));
                self.flags.leave(self.view);
                return;
            }
        }
        let signed = self.view.evaluate(&self.site.signed_in_as(token));
        if signed != json!("signed in") {
            tracing::error!(target: TARGET, "could not sign the TCG+ window in ({signed}); the page opens signed out");
        }
        self.view.load_url(url);
        loop {
            self.flags.asked.wait(self.tick);
            if self.flags.closed.is_set() {
                return;
            }
            if let Some(current) = token_in(&self.view.evaluate(&self.site.read())) {
                held.insert("token".to_owned(), json!(current));
            }
            log_calls(&self.view.evaluate(&self.site.record()));
            if self.flags.asked.is_set() {
                self.forget();
                self.flags.leave(self.view);
                return;
            }
        }
    }

    /// Opens the clean page and clears any session an earlier window left; `Ok(false)` when closed first, `Err`
    /// when that session stays.
    fn start_clean(&self) -> Result<bool, Leftover> {
        self.view.evaluate(self.dress);
        self.view.load_url(&self.site.clean_url());
        while !self.flags.closed.wait(self.tick) {
            if self.view.evaluate(&self.site.on_clean_page()) == Value::Bool(true) {
                return if self.forget() {
                    Ok(true)
                } else {
                    Err(Leftover)
                };
            }
            if self.flags.asked.is_set() {
                // The site isn't up yet (no connection): there is nothing to clear, and the window must close.
                self.flags.leave(self.view);
                return Ok(false);
            }
        }
        Ok(false)
    }

    /// Leaves no session in the profile: TCG+'s entries but the kept ones, and every cookie; `false` when the
    /// session stayed.
    pub fn forget(&self) -> bool {
        self.view.clear_cookies();
        let script = self.site.forget();
        let (mut tries, mut sent_back) = (0, false);
        while tries < if sent_back { BACK_TRIES } else { FORGET_TRIES } {
            tries += 1;
            let done = self.view.evaluate(&script);
            if done == json!("forgotten") {
                return true;
            }
            if done == json!(ELSEWHERE) && !sent_back {
                // A link followed off TCG+: its storage is reached from its own pages only.
                self.view.load_url(&self.site.clean_url());
                (tries, sent_back) = (0, true);
            }
            if (sent_back || done.is_null()) && self.flags.closed.wait(self.tick) {
                break; // the window is gone
            }
        }
        tracing::error!(target: TARGET, "could not clear the TCG+ session from the TCG+ window's profile");
        false
    }
}

/// An earlier window's TCG+ session would not clear.
#[derive(Debug)]
struct Leftover;

fn message(name: &str, value: &str) -> Map<String, Value> {
    Map::from_iter([(name.to_owned(), json!(value))])
}

/// The token a read found: text that isn't blank, trimmed.
fn token_in(found: &Value) -> Option<String> {
    let text = bounty_board_core::text::strip(found.as_str()?);
    (!text.is_empty()).then(|| text.to_owned())
}

/// Writes the site's API calls the record script handed over to the window's log: method, path and status, never
/// the query (it can carry tokens), a body or an answer.
pub fn log_calls(recorded: &Value) {
    let Some(recorded) = recorded.as_str() else {
        return;
    };
    let calls: Value = match serde_json::from_str(recorded) {
        Ok(calls) => calls,
        Err(_) => {
            let start: String = recorded.chars().take(200).collect();
            tracing::warn!(target: TARGET, "unreadable record of the TCG+ site's calls: {start}");
            return;
        }
    };
    for call in calls
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
    {
        let shown = |name: &str| call.get(name).map_or_else(|| "None".to_owned(), str_of);
        let url = call.get("url").map_or_else(|| "None".to_owned(), str_of);
        tracing::info!(target: TARGET, "TCG+ site called {} {}: HTTP {}", shown("method"), url_path(&url), shown("status"));
    }
}

/// The path of an address, as `urlsplit(url).path` reads it: no scheme, host, query or fragment.
pub fn url_path(url: &str) -> &str {
    let rest = url.split(['?', '#']).next().unwrap_or_default();
    match rest.split_once("//") {
        Some((scheme, after)) if !scheme.contains('/') => {
            after.find('/').map_or("", |at| &after[at..])
        }
        _ => rest,
    }
}
