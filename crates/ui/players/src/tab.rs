/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.165263
+ Revised: 	2026/12/20 15:43:35.966961
*/

//! The Players tab's state: the players as last read, one card each, and what is under way. What is done on a card is
//! in `roster`, `saving` (its fields), `alerts`, `account`, `token` and `rules`; how all of it is drawn in `view`.

use crate::{
    card::Card,
    reading::{Read, read},
    rules::RuleWork,
    services::Services,
};
use bounty_board_entries::{AutoEntryRule, TcgPlusAccount};
use bounty_board_players::{CountrySearch, country_search::countries};
use bounty_board_settings::ViewState;
use bounty_board_ui_shared::{
    Loader,
    background::Gate,
    controls::{CardList, Choice},
    messages::FailureNotice,
    tab::{Request, Tab},
};
use gpui::{AnyWindowHandle, Context, EventEmitter, ListState, Window};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::Arc,
};

/// The sign-in window, of which there is one at a time.
#[derive(Default)]
pub(crate) struct SignInWindow {
    /// The player it is open for.
    pub(crate) waiting: Option<i64>,
    /// It is being closed, which takes a moment.
    pub(crate) closing: bool,
}

/// The question whether to delete a player, on their card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) player: i64,
    /// The answer was yes.
    pub(crate) deleting: bool,
}

/// The countries to pick from, made once.
pub(crate) struct Countries {
    pub(crate) search: Rc<CountrySearch>,
    pub(crate) names: Vec<Choice>,
    /// With their dialling codes.
    pub(crate) codes: Vec<Choice>,
}

impl Countries {
    fn new() -> Self {
        let all = countries().iter();
        let names = all.map(|country| Choice::new(country.code, country.name).flag(country.code));
        let names: Vec<Choice> = names.collect();
        let codes = names.iter().zip(countries());
        let codes = codes.map(|(choice, country)| choice.clone().note(country.dial_code()));
        Self {
            search: Rc::default(),
            codes: codes.collect(),
            names,
        }
    }
}

/// The people you register for tournaments, one card each.
pub struct PlayersTab {
    pub(crate) services: Services,
    pub(crate) loader: Loader<Self, u64, Read>,
    /// Counts what this tab stored. A read asked for before the last of it may hold what was there before, and is made
    /// again rather than shown.
    pub(crate) stored: u64,
    pub(crate) window: AnyWindowHandle,
    /// Whether the players were shown: until then the tab says it is loading.
    pub(crate) loaded: bool,
    pub(crate) cards: Vec<Card>,
    pub(crate) accounts: BTreeMap<i64, TcgPlusAccount>,
    /// Each player's rules in their card's order.
    pub(crate) rules: Vec<AutoEntryRule>,
    pub(crate) stores: BTreeMap<i64, String>,
    pub(crate) vault: FailureNotice,
    pub(crate) adding: bool,
    pub(crate) asked: Option<Asked>,
    pub(crate) sign_in: SignInWindow,
    pub(crate) rules_busy: BTreeSet<RuleWork>,
    /// Players are written one at a time.
    pub(crate) writes: Gate,
    pub(crate) countries: Countries,
    pub(crate) list: ListState,
}

impl EventEmitter<Request> for PlayersTab {}

impl PlayersTab {
    /// The tab in `window`; it reads the players when it is first shown ([`Tab::refresh`]).
    pub fn new(services: Services, window: &mut Window, _: &mut Context<Self>) -> Self {
        let data = Arc::clone(&services.data);
        let load = move |asked| read(&*data, asked);
        Self {
            loader: Loader::new("the players", load, Self::show),
            services,
            stored: 0,
            window: window.window_handle(),
            loaded: false,
            cards: Vec::new(),
            accounts: BTreeMap::new(),
            rules: Vec::new(),
            stores: BTreeMap::new(),
            vault: FailureNotice::default(),
            adding: false,
            asked: None,
            sign_in: SignInWindow::default(),
            rules_busy: BTreeSet::new(),
            writes: Gate::new(1),
            countries: Countries::new(),
            list: CardList::state(0),
        }
    }

    /// The list has other cards: it is measured again, and stays where it was scrolled to.
    pub(crate) fn lay_out_again(&self) {
        let top = self.list.logical_scroll_top();
        self.list.reset(self.cards.len());
        self.list.scroll_to(top);
    }

    pub(crate) fn card(&self, player_id: i64) -> Option<&Card> {
        self.cards.iter().find(|card| card.id == player_id)
    }

    pub(crate) fn card_mut(&mut self, player_id: i64) -> Option<&mut Card> {
        self.cards.iter_mut().find(|card| card.id == player_id)
    }

    /// What the player goes by; `None` when they are gone.
    pub(crate) fn handle_of(&self, player_id: i64) -> Option<String> {
        self.card(player_id).map(|card| card.player.handle())
    }

    /// Something was stored: what is being read may be older.
    pub(crate) fn stored_something(&mut self) {
        self.stored += 1;
    }
}

impl Tab for PlayersTab {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loader.clone().request(self.stored, cx);
    }

    /// A field in use is never replaced.
    fn refreshes_itself(&self) -> bool {
        false
    }

    /// Nothing is remembered but what is stored: a token field or a question left open is not found open again.
    fn save_into(&self, _: &mut ViewState) {}
}
