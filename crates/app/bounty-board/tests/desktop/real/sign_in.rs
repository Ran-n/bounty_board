/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:48:05.095759
+ Revised: 	2026/12/21 21:36:53.819920
*/

//! The TCG+ window as a person's run starts it: `bounty-board.exe sign-in`, the app's own program, whose `main` has
//! restricted where libraries load from (`SetDefaultDllDirectories`) before WebView2 is loaded, driving the local fake
//! TCG+ site on 127.0.0.1 (`bounty_board_sign_in::test_site`), which signs in by itself and puts `userToken` in its
//! local storage. Every request off this PC goes to a proxy that isn't there. The window is in sight when
//! `BOUNTY_BOARD_SHOW_TEST_WINDOW=1`, as the `desktop-real` workflow runs it; cloaked otherwise, and it takes no input.

use bounty_board::composition::sign_in_look;
use bounty_board_entries::SignInWindow;
use bounty_board_sign_in::{
    AppSignInWindow, Options,
    child::SIGN_IN,
    test_site::{SIGNED_IN, TestSite},
};
use bounty_board_ui_shared::harness::scratch;
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long WebView2 may hold the profile after its window closed.
const RELEASE_WAIT: Duration = Duration::from_secs(20);

fn in_sight() -> bool {
    std::env::var("BOUNTY_BOARD_SHOW_TEST_WINDOW").is_ok_and(|value| value == "1")
}

/// The app's TCG+ window on `site`, in the app's own look ([`sign_in_look`]), its profile and log in `folder`.
fn window(folder: &Path, site: &TestSite) -> AppSignInWindow {
    let program = env!("CARGO_BIN_EXE_bounty-board").to_owned();
    AppSignInWindow::new(
        Arc::new(move || vec![program.clone(), SIGN_IN.to_owned()]),
        Arc::new(sign_in_look),
        folder.join("profile"),
        folder.join("logs").join("sign-in-window.log"),
    )
    .with_options(Options {
        site: Some(site.site()),
        local_only: true,
        cloaked: !in_sight(),
        poll: Duration::from_millis(50),
        tick: Some(Duration::from_millis(150)),
        ..Options::default()
    })
}

/// Delete `folder` once WebView2 has let go of it.
fn released(folder: tempfile::TempDir) {
    let path = folder.keep();
    let deadline = Instant::now() + RELEASE_WAIT;
    while let Err(error) = std::fs::remove_dir_all(&path) {
        assert!(
            Instant::now() < deadline,
            "the profile is still held: {error}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "desktop_real: a WebView2 window in sight (BOUNTY_BOARD_SHOW_TEST_WINDOW=1); run alone"]
fn test_bounty_board_exe_signs_in_on_a_local_tcg_plus_page() {
    let (folder, site) = (scratch(), TestSite::start());
    let signed_in = window(folder.path(), &site).capture(None);
    let log = folder.path().join("logs").join("sign-in-window.log");
    let written = std::fs::read_to_string(&log)
        .unwrap_or_else(|error| panic!("the window's log {}: {error}", log.display()));
    assert_eq!(
        signed_in.expect("the window opened and answered"),
        Some(SIGNED_IN.to_owned()),
        "the window's log:\n{written}"
    );
    assert!(
        !site.bodies("/banner-rejected").is_empty(),
        "the cookie banner was turned down; the window's log:\n{written}"
    );
    assert!(!written.contains(SIGNED_IN), "the token is never logged");
    for told in [" ERROR ", "panicked"] {
        assert!(
            !written.contains(told),
            "{told} in the window's log:\n{written}"
        );
    }
    released(folder);
}
