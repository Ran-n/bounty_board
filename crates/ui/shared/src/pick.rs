/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.522919
+ Revised: 	2026/12/23 15:00:29.030364
*/

//! Asking where to save a file, in the system's own dialog.

use crate::messages;
use gpui::{App, Context, Task};
use std::{ffi::OsStr, path::PathBuf};

const TARGET: &str = "bounty_board::window";

/// Ask where to save a file called `name`, and hand the place to `then`; nothing happens when the user cancels.
/// The file gets `name`'s extension when what was typed has another or none.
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
            path = with_extension(path, &extension);
        }
        if let Err(error) = view.update(cx, |view, cx| then(view, path, cx)) {
            tracing::info!(target: TARGET, "a file was picked for a view that is gone: {error:#}");
        }
    })
    .detach();
}

/// `path` ending in `extension`, added after what was typed. The dialog asked before replacing the file typed, not the
/// one with the extension added: when that one exists, a free name beside it is taken (`cup (2).ics`).
fn with_extension(path: PathBuf, extension: &OsStr) -> PathBuf {
    if path
        .extension()
        .is_some_and(|typed| typed.eq_ignore_ascii_case(extension))
    {
        return path;
    }
    let named = |count: u32| {
        let mut name = path.as_os_str().to_owned();
        if count > 1 {
            name.push(format!(" ({count})"));
        }
        name.push(".");
        name.push(extension);
        PathBuf::from(name)
    };
    let mut count = 1;
    while named(count).exists() {
        count += 1;
    }
    named(count)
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

#[cfg(test)]
mod tests {
    use super::with_extension;
    use std::{ffi::OsStr, fs};

    #[test]
    fn regression_a_name_typed_without_its_extension_never_replaces_a_file_unasked() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let at = |name: &str| folder.path().join(name);
        let ics = OsStr::new("ics");
        assert_eq!(with_extension(at("cup"), ics), at("cup.ics"));
        assert_eq!(with_extension(at("cup v1.2"), ics), at("cup v1.2.ics"));
        fs::write(at("cup.ics"), "mine").expect("a file");
        assert_eq!(with_extension(at("cup"), ics), at("cup (2).ics"));
        fs::write(at("cup (2).ics"), "mine").expect("a file");
        assert_eq!(with_extension(at("cup"), ics), at("cup (3).ics"));
        assert_eq!(
            with_extension(at("cup.ICS"), ics),
            at("cup.ICS"),
            "the dialog asked about this one"
        );
    }
}
