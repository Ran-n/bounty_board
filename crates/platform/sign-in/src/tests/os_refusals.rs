/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 03:01:29.169275
+ Revised: 	2026/12/16 03:56:14.314199
*/

//! What Windows refuses the engine's window, done for real: the scale and the class asked for a second time, and a
//! window closed or cloaked after it is gone. Each refusal is logged; nothing fails.

use super::real_windows::one_at_a_time;
use crate::child::view::{Flags, Showing, WindowSpec};
use crate::engine::window::{Parent, register, set_dpi_awareness};
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::Area;

fn spec() -> WindowSpec {
    WindowSpec {
        title: "Bounty Board refusal test".to_owned(),
        html: None,
        url: None,
        area: Area::new(0, 0, 200, 100),
        frameless: true,
        showing: Showing::Hidden,
        background: String::new(),
        storage: std::path::PathBuf::new(),
        on_load: None,
        local_only: true,
    }
}

#[test]
fn unit_what_windows_refuses_the_window_is_logged() {
    let _one = one_at_a_time();
    let logged = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                logs_at(tracing::Level::DEBUG, || {
                    set_dpi_awareness();
                    set_dpi_awareness();
                    register();
                    register();
                    let parent = Parent::create(&spec(), &Flags::default()).expect("a window");
                    parent.destroy();
                    parent.destroy();
                    parent.show(Showing::Cloaked);
                })
                .1
            })
            .join()
            .expect("the window's thread")
    });
    for refused in [
        "the window keeps Windows' DPI scaling",
        "could not register the window class",
        "could not close the window",
        "the test window could not be cloaked",
    ] {
        assert!(logged.contains(refused), "{refused}: {logged}");
    }
}
