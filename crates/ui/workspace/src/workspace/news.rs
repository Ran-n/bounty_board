/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:39.042449
+ Revised: 	2026/12/22 16:02:37.098721
*/

//! What changes without the window asking: the model's data, the settings, the licence, the system's look. The
//! listeners may be called on any thread, so they only send a word; a task of the window acts on it, several of a
//! kind at once.

use super::{TARGET, Workspace};
use crate::services::Told;
use bounty_board_ui_shared::{
    messages,
    settings::write_failure_text,
    theme::{self, Brightness},
};
use gpui::{Context, Window, WindowAppearance};
use std::sync::Arc;

/// One thing that changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum News {
    /// What the tabs show may have.
    Data,
    Settings,
    /// The settings file could not be written, in words for the user.
    NotWritten(String),
    Licence,
}

type Sender = async_channel::Sender<News>;

fn send(to: &Sender, news: News) {
    if to.try_send(news).is_err() {
        tracing::debug!(target: TARGET, "the window is gone; nobody is told of a change");
    }
}

fn tells(to: &Sender, news: News) -> Told {
    let to = to.clone();
    Arc::new(move || send(&to, news.clone()))
}

/// `first` and all that is waiting behind it, each once, in the order it came.
fn together(first: News, waiting: &async_channel::Receiver<News>) -> Vec<News> {
    let mut several = vec![first];
    while let Ok(next) = waiting.try_recv() {
        if !several.contains(&next) {
            several.push(next);
        }
    }
    several
}

impl Workspace {
    /// Hear of every change from now on.
    pub(super) fn listen(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (sender, news) = async_channel::unbounded();
        self.licence_news = Some(tells(&sender, News::Licence));
        let (data, settings) = (&self.services.data, &self.services.settings);
        data.on_change(tells(&sender, News::Data));
        data.on_licence(tells(&sender, News::Licence));
        let changed = tells(&sender, News::Settings);
        settings.subscribe(Box::new(move |_| changed()));
        settings.subscribe_write_failed(Box::new(move |error| {
            send(&sender, News::NotWritten(write_failure_text(error)));
        }));
        cx.spawn_in(window, async move |workspace, cx| {
            while let Ok(first) = news.recv().await {
                let several = together(first, &news);
                let heard = workspace.update_in(cx, |workspace, window, cx| {
                    let each = several.into_iter();
                    each.for_each(|one| workspace.hear(one, window, cx));
                });
                if heard.is_err() {
                    return; // the window is gone
                }
            }
        })
        .detach();
    }

    pub(super) fn hear(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaving {
            tracing::debug!(target: TARGET, ?news, "skipped: the window is closing");
            return;
        }
        match news {
            News::Data => self.refresh(cx),
            News::Settings => self.follow_settings(window, cx),
            News::NotWritten(text) => messages::error(text, cx),
            News::Licence => self.apply_licence(window, cx),
        }
    }

    /// The theme and the language, when they are other ones now. Nothing is made anew: every view words and colours
    /// itself as it draws, so what is open, typed or scrolled stays.
    fn follow_settings(&mut self, window: &Window, cx: &mut Context<Self>) {
        let theme = self.services.settings.current().theme.clone();
        if theme != self.theme_id {
            self.theme_id = theme;
            self.apply_theme(window, cx);
            tracing::info!(target: TARGET, "theme applied: {}", self.theme_id);
        }
        let language = bounty_board_i18n::language();
        if language != self.language {
            self.language = language;
            cx.refresh_windows();
            tracing::info!(target: TARGET, "language applied: {language}");
        }
    }

    /// The look in use: the one a test asks for, else the system's.
    pub(super) fn brightness(&self, window: &Window) -> Brightness {
        self.forced
            .unwrap_or_else(|| system_brightness(window.appearance()))
    }

    pub(super) fn apply_theme(&self, window: &Window, cx: &mut Context<Self>) {
        theme::activate(&self.theme_id, self.brightness(window), cx);
    }

    /// The system went dark or light: only a theme with both follows.
    pub(super) fn follow_system(&mut self, window: &Window, cx: &mut Context<Self>) {
        if theme::get(&self.theme_id).follows_system() {
            self.apply_theme(window, cx);
        }
    }
}

/// Whether the system shows windows dark or light, as the window sees it.
fn system_brightness(appearance: WindowAppearance) -> Brightness {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Brightness::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Brightness::Dark,
    }
}
