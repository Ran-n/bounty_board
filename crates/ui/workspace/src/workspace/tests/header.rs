/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.044244
+ Revised: 	2026/12/22 18:31:14.866079
*/

//! What the header says and offers. Its words are `model/check`'s; here, that the window shows them, in their colour,
//! and what its notice does.

use super::{
    made_up::{World, checked, version_out, went_well},
    read, remembering, setup, told, window,
};
use crate::{Progress, Tray, Workspace, workspace::draw::tone_color};
use bounty_board_check::{Activity, Reading, Tone};
use bounty_board_core::store::{RunOutcome, StoreError};
use bounty_board_settings::Border;
use bounty_board_ui_shared::{Role, begin_frame, driver::place_of, tab::TabId, theme};
use gpui::{
    AppContext, Bounds, Context, Entity, Hsla, IntoElement, Pixels, Render, TestAppContext,
    VisualTestContext, Window,
};

fn says(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, Tone) {
    workspace.read_with(cx, |workspace, _| workspace.status())
}

#[gpui::test]
fn test_the_header_says_which_background_read_is_running(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    for (reading, text) in [
        (Reading::Products, "Reading the product list…"),
        (Reading::Stores, "Searching TCG+…"),
    ] {
        world.data.with(|model| model.activity.reading = reading);
        assert_eq!(says(&workspace, cx), (text.to_owned(), Tone::Quiet));
        let activity = world.data.with(|model| model.activity.clone());
        assert!(activity.busy() && activity.may_check());
    }
}

#[gpui::test]
fn test_header_says_when_store_events_are_searched_on_their_own(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    world
        .data
        .with(|model| model.activity.reading = Reading::Stores);
    world.data.tell();
    read(&workspace, cx);
    assert_eq!(says(&workspace, cx).0, "Searching TCG+…");
    world
        .data
        .with(|model| model.activity = Activity::default());
    world.data.tell();
    read(&workspace, cx);
    assert!(says(&workspace, cx).0.starts_with("Checked"));
}

#[gpui::test]
fn test_a_background_error_shows_in_the_header_in_the_warning_colour(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    world
        .data
        .with(|model| "Couldn't reach TCG+.".clone_into(&mut model.activity.last_error));
    let (text, tone) = says(&workspace, cx);
    assert_eq!(text, "Background error: Couldn't reach TCG+.");
    cx.update(|_, cx| {
        let palette = theme::active(cx);
        let danger = Hsla::from(palette.ink(Role::Danger));
        assert_eq!(tone_color(tone, palette), danger);
        assert_eq!(tone_color(Tone::Quiet, palette), palette.fg_dim.into());
    });
}

#[gpui::test]
fn test_a_failed_last_check_shows_when_and_why(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let failed = RunOutcome {
        ok: false,
        error: "down".to_owned(),
        ..RunOutcome::ok()
    };
    world.data.with(|model| model.log = Ok(checked(failed)));
    let (workspace, cx) = window(&world, Tray::None, cx);
    let (text, tone) = says(&workspace, cx);
    assert!(text.starts_with("Last check failed"), "{text}");
    assert!(text.ends_with(": down"), "{text}");
    assert_eq!(tone, Tone::Wrong);
}

#[gpui::test]
fn test_the_last_check_counts_store_events_and_notes_pages_that_failed(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let partly = RunOutcome {
        store_events_found: 4,
        error: "one page".to_owned(),
        ..went_well()
    };
    world.data.with(|model| model.log = Ok(checked(partly)));
    let (workspace, cx) = window(&world, Tray::None, cx);
    let (text, tone) = says(&workspace, cx);
    let counts = "2 events · 3 tournaments · 4 store events · some pages failed";
    assert!(text.ends_with(counts), "{text}");
    cx.update(|_, cx| {
        let palette = theme::active(cx);
        let notice = Hsla::from(palette.ink(Role::Changed));
        assert_eq!(tone_color(tone, palette), notice);
    });
}

