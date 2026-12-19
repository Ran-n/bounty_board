/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.032460
+ Revised: 	2026/12/16 00:37:09.771698
*/

//! The real tray icon: `tray-icon` and its menu, shown from the tray's thread, which runs Windows' message loop
//! until [`SystemTray::stop`] posts it the quit message.

use super::{TITLE, TrayBackend, TrayMenu, locked};
use crate::icon::{TRAY, tray};
use std::{
    ptr,
    sync::{Arc, Mutex},
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use windows_sys::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
        TranslateMessage, WM_APP, WM_QUIT,
    },
};

const TARGET: &str = "bounty_board::tray";
/// Asks the tray's thread to put the menu's labels in the language in use.
const WM_RELABEL: u32 = WM_APP + 1;

#[derive(Default)]
struct State {
    thread: Option<u32>,
    stopping: bool,
}

/// The tray icon in Windows' notification area.
#[derive(Default)]
pub struct SystemTray {
    state: Mutex<State>,
}

impl SystemTray {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn post(&self, message: u32) {
        if let Some(thread) = locked(&self.state).thread {
            // SAFETY: posting a message with no pointers in it to a thread that has a message queue.
            if unsafe { PostThreadMessageW(thread, message, 0, 0) } == 0 {
                tracing::warn!(target: TARGET, "could not reach the tray's thread: {}", std::io::Error::last_os_error());
            }
        }
    }
}

/// The icon and the menu items it shows, living on the tray's thread.
struct Shown {
    _icon: tray_icon::TrayIcon,
    items: Vec<(&'static str, MenuItem)>,
}

fn show(menu: &TrayMenu) -> Result<Shown, Box<dyn std::error::Error>> {
    let bar = Menu::new();
    let mut items = Vec::new();
    for (id, label) in menu.labels() {
        if TrayMenu::separated(id) {
            bar.append(&PredefinedMenuItem::separator())?;
        }
        let item = MenuItem::with_id(id, label, true, None);
        bar.append(&item)?;
        items.push((id, item));
    }
    let image = tray();
    let icon = Icon::from_rgba(image.into_raw(), TRAY, TRAY)?;
    let shown = TrayIconBuilder::new()
        .with_menu(Box::new(bar))
        .with_tooltip(TITLE)
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?;
    Ok(Shown {
        _icon: shown,
        items,
    })
}

/// A click on the menu item `id`.
pub(crate) fn on_menu_click(menu: &TrayMenu, id: &str) {
    if !menu.activate(id) {
        tracing::warn!(target: TARGET, "a click on an unknown tray menu item {id:?}");
    }
}

/// A mouse event on the icon: a left click (released) is the default item, Open.
pub(crate) fn on_icon_event(menu: &TrayMenu, event: &TrayIconEvent) {
    let left_click = matches!(
        event,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    );
    if left_click {
        menu.activate_default();
    }
}

/// What a click on the menu does.
pub(crate) fn menu_handler(menu: &TrayMenu) -> impl Fn(MenuEvent) + Send + Sync + 'static {
    let menu = menu.clone();
    move |event: MenuEvent| on_menu_click(&menu, &event.id.0)
}

/// What a mouse event on the icon does.
pub(crate) fn icon_handler(menu: &TrayMenu) -> impl Fn(TrayIconEvent) + Send + Sync + 'static {
    let menu = menu.clone();
    move |event: TrayIconEvent| on_icon_event(&menu, &event)
}

pub(crate) fn listen(menu: &TrayMenu) {
    if MenuEvent::set_event_handler(Some(Arc::new(menu_handler(menu)))).is_some() {
        tracing::warn!(target: TARGET, "another tray menu's handler was replaced");
    }
    TrayIconEvent::set_event_handler(Some(icon_handler(menu)));
}

pub(crate) fn stop_listening() {
    MenuEvent::set_event_handler(None);
    TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
}

/// Windows' message loop, until the quit message; a relabel request is answered here, on the menu's thread.
fn pump(menu: &TrayMenu, shown: &Shown) {
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: `message` is a valid MSG to fill; the loop ends on WM_QUIT (0) or an error (-1).
    while unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } > 0 {
        if message.message == WM_RELABEL && message.hwnd.is_null() {
            for (id, label) in menu.labels() {
                if let Some((_, item)) = shown.items.iter().find(|(known, _)| *known == id) {
                    item.set_text(label);
                }
            }
            continue;
        }
        // SAFETY: a message GetMessageW filled, handed on as Windows expects.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

impl TrayBackend for SystemTray {
    fn run(&self, menu: TrayMenu) {
        let mut message: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: makes sure this thread has a message queue before anyone posts to it.
        unsafe { PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_NOREMOVE) };
        {
            let mut state = locked(&self.state);
            if state.stopping {
                return;
            }
            // SAFETY: no arguments.
            state.thread = Some(unsafe { GetCurrentThreadId() });
        }
        match show(&menu) {
            Ok(shown) => {
                listen(&menu);
                pump(&menu, &shown);
                stop_listening();
            }
            Err(error) => {
                tracing::error!(target: TARGET, "the tray icon could not be shown: {error}")
            }
        }
        locked(&self.state).thread = None;
    }

    fn relabel(&self) {
        self.post(WM_RELABEL);
    }

    fn stop(&self) {
        locked(&self.state).stopping = true;
        self.post(WM_QUIT);
    }
}
