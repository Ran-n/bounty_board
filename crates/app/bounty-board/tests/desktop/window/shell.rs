/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:30.343535
+ Revised: 	2026/12/22 11:01:40.749107
*/

//! The frame of the whole window on the demo world: its icon, the rail that opens and saves every tab, the header's
//! Check now and the Alerts badge. The ported cases of `tests/desktop/test_shell.py`.

use crate::{
    app,
    data::{last_good_check, tournaments_of},
    saved,
};
use bounty_board::demo::{data::NEW_ORGANIZER, outside::asked, web::NEW_TOURNAMENT};
use bounty_board_ui_shared::harness::App;
use image::RgbImage;
use windows_sys::Win32::UI::WindowsAndMessaging::{GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW};

const TABS: [&str; 8] = [
    "regionals",
    "stores",
    "events",
    "products",
    "map",
    "players",
    "alerts",
    "settings",
];
/// Share of the content (%) that must differ for two tabs to count as drawn differently.
const DIFFERENT: f64 = 1.0;
/// The rail and the header aside: where the tabs draw.
const CONTENT_LEFT: u32 = 110;
const CONTENT_TOP: u32 = 70;

#[test]
fn test_a_first_start_logs_no_errors() {
    let app = App::drawn(app());
    app.wait_for("the header read", |state| {
        state.page()["header"]["status"]
            .as_str()
            .is_some_and(|s| s.starts_with("Checked"))
    });
    app.wait_for_log("window ready");
    assert_eq!(app.errors(), "");
    app.close();
}

/// Without one, Windows shows its own on the taskbar and the title bar.
#[test]
fn test_the_window_carries_the_app_icon() {
    let app = App::drawn(app());
    for (what, which) in [("taskbar", GCLP_HICON), ("title bar", GCLP_HICONSM)] {
        // SAFETY: asked of the window of the process this test started.
        let icon = unsafe { GetClassLongPtrW(app.window(), which) };
        assert_ne!(icon, 0, "no icon for the {what}");
    }
    app.close();
}

#[test]
fn test_each_rail_destination_opens_its_tab_and_saves_it() {
    let app = App::drawn(app());
    for tab in TABS.into_iter().rev() {
        app.click(&format!("tab-{tab}"));
        let state = app.wait_for(tab, |state| state.page()["tab"] == tab);
        assert!(state.page()["shown"].is_object(), "{tab} drawn");
        app.wait_for("the open tab saved", |_| {
            saved(app.home())["view"]["tab"] == tab
        });
    }
    app.close();
}

/// How much (%) of the content of `a` and `b` differs.
fn changed(a: &RgbImage, b: &RgbImage) -> f64 {
    let (width, height) = a.dimensions();
    let (mut differ, mut all) = (0_u32, 0_u32);
    for y in CONTENT_TOP..height {
        for x in CONTENT_LEFT..width {
            all += 1;
            let (p, q) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            if p.iter().zip(q).any(|(p, q)| p.abs_diff(q) > 16) {
                differ += 1;
            }
        }
    }
    f64::from(differ) * 100.0 / f64::from(all.max(1))
}

#[test]
fn test_every_tab_draws_something_of_its_own() {
    let app = App::drawn(app());
    let mut shots = Vec::new();
    for tab in TABS {
        app.click(&format!("tab-{tab}"));
        app.wait_for(tab, |state| {
            state.page()["tab"] == tab && state.page()["shown"].is_object()
        });
        shots.push((tab, app.picture()));
    }
    let mut alike = Vec::new();
    for (i, (a, first)) in shots.iter().enumerate() {
        for (b, second) in &shots[i + 1..] {
            if changed(first, second) < DIFFERENT {
                alike.push((*a, *b));
            }
        }
    }
    assert!(alike.is_empty(), "tabs drawn the same: {alike:?}");
    app.close();
}

#[test]
fn test_the_first_check_left_an_unread_alert_on_the_badge() {
    let app = App::drawn(app());
    let state = app.wait_for("the alerts read", |state| {
        state.page()["unread"].as_i64() > Some(0)
    });
    assert!(
        state.visible("tab-alerts-badge").is_some(),
        "the badge is drawn"
    );
    app.close();
}

#[test]
fn test_check_now_finds_a_new_tournament_lists_it_and_alerts() {
    let app = App::drawn(app());
    app.click("tab-regionals");
    let state = app.wait_for("Tournaments", |state| state.page()["tab"] == "regionals");
    let count = state.page()["shown"]["count"].clone();
    let before = last_good_check(app.home());
    std::fs::write(app.home().join(NEW_TOURNAMENT), "").expect("one more tournament on the site");
    app.click("check-now");
    app.wait_for("a finished check", |_| last_good_check(app.home()) > before);
    app.wait_for("an alert naming it", |_| {
        asked(app.home()).iter().any(|(port, what)| {
            port == "sent"
                && what["body"]
                    .as_str()
                    .is_some_and(|body| body.contains("Lisbon"))
        })
    });
    // Listed once the list has read the check's tournaments: the count may change before that, while the demo's own
    // checks of the start still land.
    let state = app.wait_for("the tournament listed", |state| {
        state.page()["shown"]["months"]
            .to_string()
            .contains("Lisbon, Portugal")
    });
    assert_ne!(state.page()["shown"]["count"], count, "counted too");
    assert_eq!(tournaments_of(app.home(), NEW_ORGANIZER), 1, "stored once");
    app.close();
}

#[test]
fn test_the_log_starts_with_the_run_header() {
    let app = App::drawn(app());
    let log = app.log();
    let start = log.find("==== Bounty Board ").expect("the run header");
    assert!(
        log[start..]
            .lines()
            .next()
            .is_some_and(|line| line.contains(" started ====")),
        "{log}"
    );
    let header: Vec<&str> = log[start..].lines().take(8).collect();
    assert!(
        header.iter().any(|line| line.contains("rust rewrite")),
        "{header:?}"
    );
    assert!(
        header.iter().any(|line| line.contains("data folder")),
        "{header:?}"
    );
    assert!(
        log.contains(" main bounty_board."),
        "every line names its thread: {log}"
    );
    app.close();
}
