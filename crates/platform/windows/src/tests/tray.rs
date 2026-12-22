/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.454502
+ Revised: 	2026/12/22 15:58:32.251695
*/

//! The tray icon (`tests/adapters/windows/test_windows.py`, the tray cases): its menu's labels follow the
//! language once relabelled, its items call their handlers, and its thread starts and stops cleanly.

use super::fakes::locked;
use crate::tray::{THREAD, TrayBackend, TrayIcon, TrayMenu};
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::{choose, t};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tracing::Level;

/// Stands in for the real icon: `run` blocks until `stop`, like the real message loop; a hanging one never ends.
#[derive(Default)]
struct FakeTray {
    stopped: AtomicBool,
    hang: bool,
    relabelled: Mutex<Vec<Vec<String>>>,
    menu: Mutex<Option<TrayMenu>>,
}

impl TrayBackend for FakeTray {
    fn run(&self, menu: TrayMenu) {
        *locked(&self.menu) = Some(menu);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !self.stopped.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn relabel(&self) {
        let labels = locked(&self.menu)
            .as_ref()
            .map(|menu| menu.labels())
            .unwrap_or_default();
        locked(&self.relabelled).push(labels.into_iter().map(|(_, label)| label).collect());
    }

    fn stop(&self) {
        if !self.hang {
            self.stopped.store(true, Ordering::SeqCst);
        }
    }
}

fn quiet_menu() -> TrayMenu {
    TrayMenu::new(Arc::new(|| ()), Arc::new(|| ()), Arc::new(|| ()))
}

fn tray(backend: Arc<FakeTray>) -> TrayIcon {
    TrayIcon::new(quiet_menu(), backend)
}

#[test]
fn test_tray_menu_labels_follow_the_language_once_relabelled() {
    let backend = Arc::new(FakeTray::default());
    let tray = tray(backend.clone());
    tray.start().unwrap();
    while locked(&backend.menu).is_none() {
        std::thread::sleep(Duration::from_millis(1));
    }
    choose("es");
    tray.relabel();
    let spanish = [t("tray.open"), t("tray.check"), t("tray.quit")];
    choose("en");
    assert_eq!(*locked(&backend.relabelled), [spanish.to_vec()]);
    assert_ne!(spanish[2], "Quit");
    tray.stop();
}

#[test]
fn test_tray_menu_items_call_their_handlers() {
    let called = Arc::new(Mutex::new(Vec::new()));
    let record = |name: &'static str| {
        let called = called.clone();
        Arc::new(move || locked(&called).push(name)) as Arc<dyn Fn() + Send + Sync>
    };
    let menu = TrayMenu::new(record("open"), record("check"), record("quit"));
    for entry in &menu.entries {
        assert!(menu.activate(entry.id));
    }
    assert_eq!(*locked(&called), ["open", "check", "quit"]);
    assert!(menu.entries[0].default && !menu.entries[1].default);
    menu.activate_default();
    assert_eq!(locked(&called).last(), Some(&"open"));
    assert!(!menu.activate("nothing"));
    assert!(
        TrayMenu::separated("quit") && !TrayMenu::separated("check"),
        "Quit stands apart"
    );
}

#[test]
fn test_tray_starts_on_its_own_thread_and_stops_cleanly() {
    let tray = tray(Arc::new(FakeTray::default()));
    let ((), logs) = logs_at(Level::INFO, || {
        tray.start().unwrap();
        assert_eq!(tray.thread(), Some((THREAD.to_owned(), true)));
        tray.stop();
    });
    assert_eq!(tray.thread(), None, "joined");
    let lines: Vec<&str> = logs.lines().collect();
    assert_eq!(lines.len(), 2, "{logs}");
    assert!(
        lines[0].ends_with("tray icon started") && lines[1].ends_with("tray icon stopped"),
        "{logs}"
    );
}

#[test]
fn test_tray_stopped_before_it_started_is_fine() {
    tray(Arc::new(FakeTray::default())).stop();
}

#[test]
fn test_tray_thread_that_will_not_stop_is_logged() {
    let backend = Arc::new(FakeTray {
        hang: true,
        ..FakeTray::default()
    });
    let tray = tray(backend.clone()).with_stop_wait(Duration::from_millis(50));
    tray.start().unwrap();
    let ((), logs) = logs_at(Level::ERROR, || tray.stop());
    assert!(logs.contains("tray thread did not stop"), "{logs}");
    backend.stopped.store(true, Ordering::SeqCst);
}

/// The real icon's handlers are global to the process: one test at a time sets them.
static REAL_TRAY: Mutex<()> = Mutex::new(());

