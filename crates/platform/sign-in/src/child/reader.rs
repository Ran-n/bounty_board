/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.975838
+ Revised: 	2026/12/16 03:56:13.771440
*/

//! The hidden page reader's work (the Python `page_window._read`): waits for the page past any bot wall's challenge,
//! gives its scripts a moment, and sends its HTML.

use super::view::{Flags, View};
use super::worker::Send;
use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};

/// How long the window waits for the page to load past any challenge.
pub const LOAD_SECONDS: Duration = Duration::from_secs(30);
/// How long the page's scripts get after it has loaded.
pub const SETTLE_SECONDS: Duration = Duration::from_secs(2);
pub const TICK_SECONDS: Duration = Duration::from_millis(500);

const CHALLENGE: &str = r#"!!document.querySelector('iframe[src*="captcha-delivery"], iframe[src*="challenges.cloudflare"]')"#;

/// Whether the page shows a bot wall's challenge (DataDome, Cloudflare) instead of itself.
pub fn challenged() -> String {
    format!("(() => {CHALLENGE})()")
}

/// Whether the page has loaded, with no challenge in front of it.
pub fn loaded() -> String {
    format!(
        "(() => location.href !== \"about:blank\" && document.readyState === \"complete\" && !{CHALLENGE})()"
    )
}

/// The page's HTML as the engine has it.
pub const HTML: &str = "document.documentElement.outerHTML";

/// How long each step of the read waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    pub load: Duration,
    pub settle: Duration,
    pub tick: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            load: LOAD_SECONDS,
            settle: SETTLE_SECONDS,
            tick: TICK_SECONDS,
        }
    }
}

/// Waits for the page, gives its scripts a moment, sends its HTML, closes the window.
pub fn read(view: &dyn View, flags: &Flags, send: Send<'_>, timing: Timing) {
    send(read_page(view, timing));
    flags.leave(view);
}

fn read_page(view: &dyn View, timing: Timing) -> Map<String, Value> {
    let deadline = Instant::now() + timing.load;
    let (loaded, seconds) = (loaded(), timing.load.as_secs_f64());
    while Instant::now() < deadline {
        std::thread::sleep(timing.tick);
        if view.evaluate(&loaded) == Value::Bool(true) {
            std::thread::sleep(timing.settle);
            if let Value::String(page) = view.evaluate(HTML) {
                return Map::from_iter([("html".to_owned(), json!(page))]);
            }
        }
    }
    let error = if view.evaluate(&challenged()) == Value::Bool(true) {
        format!(
            "still behind the bot wall's challenge after {} s",
            python_g(seconds)
        )
    } else {
        format!("not loaded after {} s", python_g(seconds))
    };
    Map::from_iter([("error".to_owned(), json!(error))])
}

/// A number of seconds as Python's `{:g}` writes it (`30`, `0.2`).
pub fn python_g(seconds: f64) -> String {
    let text = format!("{seconds}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}
