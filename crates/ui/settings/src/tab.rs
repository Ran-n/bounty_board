/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:33.642822
+ Revised: 	2026/12/22 20:18:05.761199
*/

//! The tab: its sections under each other, from where the user is and what they follow, over what alerts and how it
//! reaches them, to the app itself, its updates and who makes it.

use crate::{
    Services, UpdateActions,
    licences::Licences,
    sections::{
        about, alerts::Alerts, appearance::Appearance, channels::Channels, following::Following,
        home::Home, licence::Asking, stores::Stores, system::System, updates::Updates,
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
    ParentElement, Render, ScrollHandle, Styled, Window, div, px,
};

/// The room under each section.
const GAP: f32 = 14.0;
/// The sections of the Settings opened from the licence screen, by their place among all of them: Licence, Appearance,
/// System, Updates and About. Where the app is and what it follows wait with the tabs.
const ON_LICENCE_SCREEN: [usize; 5] = [5, 6, 7, 8, 9];

/// Which sections the tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    All,
    /// Opened from the licence screen.
    LicenceScreen,
}

pub struct SettingsTab {
    pub(crate) services: Services,
    pub(crate) home: Entity<Home>,
    pub(crate) following: Entity<Following>,
    pub(crate) stores: Entity<Stores>,
    pub(crate) alerts: Entity<Alerts>,
    pub(crate) channels: Entity<Channels>,
    /// Whether Check now of the licence is asking the server.
    pub(crate) asking: Asking,
    pub(crate) appearance: Entity<Appearance>,
    pub(crate) system: Entity<System>,
    pub(crate) updates: Entity<Updates>,
    /// About's "Read the licence" fold.
    pub(crate) licences: Entity<Licences>,
    pub(crate) scroll: ScrollHandle,
    scope: Scope,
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
        Self::made(services, (updates, Scope::All), window, cx)
    }

    /// The Settings opened from the licence screen: its licence, looks, the app on this PC, its updates and About.
    pub fn for_licence_screen(
        services: Services,
        updates: Entity<UpdateActions>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::made(services, (updates, Scope::LicenceScreen), window, cx)
    }

    fn made(
        services: Services,
        (updates, scope): (Entity<UpdateActions>, Scope),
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
            asking: Asking::Nothing,
            appearance: cx.new(|_| Appearance::new(of())),
            system: cx.new(|_| System::new(of())),
            updates: cx.new(|cx| Updates::new(of(), updates, cx)),
            licences: cx.new(|_| Licences::new(of())),
            scroll: ScrollHandle::new(),
            scope,
            services,
        }
    }

    /// The Updates section comes to the top, as far as the page goes; on the next frame when the tab isn't shown yet.
    pub fn reveal_updates(&mut self, cx: &mut Context<Self>) {
        let updates = match self.scope {
            Scope::All => Self::UPDATES,
            Scope::LicenceScreen => ON_LICENCE_SCREEN
                .iter()
                .position(|&at| at == Self::UPDATES)
                .unwrap_or_default(),
        };
        let updates = usize::from(self.warning().is_some()) + updates;
        self.scroll.scroll_to_top_of_item(updates);
        cx.notify();
    }

    /// Where Updates is among the sections.
    const UPDATES: usize = 8;

    /// Every field holds what is saved again, and what is kept outside the settings is read again.
    fn show_saved(&mut self, cx: &mut Context<Self>) {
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

    /// The sections shown, from the top down.
    fn sections(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let all = self.all_sections(cx).into_iter().enumerate();
        let shown =
            all.filter(|(at, _)| self.scope == Scope::All || ON_LICENCE_SCREEN.contains(at));
        shown.map(|(_, section)| section).collect()
    }

    fn all_sections(&self, cx: &Context<Self>) -> [AnyElement; 10] {
        [
            self.home.clone().into_any_element(),
            self.following.clone().into_any_element(),
            self.stores.clone().into_any_element(),
            self.alerts.clone().into_any_element(),
            self.channels.clone().into_any_element(),
            self.licence_section(cx).into_any_element(),
            self.appearance.clone().into_any_element(),
            self.system.clone().into_any_element(),
            self.updates.clone().into_any_element(),
            about::drawn(self.version(cx), (&self.services, &self.licences), cx).into_any_element(),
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

    fn on_key(&mut self, _: &Keystroke, _: &mut Context<Self>) -> Taken {
        Taken::No
    }
}

impl Render for SettingsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settings(cx)
    }
}

#[cfg(feature = "test-driver")]
impl Inspect for SettingsTab {
    fn inspect(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let stood = crate::sections::licence::Stood::now(&self.services);
        let standing = stood.standing();
        serde_json::json!({
            "warning": self.warning(),
            "home": self.home.read(cx).told(window, cx),
            "keywords": self.following.read(cx).typed(window, cx),
            "favourites": self.stores.read(cx).told(),
            "refused": self.stores.read(cx).refused(cx),
            "typing_number": self.stores.read(cx).typing(window, cx),
            "channels": self.channels.read(cx).told(window, cx),
            "licence": [standing.headline, standing.offline.map(|(text, _)| text)],
            "licence_asking": self.asking == Asking::Check,
            "licence_checkable": stood.checkable(),
            "language": self.appearance.read(cx).language(),
            "system": self.system.read(cx).told(),
            "updates": self.updates.read(cx).told(cx),
            "licences": self.licences.read(cx).told(),
            "on_licence_screen": self.scope == Scope::LicenceScreen,
        })
    }
}
