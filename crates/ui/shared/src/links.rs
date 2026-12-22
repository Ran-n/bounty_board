/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.172627
+ Revised: 	2026/12/22 16:02:36.297317
*/

//! Opening links: in the browser picked in Settings, else in Windows' own choice.

use crate::messages;
use bounty_board_core::web_links::{is_web_link, link_origin};
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::Browsers;
use gpui::App;
use std::sync::Arc;

const TARGET: &str = "bounty_board::links";

/// Open `url` in the browser picked in Settings, or the Windows default (also when the picked one fails). An
/// address that isn't a web one, as a scraped page may hold (`-flag`, `file:`, `ms-settings:`), reaches neither.
pub fn open(browsers: &Arc<Browsers>, url: &str, cx: &mut App) {
    let origin = link_origin(url);
    if !is_web_link(url) {
        tracing::warn!(target: TARGET, "refused to open a link that is not a web address: {origin}");
        messages::error(t("common.link_refused"), cx);
        return;
    }
    tracing::debug!(target: TARGET, "opening a link on {origin}");
    let (browsers, url) = (Arc::clone(browsers), url.to_owned());
    // The browsers are read from the registry and a program is started: not on this thread.
    let opening = cx
        .background_executor()
        .spawn(async move { (browsers.open(&url), url) });
    cx.spawn(async move |cx| {
        let (opened, url) = opening.await;
        let told = cx.update(|cx| match opened {
            Ok(true) => {}
            Ok(false) => open_in_default(&url, cx),
            Err(error) => {
                let browser = &error.browser;
                tracing::error!(target: TARGET, "could not open a link on {origin} in the chosen browser: {error}");
                messages::error(t_with("common.browser_failed", &[("browser", browser)]), cx);
                open_in_default(&url, cx);
            }
        });
        if let Err(error) = told {
            tracing::info!(target: TARGET, "a link was not opened, the app has ended: {error:#}");
        }
    })
    .detach();
}

/// Open `url` in the Windows default browser, where no browser picked in Settings is known (the licence screen before
/// the app is wired to them); an address that isn't a web one is refused as [`open`] refuses it.
pub fn open_in_windows_default(url: &str, cx: &mut App) {
    if !is_web_link(url) {
        tracing::warn!(target: TARGET, "refused to open a link that is not a web address: {}", link_origin(url));
        messages::error(t("common.link_refused"), cx);
        return;
    }
    open_in_default(url, cx);
}

/// Hand `url` to the Windows default browser; a window under the UI tests keeps it instead.
fn open_in_default(url: &str, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    if crate::motion::is_driven(cx) {
        cx.global_mut::<crate::driver::given::Given>()
            .links
            .push(url.to_owned());
        return;
    }
    cx.open_url(url);
}
