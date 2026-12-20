/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:00:15.670790
+ Revised: 	2026/12/20 11:52:11.217616
*/

//! Asking the whole app for a tab, a theme, a look, a language or a width.

use super::{App, Appearance, State};
use serde_json::json;

/// What the app is to show; what isn't named stays as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Show<'a> {
    /// A tab, by its saved ID (`regionals`, `stores`…).
    pub tab: Option<&'a str>,
    pub theme: Option<&'a str>,
    /// The system's look, which a theme with both follows.
    pub appearance: Option<Appearance>,
    pub language: Option<&'a str>,
    /// The width of the window's inside.
    pub width: Option<f32>,
}

impl Appearance {
    fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

impl App {
    /// Show the app's window so, and wait until it is drawn. The theme and the language go through the settings, as
    /// when they are picked in the Settings tab. Only the app answers it; a page has [`App::look`] and [`App::resize`].
    pub fn show(&self, asked: Show<'_>) -> State {
        let appearance = asked.appearance.map(Appearance::name);
        let request = json!({
            "command": "show", "tab": asked.tab, "theme": asked.theme, "appearance": appearance,
            "language": asked.language, "width": asked.width,
        });
        let before = self.state().frame();
        self.ask(&request);
        self.wait_for(&format!("{asked:?}"), |state| {
            let page = state.page();
            let is =
                |name: &str, value: Option<&str>| value.is_none_or(|value| page[name] == value);
            state.frame() > before
                && is("tab", asked.tab)
                && is("theme", asked.theme)
                && is("language", asked.language)
                && is("appearance", appearance)
                && asked
                    .width
                    .is_none_or(|width| state.size()[0] == f64::from(width))
        })
    }
}
