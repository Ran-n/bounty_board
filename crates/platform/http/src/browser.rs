/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 11:44:19.978717
+ Revised: 	2026/12/22 11:44:19.978717
*/

//! The way a web window (WebView2, the TCG+ sign-in and the page reader) goes out, so it follows the proxy
//! variables as the client's [`Route::Environment`](crate::Route::Environment) does: the first of `ALL_PROXY`,
//! `HTTPS_PROXY` and `HTTP_PROXY` (either case) that is a proxy address, in ureq's order, with `NO_PROXY`'s hosts
//! going straight out. The window gets them as Chromium's switches ([`BrowserRoute::switches`]): `--proxy-server`,
//! and `--proxy-bypass-list` from `NO_PROXY`; with no variable it keeps the system's proxy settings, as before.
//!
//! - WebRTC may send UDP past any proxy: with one, it is kept to the proxy
//!   (`--force-webrtc-ip-handling-policy=disable_non_proxied_udp`).
//! - `socks5h://` is Chromium's `socks5://` (the proxy resolves the names); the window then makes no DNS lookup of its
//!   own (`--host-resolver-rules`), but for the proxy itself and the hosts that bypass it.
//! - Chromium takes no user name or password in `--proxy-server`: they are left out (logged without them), and a proxy
//!   that asks for them refuses the window.
//! - Chromium never sends `localhost` and loopback addresses to a proxy, where the client does unless `NO_PROXY` names
//!   them (`docs/design-decisions.md`, "The web windows follow the proxy variables").

use crate::TARGET;
use ureq::{Proxy, ProxyProtocol};

/// The proxy variables, in the order ureq reads them (`ureq::Proxy::try_from_env`).
pub const PROXY_VARIABLES: [&str; 6] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];
/// The variables of the hosts that bypass the proxy, in ureq's order.
pub const NO_PROXY_VARIABLES: [&str; 2] = ["NO_PROXY", "no_proxy"];

/// How a web window goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserRoute {
    /// No proxy variable: the system's proxy settings, as the window always had.
    System,
    /// `NO_PROXY=*`: straight out, as the client goes.
    Direct,
    Proxy(BrowserProxy),
}

/// A proxy for a web window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserProxy {
    /// `scheme://host:port`, without a user name or password.
    pub server: String,
    /// The proxy's host, for the names the window may still resolve itself.
    pub host: String,
    /// `NO_PROXY`'s hosts as Chromium's bypass rules.
    pub bypass: Vec<String>,
    /// `socks5h`: the proxy resolves every name, the window none.
    pub names_on_proxy: bool,
}

impl BrowserRoute {
    /// The route the variables `variable` reads give (`std::env::var` in the app).
    pub fn from_variables(variable: impl Fn(&str) -> Option<String>) -> Self {
        let Some((name, proxy)) = first_proxy(&variable) else {
            return Self::System;
        };
        let no_proxy = NO_PROXY_VARIABLES.iter().find_map(|name| variable(name));
        let entries = no_proxy.as_deref().map_or_else(Vec::new, entries);
        if entries.iter().any(|entry| entry == "*") {
            tracing::info!(target: TARGET, "web windows go straight out: NO_PROXY is *");
            return Self::Direct;
        }
        if proxy.username().is_some() || proxy.password().is_some() {
            tracing::warn!(target: TARGET, "the proxy {name} names takes a password the web windows can't give it");
        }
        let browser = BrowserProxy {
            server: server(&proxy),
            host: proxy.host().to_owned(),
            bypass: entries
                .iter()
                .filter_map(|entry| bypass_rule(entry))
                .collect(),
            names_on_proxy: proxy.protocol() == ProxyProtocol::Socks5h,
        };
        tracing::info!(target: TARGET, "web windows go through {} ({name})", browser.server);
        Self::Proxy(browser)
    }

    /// Chromium's switches for this route (none for [`BrowserRoute::System`]).
    pub fn switches(&self) -> Vec<String> {
        match self {
            Self::System => Vec::new(),
            Self::Direct => vec!["--no-proxy-server".to_owned()],
            Self::Proxy(proxy) => proxy.switches(),
        }
    }
}

impl BrowserProxy {
    fn switches(&self) -> Vec<String> {
        let mut switches = vec![
            format!("--proxy-server={}", self.server),
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_owned(),
        ];
        if !self.bypass.is_empty() {
            switches.push(format!("--proxy-bypass-list={}", self.bypass.join(";")));
        }
        if self.names_on_proxy {
            let mut rules = vec![
                "MAP * ~NOTFOUND".to_owned(),
                format!("EXCLUDE {}", self.host),
            ];
            rules.push("EXCLUDE localhost".to_owned());
            rules.extend(self.bypass.iter().map(|rule| format!("EXCLUDE {rule}")));
            switches.push(format!("--host-resolver-rules=\"{}\"", rules.join(" , ")));
        }
        switches
    }
}

/// The first proxy variable that holds a proxy address, and its name; one that doesn't is passed over, as ureq does.
fn first_proxy(variable: &impl Fn(&str) -> Option<String>) -> Option<(&'static str, Proxy)> {
    PROXY_VARIABLES.iter().find_map(|name| {
        let value = variable(name)?;
        match Proxy::new(&value) {
            Ok(proxy) => Some((*name, proxy)),
            Err(error) => {
                tracing::warn!(target: TARGET, "{name} is no proxy address the web windows can use: {error}");
                None
            }
        }
    })
}

/// `NO_PROXY`'s entries, lowercased, without the blanks around them.
fn entries(no_proxy: &str) -> Vec<String> {
    no_proxy
        .split(',')
        .map(|entry| entry.trim().to_ascii_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// `scheme://host:port` of `proxy`, in Chromium's schemes.
fn server(proxy: &Proxy) -> String {
    let scheme = match proxy.protocol() {
        ProxyProtocol::Https => "https",
        ProxyProtocol::Socks4 | ProxyProtocol::Socks4A => "socks4",
        ProxyProtocol::Socks5 | ProxyProtocol::Socks5h => "socks5",
        _ => "http",
    };
    // an IPv6 host comes in its brackets
    format!("{scheme}://{}:{}", proxy.host(), proxy.port())
}

/// A `NO_PROXY` entry as Chromium's bypass rule: the same hosts ureq sends straight out. `.example.com` and
/// `*example.com` are suffixes, `192.168.` and `192.168.*` prefixes, anything else one host.
fn bypass_rule(entry: &str) -> Option<String> {
    if entry.contains([' ', ';', '"']) {
        tracing::warn!(target: TARGET, "NO_PROXY entry {entry:?} passed over: it is no host");
        return None;
    }
    let rule = if entry.starts_with('.') {
        format!("*{entry}")
    } else if entry.ends_with('.') && !entry.starts_with('*') {
        format!("{entry}*")
    } else {
        entry.to_owned()
    };
    Some(rule)
}
