/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.001341
+ Revised: 	2026/12/23 15:00:23.722945
*/

//! The TCG+ site the window shows, and the scripts it runs on its pages (the Python `sign_in_window.py`'s
//! constants and scripts). Every address comes from [`Site`]: the real TCG+ by default, a local page in the tests,
//! so no test can reach the real site.

use serde::{Deserialize, Serialize};
use serde_json::json;

/// TCG+'s local-storage entry holding the session token.
pub const TOKEN_KEY: &str = "userToken";
/// TCG+ local-storage entries kept between windows: the first-visit choices, no session.
pub const KEEP: [&str; 6] = [
    "language",
    "countryCode",
    "gameTitleId",
    "tosVersion",
    "privacyPolicyVersion",
    "isAgreedPrivacyPolicy",
];
/// Height of the window's title bar, in pixels.
pub const BAR_HEIGHT: u32 = 36;

/// Where the TCG+ site and its API are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// The site's front page.
    pub url: String,
    /// The site's host, as `location.host` reads it.
    pub host: String,
    /// A few lines of the site's own script: a page of the site that runs none of it, to clear the session on.
    pub clean_path: String,
    /// The API's host: the site's calls to it that change something are logged.
    pub api_host: String,
}

/// What [`Site::forget`] answers on a page of another site.
pub const ELSEWHERE: &str = "elsewhere";

impl Default for Site {
    fn default() -> Self {
        Self {
            url: "https://www.bandai-tcg-plus.com/".to_owned(),
            host: "www.bandai-tcg-plus.com".to_owned(),
            clean_path: "/js/api_url.js".to_owned(),
            api_host: "api.bandai-tcg-plus.com".to_owned(),
        }
    }
}

impl Site {
    /// The page the session is cleared on.
    pub fn clean_url(&self) -> String {
        format!("{}{}", self.url.trim_end_matches('/'), self.clean_path)
    }

    /// The session token, read while the window is on the site; `null` elsewhere.
    pub fn read(&self) -> String {
        format!(
            "(() => location.host === {} ? localStorage.getItem({}) : null)()",
            json!(self.host),
            json!(TOKEN_KEY)
        )
    }

    /// Whether the window is on the clean page, loaded: where the site's local storage can be cleared or filled.
    pub fn on_clean_page(&self) -> String {
        format!(
            "(() => location.host === {} && location.pathname === {}\n  && document.readyState === \"complete\")()",
            json!(self.host),
            json!(self.clean_path)
        )
    }

    /// Clears every TCG+ local-storage entry but [`KEEP`], and the session storage; [`ELSEWHERE`] on another site, whose
    /// storage is not TCG+'s.
    pub fn forget(&self) -> String {
        format!(
            "(() => {{\n  if (location.host !== {}) return {};\n  const keep = new Set({});\n  for (const key of Object.keys(localStorage)) if (!keep.has(key)) localStorage.removeItem(key);\n  sessionStorage.clear();\n  return localStorage.getItem({}) === null ? \"forgotten\" : \"kept\";\n}})()",
            json!(self.host),
            json!(ELSEWHERE),
            json!(KEEP),
            json!(TOKEN_KEY)
        )
    }

    /// Puts a player's token where the site looks for its session, on the clean page, before the page opens.
    pub fn signed_in_as(&self, token: &str) -> String {
        format!(
            "(() => {{\n  localStorage.setItem({key}, {token});\n  return localStorage.getItem({key}) === {token} ? \"signed in\" : \"not signed in\";\n}})()",
            key = json!(TOKEN_KEY),
            token = json!(token)
        )
    }

    /// Watches the site's own API calls that change something (XHR and fetch); each run hands over, as JSON, those
    /// made since the last. Only method, URL and status are kept: bodies and headers can carry tokens and personal
    /// data.
    pub fn record(&self) -> String {
        RECORD.replace("{api}", &json!(self.api_host).to_string())
    }
}

const RECORD: &str = r#"(() => {
  if (!window.bbCalls) {
    window.bbCalls = [];
    const api = {api};
    const open = XMLHttpRequest.prototype.open, send = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (method, url) {
      this.bbCall = { method: String(method).toUpperCase(), url: String(url) };
      return open.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function (body) {
      const call = this.bbCall;
      if (call && call.method !== "GET" && call.url.includes(api)) {
        this.addEventListener("loadend", () => {
          call.status = this.status;
          window.bbCalls.push(call);
        });
      }
      return send.apply(this, arguments);
    };
    const fetched = window.fetch;
    window.fetch = function (input, init) {
      const method = String((init && init.method) || "GET").toUpperCase(), url = String(input.url || input);
      const done = fetched.apply(this, arguments);
      if (method !== "GET" && url.includes(api)) {
        const call = { method, url };
        done.then((r) => {
          call.status = r.status;
          window.bbCalls.push(call);
        }, () => { call.status = 0; window.bbCalls.push(call); });
      }
      return done;
    };
  }
  return JSON.stringify(window.bbCalls.splice(0));
})()"#;
