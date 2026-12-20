/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.522919
+ Revised: 	2026/12/20 02:48:13.522919
*/

//! Asking where to save a file, in the system's own dialog.

use crate::messages;
use gpui::{App, Context, Task};
use std::path::PathBuf;

const TARGET: &str = "bounty_board::window";

/// Ask where to save a file called `name`, and hand the place to `then`; nothing happens when the user cancels.
/// The file keeps `name`'s extension, whatever was typed.
pub fn save_file<V: 'static>(
    name: &str,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, PathBuf, &mut Context<V>) + 'static,
) {
    let extension = PathBuf::from(name)
        .extension()
        .map(std::ffi::OsStr::to_owned);
    let asked = ask(name, cx);
    cx.spawn(async move |view, cx| {
        let Some(mut path) = asked.await else {
            return;
        };
        if let Some(extension) = extension {
            path.set_extension(extension);
        }
        if let Err(error) = view.update(cx, |view, cx| then(view, path, cx)) {
            tracing::info!(target: TARGET, "a file was picked for a view that is gone: {error:#}");
        }
    })
    .detach();
}

/// The place picked; `None` when the user cancelled or the dialog failed, which is told.
fn ask(name: &str, cx: &mut App) -> Task<Option<PathBuf>> {
    #[cfg(feature = "test-driver")]
    if crate::motion::is_driven(cx) {
        let given = cx.global_mut::<crate::driver::given::Given>();
        given.offered.push(name.to_owned());
        return Task::ready(given.save_to.take());
    }
    let folder = std::env::home_dir().unwrap_or_default();
    let asked = cx.prompt_for_new_path(&folder, Some(name));
    cx.spawn(async move |cx| match asked.await {
        Ok(Ok(picked)) => picked,
        Ok(Err(error)) => {
            tracing::error!(target: TARGET, "the save dialog failed: {error:#}");
            let words = bounty_board_i18n::t("failure.bug");
            if cx.update(|cx| messages::error(words, cx)).is_err() {
                tracing::info!(target: TARGET, "the app ended while a save dialog was open");
            }
            None
        }
        Err(_) => None, // the dialog went with its window
    })
}
