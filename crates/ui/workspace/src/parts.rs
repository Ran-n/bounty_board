/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:38.864742
+ Revised: 	2026/12/22 18:30:44.797862
*/

//! What is plugged into the window: the tabs, and what the window asks of two of them. The shell knows them only by
//! these traits, so it is built and tested on made-up ones.

use crate::workspace::Workspace;
use bounty_board_settings::ViewState;
#[cfg(feature = "test-driver")]
use bounty_board_ui_shared::driver::Inspect;
use bounty_board_ui_shared::tab::{MapTarget, Tab, TabId, Taken};
use gpui::{
    AnyView, App, AppContext, Context, Entity, Focusable, Keystroke, Render, SharedString,
    Subscription, Window,
};
use std::rc::Rc;

/// Everything the window holds beside its own frame.
pub struct Parts {
    /// In the rail's order; the first is opened when the saved one is no more.
    pub tabs: Vec<Box<dyn AnyTab>>,
    pub map: Rc<dyn MapDoor>,
    pub updates: Rc<dyn UpdateNotice>,
}

/// What the window asks of the Map tab, before it opens it.
pub trait MapDoor {
    /// Look at `target`, which has coordinates.
    fn focus(&self, target: &MapTarget, cx: &mut App);

    /// The next click on the map sets the home.
    fn pick_home(&self, cx: &mut App);
}

/// What the header says of a new version, and what the Settings tab's Updates section does about it.
pub trait UpdateNotice {
    /// What the header offers now, if anything.
    fn offer(&self, cx: &App) -> Option<Offer>;

    /// The notice was clicked: install, or restart to update, when the app can.
    fn act(&self, cx: &mut App) -> Acted;

    /// Cancel beside the notice was clicked: the download under way stops.
    fn cancel(&self, cx: &mut App);

    /// The Settings tab is about to open at its Updates section.
    fn reveal(&self, cx: &mut App);
}

/// The header's notice of a new version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub label: SharedString,
    pub progress: Progress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// A click does something.
    Waiting,
    /// It is being downloaded: the notice only tells how far, and Cancel beside it stops it.
    Downloading,
    /// The new version is being put in place: nothing to click.
    UnderWay,
}

/// Whether a click on the notice could do what it offers; if not, the Updates section says why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acted {
    Yes,
    No,
}

/// One tab, whatever its type.
pub trait AnyTab {
    fn id(&self) -> TabId;
    fn view(&self) -> AnyView;
    fn refresh(&self, cx: &mut App);
    fn refreshes_itself(&self, cx: &App) -> bool;
    fn save_into(&self, view: &mut ViewState, cx: &App);
    fn on_key(&self, key: &Keystroke, cx: &mut App) -> Taken;
    /// Have `workspace` act on what the tab asks for.
    fn heard_by(&self, window: &mut Window, workspace: &mut Context<Workspace>) -> Subscription;
    /// What the tab says of itself, for the UI tests.
    #[cfg(feature = "test-driver")]
    fn told(&self, window: &Window, cx: &App) -> serde_json::Value;
}

/// What the window needs of a tab: in the tests' build it also says what it shows.
#[cfg(feature = "test-driver")]
pub trait ShellTab: Tab + Inspect {}
#[cfg(feature = "test-driver")]
impl<T: Tab + Inspect> ShellTab for T {}
#[cfg(not(feature = "test-driver"))]
pub trait ShellTab: Tab {}
#[cfg(not(feature = "test-driver"))]
impl<T: Tab> ShellTab for T {}

/// `view` as the tab `id` of the window.
pub fn tab<T: ShellTab>(id: TabId, view: Entity<T>) -> Box<dyn AnyTab> {
    Box::new(Plugged { id, view })
}

struct Plugged<T> {
    id: TabId,
    view: Entity<T>,
}

impl<T: ShellTab> AnyTab for Plugged<T> {
    fn id(&self) -> TabId {
        self.id
    }

    fn view(&self) -> AnyView {
        self.view.clone().into()
    }

    fn refresh(&self, cx: &mut App) {
        self.view.update(cx, |tab, cx| tab.refresh(cx));
    }

    fn refreshes_itself(&self, cx: &App) -> bool {
        self.view.read(cx).refreshes_itself()
    }

    fn save_into(&self, view: &mut ViewState, cx: &App) {
        self.view.read(cx).save_into(view);
    }

    fn on_key(&self, key: &Keystroke, cx: &mut App) -> Taken {
        self.view.update(cx, |tab, cx| tab.on_key(key, cx))
    }

    fn heard_by(&self, window: &mut Window, workspace: &mut Context<Workspace>) -> Subscription {
        workspace.subscribe_in(&self.view, window, |workspace, _, asked, _, cx| {
            workspace.act_on(asked, cx);
        })
    }

    #[cfg(feature = "test-driver")]
    fn told(&self, window: &Window, cx: &App) -> serde_json::Value {
        self.view.read(cx).inspect(window, cx)
    }
}

/// Makes the tabs, the first time they may be used.
pub type MakeParts = Rc<dyn Fn(&mut Window, &mut App) -> Parts>;
/// Makes what is shown instead of the tabs while the app isn't licensed.
pub type MakeLock = Rc<dyn Fn(&mut Window, &mut App) -> Box<dyn AnyLock>>;
/// Runs once as the window opens, licensed or not, before anything in it is made.
pub type OnOpen = Rc<dyn Fn(&mut Window, &mut App)>;

