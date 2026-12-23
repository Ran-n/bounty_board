/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.697721
+ Revised: 	2026/12/15 12:07:52.697721
*/

//! How the app introduces itself to the sites it reads (the Python app's `adapters/http_identity.py`).

/// The running version, as the licence server and the geocoder are told it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How the app introduces itself to the official site, TCG+ and the picture hosts: every request's default.
pub const USER_AGENT: &str = "Mozilla/5.0 (bounty_board; event watcher)";

/// Nominatim's usage policy wants the app and a contact in the User-Agent, so the geocoder says more.
pub const GEOCODER_USER_AGENT: &str = concat!(
    "bounty_board/",
    env!("CARGO_PKG_VERSION"),
    " (event watcher; ran.hash@proton.me)"
);

/// How the app introduces itself to its licence server.
pub const LICENCE_USER_AGENT: &str = concat!("bounty_board/", env!("CARGO_PKG_VERSION"));

/// Organizers' ticket shops turn away unknown visitors, so reading their pages looks like an ordinary browser.
pub const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
