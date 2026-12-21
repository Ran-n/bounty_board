/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:33.642822
+ Revised: 	2026/12/21 00:28:46.347662
*/

//! The tab: its sections under each other, from where the user is and what they follow, over what alerts and how it
//! reaches them, to the app itself, its updates and who makes it.

use crate::{
    Services, UpdateActions,
    credits::{Closed, Credits},
    sections::{
        about,
        alerts::Alerts,
        appearance::Appearance,
        channels::Channels,
        following::Following,
        home::Home,
        licence::{self, Stood},
        stores::Stores,
        system::System,
        updates::Updates,
    },
};
use bounty_board_settings::ViewState;
#[cfg(feature = "test-driver")]
use bounty_board_ui_shared::driver::Inspect;
use bounty_board_ui_shared::{
    Located, Role,
    controls::ScrollArea,
    fields::finish_editing,
    tab::{Request, Tab, Taken},
    theme,
};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Keystroke,
    ParentElement, Render, ScrollHandle, Styled, Subscription, Window, div, px,
};

/// The room under each section.
const GAP: f32 = 14.0;

pub struct SettingsTab {
    pub(crate) services: Services,
    pub(crate) home: Entity<Home>,
    pub(crate) following: Entity<Following>,
    pub(crate) stores: Entity<Stores>,
    pub(crate) alerts: Entity<Alerts>,
    pub(crate) channels: Entity<Channels>,
    pub(crate) licence: Stood,
    pub(crate) appearance: Entity<Appearance>,
    pub(crate) system: Entity<System>,
    pub(crate) updates: Entity<Updates>,
    /// The Credits page, while it is open instead of the sections.
    pub(crate) credits: Option<(Entity<Credits>, Subscription)>,
    pub(crate) scroll: ScrollHandle,
}

impl EventEmitter<Request> for SettingsTab {}

impl SettingsTab {
    /// `updates` are the buttons the header shares.
    pub fn new(
        services: Services,
        updates: Entity<UpdateActions>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let of = || services.clone();
        let home = cx.new(|cx| Home::new(of(), window, cx));
        cx.subscribe(&home, |_, _, asked: &Request, cx| cx.emit(asked.clone()))
            .detach();
        Self {
            home,
            following: cx.new(|cx| Following::new(of(), window, cx)),
            stores: cx.new(|cx| Stores::new(of(), window, cx)),
            alerts: cx.new(|cx| Alerts::new(of(), window, cx)),
            channels: cx.new(|cx| Channels::new(of(), window, cx)),
            licence: Stood::now(&services),
            appearance: cx.new(|_| Appearance::new(of())),
            system: cx.new(|_| System::new(of())),
            updates: cx.new(|cx| Updates::new(of(), updates, cx)),
            credits: None,
            scroll: ScrollHandle::new(),
            services,
        }
    }

    /// The Updates section comes to the top, as far as the page goes; on the next frame when the tab isn't shown yet.
    pub fn reveal_updates(&mut self, cx: &mut Context<Self>) {
        self.credits = None;
        let updates = usize::from(self.warning().is_some()) + Self::UPDATES;
        self.scroll.scroll_to_top_of_item(updates);
        cx.notify();
    }

    /// Where Updates is among the sections.
    const UPDATES: usize = 8;

    pub(crate) fn open_credits(&mut self, cx: &mut Context<Self>) {
        let services = self.services.clone();
        let credits = cx.new(|_| Credits::new(services));
        let closed = cx.subscribe(&credits, |tab, _, _: &Closed, cx| tab.close_credits(cx));
        self.credits = Some((credits, closed));
        cx.notify();
    }

    pub(crate) fn close_credits(&mut self, cx: &mut Context<Self>) {
        self.credits = None;
        cx.notify();
    }

    /// Every field holds what is saved again, and what is kept outside the settings is read again.
    fn show_saved(&mut self, cx: &mut Context<Self>) {
        self.licence = Stood::now(&self.services);
        self.home.update(cx, Home::show_saved);
        self.following.update(cx, Following::show_saved);
        self.stores.update(cx, Stores::show_saved);
        self.alerts.update(cx, Alerts::show_saved);
        self.channels.update(cx, Channels::show_saved);
        self.system.update(cx, System::show_saved);
        cx.notify();
    }

    /// Why the settings in use aren't the user's own file.
    fn warning(&self) -> Option<String> {
        let problem = self.services.settings.load_problem()?;
        Some(problem.text(bounty_board_i18n::shared()))
    }

    fn warned(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let ink = theme::active(cx).ink(Role::Danger);
        let warning = div().text_color(ink).child(self.warning()?);
        Some(warning.located("settings-warning").into_any_element())
    }

    fn sections(&self, cx: &Context<Self>) -> [AnyElement; 10] {
        [
            self.home.clone().into_any_element(),
            self.following.clone().into_any_element(),
            self.stores.clone().into_any_element(),
            self.alerts.clone().into_any_element(),
            self.channels.clone().into_any_element(),
            licence::drawn(&self.licence, cx).into_any_element(),
            self.appearance.clone().into_any_element(),
            self.system.clone().into_any_element(),
            self.updates.clone().into_any_element(),
            about::drawn(self.version(cx), &self.services, cx).into_any_element(),
        ]
    }

    /// The version in use, which the updates are told against too.
    fn version<'a>(&self, cx: &'a Context<Self>) -> &'a str {
        self.updates.read(cx).running(cx)
    }

    fn settings(&self, cx: &Context<Self>) -> Div {
        // The bar's room is the page's margin.
        let spaced = |section| div().pr(px(12.0)).pb(px(GAP)).child(section);
        let sections = self.warned(cx).into_iter().chain(self.sections(cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(ScrollArea::new("settings", &self.scroll).children(sections.map(spaced)))
    }
}

impl Tab for SettingsTab {
    /// It is opened: what the user was typing is saved first, then every field shows what is saved.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.credits = None;
        finish_editing(cx);
        let tab = cx.weak_entity();
        cx.defer(move |cx| {
            if tab.update(cx, Self::show_saved).is_err() {
                tracing::debug!(target: crate::TARGET, "the settings are gone before they were shown");
            }
        });
    }

    /// Only opened anew, so a field in use is never replaced.
    fn refreshes_itself(&self) -> bool {
        false
    }

    fn save_into(&self, _: &mut ViewState) {}

    fn on_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> Taken {
        if self.credits.is_some() && key.key == "escape" {
            self.close_credits(cx);
            return Taken::Yes;
        }
        Taken::No
    }
}

impl Render for SettingsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.credits {
            Some((credits, _)) => div().size_full().child(credits.clone()),
            None => self.settings(cx),
        }
    }
}

#[cfg(feature = "test-driver")]
impl Inspect for SettingsTab {
    fn inspect(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let standing = self.licence.standing();
        serde_json::json!({
            "warning": self.warning(),
            "home": self.home.read(cx).told(window, cx),
            "keywords": self.following.read(cx).typed(window, cx),
            "favourites": self.stores.read(cx).told(),
            "refused": self.stores.read(cx).refused(cx),
            "typing_number": self.stores.read(cx).typing(window, cx),
            "channels": self.channels.read(cx).told(window, cx),
            "licence": [standing.headline, standing.offline.map(|(text, _)| text)],
            "language": self.appearance.read(cx).language(),
            "system": self.system.read(cx).told(),
            "updates": self.updates.read(cx).told(cx),
            "credits": self.credits.as_ref().map(|(credits, _)| credits.read(cx).told()),
        })
    }
}