#[gpui::test]
fn unit_a_log_that_cannot_be_read_is_told_and_what_was_said_stays(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let before = says(&workspace, cx);
    let broken = StoreError::Failed("the disk is gone".to_owned());
    world.data.with(|model| model.log = Err(broken));
    world.data.tell();
    read(&workspace, cx);
    assert_eq!(says(&workspace, cx), before);
    assert_eq!(told(cx).len(), 1);
}

#[gpui::test]
fn unit_the_notice_does_what_it_offers_or_opens_the_updates_section(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let offered = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |workspace, cx| {
            workspace.offer(cx).map(|offer| offer.label)
        })
    };
    assert_eq!(offered(cx), None);
    *world.doors.offer.borrow_mut() = Some(version_out(Progress::Waiting));
    assert_eq!(offered(cx), Some("Install 1.2.0".into()));
    let click = |cx: &mut VisualTestContext| {
        workspace.update(cx, Workspace::click_update);
        workspace.read_with(cx, |workspace, _| workspace.open)
    };
    *world.doors.installs.borrow_mut() = true;
    assert_eq!(click(cx), TabId::Regionals);
    assert_eq!(world.asked(), ["act"]);
    *world.doors.installs.borrow_mut() = false;
    assert_eq!(click(cx), TabId::Settings);
    assert_eq!(world.asked(), ["act", "act", "reveal updates"]);
}

/// Cancel stands beside the notice only while the new version is downloaded, and stops the download.
#[gpui::test]
fn unit_cancel_beside_the_notice_stops_the_download(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let offers_cancel = |cx: &mut VisualTestContext| {
        workspace.update(cx, |workspace, cx| workspace.cancel_button(cx).is_some())
    };
    for progress in [Progress::Waiting, Progress::UnderWay, Progress::Downloading] {
        *world.doors.offer.borrow_mut() = Some(version_out(progress));
        assert_eq!(
            offers_cancel(cx),
            progress == Progress::Downloading,
            "{progress:?}"
        );
    }
    workspace.update(cx, Workspace::cancel_update);
    assert_eq!(world.asked(), ["cancel"]);
}

/// Hiding needs a tray to come back from.
#[gpui::test]
fn test_header_has_no_hide_button_without_callback(cx: &mut TestAppContext) {
    for (tray, shown) in [(Tray::None, false), (Tray::Shown, true)] {
        let world = remembering(|_| ());
        let (workspace, cx) = window(&world, tray, &mut *cx);
        let button = workspace.update(cx, |workspace, cx| workspace.hide_button(cx).is_some());
        assert_eq!(button, shown, "{tray:?}");
    }
}

/// The workspace in a root that notes where each named element is drawn, as the app's window does.
struct Framed(Entity<Workspace>);

impl Render for Framed {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        begin_frame(window, cx);
        self.0.clone()
    }
}

fn framed<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let setup = setup(world, Tray::None);
    let placement = world.settings.now().view.window.clone();
    let (root, cx) = cx.add_window_view(|window, cx| {
        Framed(cx.new(|cx| Workspace::new(setup, placement, window, cx)))
    });
    let workspace = root.read_with(cx, |root, _| root.0.clone());
    workspace.update(cx, |workspace, _| {
        workspace.asks.is_minimized = |_| false;
        workspace.asks.border = |_| Border::default();
    });
    read(&workspace, cx);
    (workspace, cx)
}

fn notice_place(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.refresh()); // no frame comes by itself here
    cx.run_until_parked();
    cx.update(|_, cx| place_of("update-notice", cx))
        .expect("the notice is drawn")
}

/// The notice stays where it is while the status line beside it changes its words (they come a moment after the
/// window opens, and with every check), so a click aimed at it lands on it.
#[gpui::test]
fn regression_the_notice_stays_put_when_the_status_line_changes(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    *world.doors.offer.borrow_mut() = Some(version_out(Progress::Waiting));
    let (workspace, cx) = framed(&world, cx);
    let before = notice_place(cx);
    world
        .data
        .with(|model| model.activity.reading = Reading::Products);
    world.data.tell();
    read(&workspace, cx);
    assert_eq!(says(&workspace, cx).0, "Reading the product list…");
    assert_eq!(notice_place(cx), before);
}
