/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:22.715804
+ Revised: 	2026/12/23 15:00:28.006254
*/

//! Where the user lives: by the name of the place, looked up once, or picked on the map.

use crate::{
    Services,
    layout::{TEXT, labelled},
};
use bounty_board_i18n::t;
use bounty_board_settings::{SettingsLocked, choices::home_text};
use bounty_board_stores::HomeError;
use bounty_board_ui_shared::{
    Icon, Located,
    background::{self, Job, JobError},
    controls::{Button, SelectableText, section},
    fields::{InputEvent, TextField, TextInput},
    messages,
    settings::refusal_text,
    style::{SMALL, row},
    tab::Request,
    theme,
};
use gpui::{
    AppContext, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Window, div, px,
};
use std::sync::Arc;

const TARGET: &str = "bounty_board::settings";
const GEOCODE_THREAD: &str = "bounty-board-geocode-home";

/// Why the home typed isn't the home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrong {
    /// Nothing was typed.
    Empty,
    /// The location service didn't answer.
    Unavailable,
    /// There is no such place.
    NotFound,
    /// It was found, but the settings can't be saved.
    Locked(SettingsLocked),
    Bug,
}

impl Wrong {
    fn of(error: &JobError<HomeError>) -> Self {
        match error {
            JobError::Expected(HomeError::Geocode(_)) => Self::Unavailable,
            JobError::Expected(HomeError::Locked(locked)) => Self::Locked(*locked),
            JobError::Bug => Self::Bug,
        }
    }

    fn text(self) -> String {
        match self {
            Self::Empty => t("settings.home.type_first"),
            Self::Unavailable => t("settings.home.unavailable"),
            Self::NotFound => t("settings.home.not_found"),
            Self::Locked(locked) => refusal_text(locked),
            Self::Bug => t("failure.bug"),
        }
    }
}

pub(crate) struct Home {
    services: Services,
    place: Entity<TextInput>,
    wrong: Option<Wrong>,
    /// The place typed is being looked up.
    locating: bool,
}

impl EventEmitter<Request> for Home {}

impl Home {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = services.settings.current().home.label.clone();
        let place = cx.new(|cx| TextInput::new("home-place", &label, window, cx));
        cx.subscribe(&place, |home, _, event, cx| {
            if *event == InputEvent::Submitted {
                home.locate(cx);
            }
        })
        .detach();
        Self {
            services,
            place,
            wrong: None,
            locating: false,
        }
    }

    /// The home saved, unless another is being looked up.
    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        if !self.locating {
            let label = self.services.settings.current().home.label.clone();
            self.fill(&label, cx);
        }
    }

    fn fill(&mut self, label: &str, cx: &mut Context<Self>) {
        self.wrong = None;
        self.place.update(cx, |place, cx| place.set_text(label, cx));
        cx.notify();
    }

    /// Look the place typed up and make it the home.
    pub fn locate(&mut self, cx: &mut Context<Self>) {
        if self.locating {
            return;
        }
        cx.notify();
        let place = self.place.read(cx).text().trim().to_owned();
        if place.is_empty() {
            self.wrong = Some(Wrong::Empty);
            return;
        }
        self.locating = true;
        let data = Arc::clone(&self.services.data);
        background::run(
            Job::new(GEOCODE_THREAD),
            cx,
            move || data.set_home(&place),
            |home, found, cx| {
                home.locating = false;
                home.wrong = match found {
                    Ok(Some(_)) => None,
                    Ok(None) => Some(Wrong::NotFound),
                    Err(error) => Some(Wrong::of(&error)),
                };
                if home.wrong.is_none() && home.services.settings.current().stores.enabled {
                    home.services.data.search_stores(); // the store events around the new home, now
                }
                cx.notify();
            },
        );
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if let Err(refused) = self.services.data.clear_home() {
            tracing::error!(target: TARGET, "clearing home failed: {refused}");
            messages::error(refusal_text(refused), cx);
            return;
        }
        self.fill("", cx);
    }

    fn buttons(&self, cx: &Context<Self>) -> [Button; 3] {
        let set = Button::new("home-set", t("settings.home.set"))
            .primary()
            .icon(Icon::MyLocation)
            .busy(self.locating)
            .on_click(cx.listener(|home, _, _, cx| home.locate(cx)));
        let clear = Button::new("home-clear", t("settings.home.clear"))
            .quiet()
            .icon(Icon::Clear)
            // While a place is looked up, its answer would undo either.
            .enabled(!self.locating && self.services.settings.current().home.is_set())
            .on_click(cx.listener(|home, _, _, cx| home.clear(cx)));
        let pick = Button::new("home-pick", t("settings.home.pick_on_map"))
            .quiet()
            .icon(Icon::AddLocationAltOutlined)
            .enabled(!self.locating)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::PickHomeOnMap)));
        [set, clear, pick]
    }

    fn field(&self) -> TextField {
        let field = TextField::new(&self.place)
            .hint(t("settings.home.hint"))
            .width(TEXT);
        match self.wrong {
            Some(wrong) => field.error(wrong.text()),
            None => field,
        }
    }

    fn where_it_is(&self, cx: &Context<Self>) -> Div {
        let text = home_text(
            &self.services.settings.current().home,
            bounty_board_i18n::shared(),
        );
        div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(SelectableText::new("home-where", text))
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = row().flex_wrap().gap_2().children(self.buttons(cx));
        let typed = row()
            .items_start()
            .flex_wrap()
            .gap_2()
            .child(self.field())
            .child(buttons);
        section(&t("settings.home.title"), Some(t("settings.home.note")), cx)
            .child(labelled(t("settings.home.field"), typed, cx))
            .child(self.where_it_is(cx))
            .located("settings-home")
    }
}

#[cfg(feature = "test-driver")]
impl Home {
    pub fn told(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let home = &self.services.settings.current().home;
        serde_json::json!({
            "place": self.place.read(cx).text(), "typing": self.place.read(cx).is_focused(window),
            "error": self.wrong.map(Wrong::text),
            "locating": self.locating, "set": home.is_set(),
            "where": home_text(home, bounty_board_i18n::shared()),
        })
    }
}

#[cfg(test)]
impl Home {
    pub fn place(&self) -> &Entity<TextInput> {
        &self.place
    }
}
