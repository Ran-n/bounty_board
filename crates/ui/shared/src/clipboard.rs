/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.155527
+ Revised: 	2026/12/20 02:48:10.155527
*/

//! The clipboard, and saying that something was copied. In a window the UI tests drive, one of the window's own.

use crate::messages;
use gpui::{App, ClipboardItem};

/// Put `text` on the clipboard.
pub fn write(text: String, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    if crate::motion::is_driven(cx) {
        cx.global_mut::<crate::driver::given::Given>().clipboard = Some(text);
        return;
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

/// The clipboard's text, when it holds one.
pub fn read(cx: &App) -> Option<String> {
    #[cfg(feature = "test-driver")]
    if crate::motion::is_driven(cx) {
        return cx.global::<crate::driver::given::Given>().clipboard.clone();
    }
    cx.read_from_clipboard()?.text()
}

/// Put `text` on the clipboard and say so; `what` names it ("Email") in the message.
pub fn copy(text: String, what: &str, cx: &mut App) {
    write(text, cx);
    messages::show(
        bounty_board_i18n::t_with("common.copied", &[("what", &what)]),
        cx,
    );
}