/// Whether this process shows a tray icon now: asked of Windows' notification area itself, which answers a change
/// that changes nothing (`NIM_MODIFY` with no flags) only for an icon it holds. Unlike the icon's place on screen,
/// this works for an icon in the overflow area too.
#[cfg(windows)]
fn icon_shown() -> bool {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        System::Threading::GetCurrentProcessId,
        UI::{
            Shell::{NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW},
            WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId},
        },
    };
    /// The window class `tray-icon` gives each icon's window.
    const TRAY_CLASS: &str = "tray_icon_app";
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> i32 {
        // SAFETY: `found` is the Vec `icon_shown` passed, alive for the enumeration.
        let found = unsafe { &mut *(found as *mut Vec<HWND>) };
        let (mut process, mut class) = (0, [0_u16; 64]);
        // SAFETY: a window Windows gave; `process` and the buffer (its length given) outlive the calls.
        let length = unsafe {
            GetWindowThreadProcessId(window, &raw mut process);
            GetClassNameW(window, class.as_mut_ptr(), 64)
        };
        let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
        // SAFETY: no arguments.
        if process == unsafe { GetCurrentProcessId() } && class == TRAY_CLASS {
            found.push(window);
        }
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback reads `windows` only during this call.
    unsafe { EnumWindows(Some(visit), (&raw mut windows) as LPARAM) };
    windows.into_iter().any(|window| {
        (0..256).any(|id| {
            let icon = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: id,
                ..Default::default()
            };
            // SAFETY: a live NOTIFYICONDATAW with no flags: nothing of the icon is changed.
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const icon) != 0 }
        })
    })
}

/// Whether an icon is shown, or gone.
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Shown,
    Gone,
}

/// Waits up to 20 s until the icon is as `wanted`; whether it came to be.
#[cfg(windows)]
fn icon_comes_to(wanted: Icon) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while std::time::Instant::now() < deadline {
        let now = if icon_shown() {
            Icon::Shown
        } else {
            Icon::Gone
        };
        if now == wanted {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[cfg(windows)]
#[test]
fn lifecycle_the_real_tray_icon_shows_relabels_and_goes() {
    use crate::tray::SystemTray;
    let _one = locked(&REAL_TRAY);
    assert!(!icon_shown(), "no icon before the test");
    let backend = Arc::new(SystemTray::new());
    let tray = TrayIcon::new(quiet_menu(), backend.clone());
    let ((), logs) = logs_at(Level::WARN, || {
        tray.start().unwrap();
        assert!(icon_comes_to(Icon::Shown), "the icon is shown");
        tray.relabel();
        backend.post(0); // WM_NULL: handed on to Windows like any other message
        assert!(icon_shown(), "the icon stays through a relabel");
        tray.stop();
    });
    assert_eq!(tray.thread(), None);
    assert!(icon_comes_to(Icon::Gone), "the icon is gone once stopped");
    assert_eq!(
        logs, "",
        "shown, relabelled and taken away without a problem"
    );
}

#[cfg(windows)]
#[test]
fn unit_the_real_tray_stopped_before_its_thread_runs_shows_nothing() {
    use crate::tray::SystemTray;
    let _one = locked(&REAL_TRAY);
    let backend = SystemTray::new();
    backend.stop();
    backend.relabel();
    backend.run(quiet_menu());
    assert!(!icon_shown(), "no icon was shown");
}

#[cfg(windows)]
#[test]
fn unit_clicks_on_the_real_menu_and_icon_reach_their_handlers() {
    use crate::tray::win::{
        icon_handler, listen, menu_handler, on_icon_event, on_menu_click, stop_listening,
    };
    use tray_icon::{
        MouseButton, MouseButtonState, Rect, TrayIconEvent, TrayIconId, dpi::PhysicalPosition,
    };
    let _one = locked(&REAL_TRAY);
    let called = Arc::new(Mutex::new(Vec::new()));
    let record = |name: &'static str| {
        let called = called.clone();
        Arc::new(move || locked(&called).push(name)) as Arc<dyn Fn() + Send + Sync>
    };
    let menu = TrayMenu::new(record("open"), record("check"), record("quit"));
    let click = |button, button_state| TrayIconEvent::Click {
        id: TrayIconId::new("tray"),
        position: PhysicalPosition::new(0.0, 0.0),
        rect: Rect::default(),
        button,
        button_state,
    };
    on_icon_event(&menu, &click(MouseButton::Left, MouseButtonState::Up));
    on_icon_event(&menu, &click(MouseButton::Left, MouseButtonState::Down));
    on_icon_event(&menu, &click(MouseButton::Right, MouseButtonState::Up));
    on_menu_click(&menu, "check");
    icon_handler(&menu)(click(MouseButton::Left, MouseButtonState::Up));
    menu_handler(&menu)(tray_icon::menu::MenuEvent {
        id: tray_icon::menu::MenuId::new("quit"),
    });
    let ((), logs) = logs_at(Level::WARN, || {
        on_menu_click(&menu, "nothing");
        listen(&menu);
        listen(&menu);
        stop_listening();
    });
    assert_eq!(*locked(&called), ["open", "check", "open", "quit"]);
    assert!(
        logs.contains("unknown tray menu item") && logs.contains("handler was replaced"),
        "{logs}"
    );
}

/// A backend whose thread ends on a panic.
struct PanickingTray;

impl TrayBackend for PanickingTray {
    fn run(&self, _menu: TrayMenu) {
        panic!("the tray broke");
    }

    fn relabel(&self) {}

    fn stop(&self) {}
}

#[test]
fn unit_a_tray_thread_that_panicked_is_logged() {
    let tray = TrayIcon::new(quiet_menu(), Arc::new(PanickingTray));
    assert_eq!(tray.menu().entries.len(), 3);
    tray.start().unwrap();
    while tray.thread().is_some_and(|(_, running)| running) {
        std::thread::sleep(Duration::from_millis(1));
    }
    let ((), logs) = logs_at(Level::ERROR, || tray.stop());
    assert!(logs.contains("the tray thread ended on a panic"), "{logs}");
}