/// The licence screen, whatever its type, and what stays reachable above it.
pub trait AnyLock {
    fn view(&self) -> AnyView;
    /// What is offered of a new version above the licence screen: the app must be able to update while locked.
    fn notice(&self) -> Option<Rc<dyn UpdateNotice>> {
        None
    }
    /// Settings, opened from the licence screen and left again for it.
    fn settings(&self) -> Option<&dyn AnyTab> {
        None
    }
    /// The keyboard goes to the screen's own field (the licence key): it is shown again.
    fn focus(&self, window: &mut Window, cx: &mut App);
    /// What the screen says of itself, for the UI tests.
    #[cfg(feature = "test-driver")]
    fn told(&self, window: &Window, cx: &App) -> serde_json::Value;
}

/// What the window needs of the licence screen, the field the keyboard goes to included: in the tests' build it also
/// says what it shows.
#[cfg(feature = "test-driver")]
pub trait LockScreen: Render + Focusable + Inspect {}
#[cfg(feature = "test-driver")]
impl<T: Render + Focusable + Inspect> LockScreen for T {}
#[cfg(not(feature = "test-driver"))]
pub trait LockScreen: Render + Focusable {}
#[cfg(not(feature = "test-driver"))]
impl<T: Render + Focusable> LockScreen for T {}

/// `view` as the window's licence screen, with nothing above it.
pub fn lock<T: LockScreen>(view: Entity<T>) -> Box<dyn AnyLock> {
    Box::new(Locked(view, None))
}

/// What stays reachable from the licence screen.
pub struct LockDoors {
    /// The header's notice of a new version, the one the tabs' header shows once licensed.
    pub notice: Rc<dyn UpdateNotice>,
    /// The Settings tab, or the part of it that may be used while locked; the notice reveals its Updates section.
    pub settings: Box<dyn AnyTab>,
}

/// `view` as the window's licence screen, the notice of a new version and a Settings button above it.
pub fn lock_with<T: LockScreen>(view: Entity<T>, doors: LockDoors) -> Box<dyn AnyLock> {
    Box::new(Locked(view, Some(doors)))
}

struct Locked<T>(Entity<T>, Option<LockDoors>);

impl<T: LockScreen> AnyLock for Locked<T> {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn notice(&self) -> Option<Rc<dyn UpdateNotice>> {
        self.1.as_ref().map(|doors| Rc::clone(&doors.notice))
    }

    fn settings(&self) -> Option<&dyn AnyTab> {
        self.1.as_ref().map(|doors| doors.settings.as_ref())
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        let field = self.0.read(cx).focus_handle(cx);
        window.focus(&field);
    }

    #[cfg(feature = "test-driver")]
    fn told(&self, window: &Window, cx: &App) -> serde_json::Value {
        self.0.read(cx).inspect(window, cx)
    }
}

/// Stand-ins for what the batches after U0 build: a tab that shows its icon alone, a map that can't be asked, no new
/// version and no licence screen.
pub mod empty {
    use super::{
        Acted, AnyTab, App, AppContext, MakeLock, MakeParts, MapDoor, MapTarget, Offer, OnOpen,
        Parts, Rc, Tab, TabId, UpdateNotice, ViewState, lock, tab,
    };
    use crate::rail::icon_of;
    #[cfg(feature = "test-driver")]
    use bounty_board_ui_shared::driver::Inspect;
    use bounty_board_ui_shared::{Icon, Located, icon, style::column, tab::Request, theme};
    use gpui::{
        Context, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement, Render, Styled,
        Window,
    };

    /// A place nothing is built in yet.
    pub struct Empty(Icon, FocusHandle);

    impl Empty {
        fn new(icon: Icon, cx: &mut App) -> Self {
            Self(icon, cx.focus_handle())
        }
    }

    impl Focusable for Empty {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.1.clone()
        }
    }

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let dim = theme::active(cx).outline;
            column()
                .size_full()
                .items_center()
                .justify_center()
                .child(icon(self.0, 64.0, dim).located("nothing-yet"))
        }
    }

    impl EventEmitter<Request> for Empty {}

    impl Tab for Empty {
        fn refresh(&mut self, _: &mut Context<Self>) {}

        fn save_into(&self, _: &mut ViewState) {}
    }

    #[cfg(feature = "test-driver")]
    impl Inspect for Empty {
        fn inspect(&self, _: &Window, _: &App) -> serde_json::Value {
            serde_json::json!("nothing yet")
        }
    }

    struct Nowhere;

    impl MapDoor for Nowhere {
        fn focus(&self, target: &MapTarget, _: &mut App) {
            tracing::warn!(target: "bounty_board::window", "no map to show {target:?} on");
        }

        fn pick_home(&self, _: &mut App) {
            tracing::warn!(target: "bounty_board::window", "no map to pick the home on");
        }
    }

    impl UpdateNotice for Nowhere {
        fn offer(&self, _: &App) -> Option<Offer> {
            None
        }

        fn act(&self, _: &mut App) -> Acted {
            Acted::No
        }

        fn cancel(&self, _: &mut App) {}

        fn reveal(&self, _: &mut App) {}
    }

    /// An empty tab.
    pub fn tab_of(id: TabId, cx: &mut App) -> Box<dyn AnyTab> {
        tab(id, cx.new(|cx| Empty::new(icon_of(id), cx)))
    }

    /// Every tab, empty.
    pub fn make_parts() -> MakeParts {
        Rc::new(|_, cx| Parts {
            tabs: TabId::ALL.map(|id| tab_of(id, cx)).into(),
            map: map(),
            updates: Rc::new(Nowhere),
        })
    }

    /// A map that can't be asked.
    pub fn map() -> Rc<dyn MapDoor> {
        Rc::new(Nowhere)
    }

    /// Nothing to do as the window opens.
    pub fn on_open() -> OnOpen {
        Rc::new(|_, _| {})
    }

    /// A lock without a way to open it.
    pub fn make_lock() -> MakeLock {
        Rc::new(|_, cx| lock(cx.new(|cx| Empty::new(Icon::Key, cx))))
    }
}
