/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.924095
+ Revised: 	2026/12/16 03:56:13.722922
*/

//! The TCG+ window's look: its words and colours, the slim title bar it adds to every page (with the cookie banner
//! turned down), and the page it shows while the site loads.

use super::site::BAR_HEIGHT;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The window's words and colours, in the app's language and theme.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Look {
    pub title: String,
    pub visit_title: String,
    pub loading: String,
    pub close: String,
    pub bg: String,
    pub fg: String,
    pub dim: String,
    pub line: String,
}

impl Look {
    /// The same look with every text escaped for HTML.
    pub fn escaped(&self) -> Self {
        let e = |text: &str| html_escape(text);
        Self {
            title: e(&self.title),
            visit_title: e(&self.visit_title),
            loading: e(&self.loading),
            close: e(&self.close),
            bg: e(&self.bg),
            fg: e(&self.fg),
            dim: e(&self.dim),
            line: e(&self.line),
        }
    }
}

/// Python's `html.escape`: `& < > " '`.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            other => out.push(other),
        }
    }
    out
}

/// The title bar's style (`bb-drag` makes it drag the window), the hidden cookie banner, and the clean page's
/// script text kept out of sight.
pub fn chrome_css(look: &Look) -> String {
    let (h, bg, fg, line) = (BAR_HEIGHT, &look.bg, &look.fg, &look.line);
    format!(
        "\n#bb-bar {{ position: fixed; inset: 0 0 auto 0; height: {h}px; z-index: 2147483647; display: flex;\n  align-items: center; background: {bg}; color: {fg}; border-bottom: 1px solid {line};\n  font: 600 13px \"Segoe UI\", system-ui, sans-serif; user-select: none; }}\n#bb-bar .bb-title {{ flex: 1; padding-left: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}\n#bb-bar button {{ width: 46px; height: {h}px; border: 0; background: transparent; color: {fg};\n  font: 14px \"Segoe UI\", system-ui, sans-serif; cursor: default; }}\n#bb-bar button:hover {{ background: #c42b1c; color: #fff; }}\nhtml {{ box-sizing: border-box !important; padding-top: {h}px !important; }}\n#onetrust-consent-sdk {{ display: none !important; }}\nbody > pre {{ visibility: hidden; }}\n"
    )
}

/// The script run on every page: adds the title bar and keeps turning the cookie banner down (OneTrust "Reject
/// All"; OneTrust loads late). The bar drags the window and its button closes it through the window's messages
/// (`drag`, `close`).
pub fn dress(look: &Look) -> String {
    DRESS
        .replace("{css}", &json!(chrome_css(look)).to_string())
        .replace("{title}", &json!(look.title).to_string())
        .replace("{close}", &json!(look.close).to_string())
}

const DRESS: &str = r#"(() => {
  if (!document.getElementById("bb-style")) {
    const style = document.createElement("style");
    style.id = "bb-style";
    style.textContent = {css};
    (document.head || document.documentElement).appendChild(style);
  }
  if (!document.getElementById("bb-bar") && document.body) {
    const bar = document.createElement("div");
    bar.id = "bb-bar";
    bar.className = "bb-drag";
    const title = document.createElement("div");
    title.className = "bb-title bb-drag";
    title.textContent = {title};
    const close = document.createElement("button");
    close.textContent = "✕";
    close.title = {close};
    close.onclick = () => window.ipc.postMessage("close");
    bar.addEventListener("mousedown", (e) => {
      if (e.button === 0 && e.target.classList.contains("bb-drag")) window.ipc.postMessage("drag");
    });
    bar.append(title, close);
    document.body.appendChild(bar);
  }
  const reject = () => {
    try {
      if (window.OneTrust && !OneTrust.IsAlertBoxClosed()) OneTrust.RejectAll();
    } catch (e) {
      console.warn("Bounty Board: could not turn the cookie banner down", e);
    }
  };
  reject();
  if (!window.bbRejecting) window.bbRejecting = setInterval(reject, 500);
})()"#;

/// The page shown while the site loads, in the window's colours (`look` already escaped).
pub fn loading_page(look: &Look) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\nbody {{ margin: 0; height: calc(100vh - {h}px); display: grid; place-items: center; background: {bg}; color: {dim};\n  font: 14px \"Segoe UI\", system-ui, sans-serif; }}\n</style></head><body>{loading}</body></html>",
        h = BAR_HEIGHT,
        bg = look.bg,
        dim = look.dim,
        loading = look.loading
    )
}
