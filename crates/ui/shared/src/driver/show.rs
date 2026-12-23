/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:00:14.481054
+ Revised: 	2026/12/20 11:52:11.135164
*/

//! The `show` request of the whole app: another tab, theme, look, language or width, changed as the app itself would
//! change them (through its settings), where a page's window has only `look` and `resize`. The shell says how.

use gpui::{App, Global, Window};
use serde::Deserialize;
use std::rc::Rc;

/// What to show; what is left out stays as it is.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Show {
    /// A tab, by its saved ID (`regionals`, `stores`…).
    pub tab: Option<String>,
    /// A theme of the catalogue, by its ID.
    pub theme: Option<String>,
    /// The system's look: `dark` or `light`.
    pub appearance: Option<super::Appearance>,
    /// A language, by its code.
    pub language: Option<String>,
    /// The width of the window's inside, in gpui's pixels.
    pub width: Option<f32>,
}

type Handler = Rc<dyn Fn(&Show, &mut Window, &mut App) -> Result<(), String>>;

struct Shows(Handler);

impl Global for Shows {}

/// How this window answers `show`; `Err` says why it can't, and fails the test.
pub fn on_show(
    handler: impl Fn(&Show, &mut Window, &mut App) -> Result<(), String> + 'static,
    cx: &mut App,
) {
    cx.set_global(Shows(Rc::new(handler)));
}

/// Do what a `show` request asks.
pub(super) fn show(asked: &Show, window: &mut Window, cx: &mut App) -> Result<(), String> {
    let Some(shows) = cx.try_global::<Shows>() else {
        return Err("only the app's window answers show; a page has look and resize".to_owned());
    };
    let handler = Rc::clone(&shows.0);
    handler(asked, window, cx)
}

#[cfg(test)]
mod tests {
    use super::Show;

    #[test]
    fn unit_a_show_request_names_what_it_changes_and_refuses_what_it_does_not_know() {
        let asked: Show = serde_json::from_str(r#"{"tab": "map", "width": 760}"#).expect("reads");
        assert_eq!(asked.tab.as_deref(), Some("map"));
        assert_eq!(asked.width, Some(760.0));
        assert!(asked.theme.is_none() && asked.appearance.is_none());
        assert!(serde_json::from_str::<Show>(r#"{"tabs": "map"}"#).is_err());
    }
}
