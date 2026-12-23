/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:24.246092
+ Revised: 	2026/12/23 15:00:23.182130
*/

//! Windows toast notifications through the WinRT API, sent as the app's own AppUserModelID (the installer
//! registers it; the Python app borrowed PowerShell's). Clicking the toast opens [`Message::link`] in the browser.
//!
//! The toast's XML (titles and lines from scraped pages) is escaped here and loaded by WinRT's own XML reader,
//! never pasted into a script: the Python app ran PowerShell, where a typographic quote in a product name broke
//! out of a quoted string.

use bounty_board_alerts::{Batching, Message, Notifier, NotifyError};
use bounty_board_core::web_links::is_web_link;
use bounty_board_settings::Settings;
use std::sync::Arc;

const TARGET: &str = "bounty_board::notify::toast";

pub use bounty_board_core::APP_USER_MODEL_ID;

/// Headlines shown; the rest are counted in a "+N more" line.
pub const MAX_LINES: usize = 4;

/// Characters of the toast's second line at most.
pub const MAX_BODY: usize = 250;

/// Shows a toast's XML; `Err` says why it wasn't shown, for the log.
pub trait ToastShower: Send + Sync {
    fn show(&self, xml: &str) -> Result<(), String>;
}

/// The Windows toast channel.
pub struct ToastNotifier {
    shower: Arc<dyn ToastShower>,
}

impl ToastNotifier {
    /// Toasts sent as the app's [`APP_USER_MODEL_ID`] through WinRT.
    pub fn windows() -> Self {
        Self::new(Arc::new(WinRtToasts::new(APP_USER_MODEL_ID)))
    }

    pub fn new(shower: Arc<dyn ToastShower>) -> Self {
        Self { shower }
    }
}

impl Notifier for ToastNotifier {
    fn channel(&self) -> &str {
        "toast"
    }

    fn batching(&self) -> Batching {
        Batching::Together
    }

    fn is_enabled(&self, settings: &Settings) -> bool {
        settings.toast_enabled && cfg!(windows)
    }

    fn send(&self, message: &Message, _settings: &Settings) -> Result<(), NotifyError> {
        if let Err(why) = self.shower.show(&toast_xml(message)) {
            tracing::error!(target: TARGET, "Windows didn't show a toast: {why}");
            return Err(NotifyError(bounty_board_i18n::t("notify.toast.failed")));
        }
        tracing::info!(target: TARGET, "toast shown: {} alert(s)", message.headlines.len());
        Ok(())
    }
}

/// Whether XML 1.0 can carry `c`: WinRT's `LoadXml` refuses the whole toast over one control character (or
/// U+FFFE/U+FFFF), and escaping leaves them alone.
fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// `text` without the characters XML can't carry, escaped as Python's `html.escape`.
fn xml_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars().filter(|c| xml_char(*c)) {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

/// The toast's XML: the title, then the first [`MAX_LINES`] headlines (and how many more), at most [`MAX_BODY`]
/// characters; clicking opens the link, when it is an http(s) address (a click hands it to Windows, whatever its
/// scheme).
pub fn toast_xml(message: &Message) -> String {
    let mut lines: Vec<String> = message.headlines.iter().take(MAX_LINES).cloned().collect();
    if message.headlines.len() > MAX_LINES {
        let more = message.headlines.len() - MAX_LINES;
        lines.push(bounty_board_i18n::t_with(
            "notify.more",
            &[("count", &more)],
        ));
    }
    let body: String = lines.join("\n").chars().take(MAX_BODY).collect();
    let mut link = message.link.as_str();
    if !link.is_empty() && !is_web_link(link) {
        // never the link itself
        tracing::warn!(target: TARGET, "toast without its link: it is not an http(s) address");
        link = "";
    }
    let launch = if link.is_empty() {
        String::new()
    } else {
        format!(r#" activationType="protocol" launch="{}""#, xml_text(link))
    };
    format!(
        r#"<toast{launch}><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        xml_text(&message.title),
        xml_text(&body)
    )
}

/// Toasts through WinRT, as one app.
pub struct WinRtToasts {
    app_id: String,
}

impl WinRtToasts {
    /// Toasts that Windows shows as `app_id` (an AppUserModelID).
    pub fn new(app_id: &str) -> Self {
        Self {
            app_id: app_id.to_owned(),
        }
    }
}

#[cfg(windows)]
mod winrt {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;

    /// The toast's XML read by WinRT's own reader, which takes every character as text.
    pub(crate) fn load(xml: &str) -> windows::core::Result<XmlDocument> {
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(xml))?;
        Ok(document)
    }

    pub(super) fn show(app_id: &str, xml: &str) -> windows::core::Result<()> {
        let toast = ToastNotification::CreateToastNotification(&load(xml)?)?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?.Show(&toast)
    }
}

#[cfg(all(windows, test))]
pub(crate) use winrt::load;

impl ToastShower for WinRtToasts {
    #[cfg(windows)]
    fn show(&self, xml: &str) -> Result<(), String> {
        winrt::show(&self.app_id, xml).map_err(|error| format!("{error}"))
    }

    #[cfg(not(windows))]
    fn show(&self, _xml: &str) -> Result<(), String> {
        Err(format!("no toasts for {} outside Windows", self.app_id))
    }
}
