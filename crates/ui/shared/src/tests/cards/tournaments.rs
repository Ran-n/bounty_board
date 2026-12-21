/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:36.727182
+ Revised: 	2026/12/21 04:18:34.206676
*/

//! A view that lists tournaments with the shared panels, as the Tournaments tab does: it saves which panels are open
//! when told and reads who is going again when asked.

use crate::{
    Located,
    cards::{date_block, event_card},
    controls::ScrollArea,
    style::{column, row},
    tournament::{
        GoingData, ImageOf, PanelServices, PanelsChange, TournamentPanels, countdown_badge,
        distance_badge, event_page_button, price_badge,
    },
};
use bounty_board_check::RegionalView;
use bounty_board_core::{
    money::{Money, TicketPrice},
    store::StoreError,
    testing::{regional, start},
};
use bounty_board_events::prizes::{PrizePicture, PrizeTier};
use bounty_board_players::{Going, Player, PlayerError};
use bounty_board_settings::Browsers;
use gpui::{
    AppContext, Context, Div, Entity, FontWeight, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Window, div, px,
};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
    time::Duration,
};

pub const CUP: i64 = 7;
pub const ANA: i64 = 3;

/// Who goes where, kept in memory; a write can be held or refused.
#[derive(Default)]
pub struct Register {
    pub going: Mutex<BTreeSet<(i64, i64)>>,
    /// Every write asked for.
    pub asked: Mutex<Vec<(i64, i64, Going)>>,
    pub hold: Mutex<Option<bounty_board_core::stop::StopSignal>>,
    pub broken: Mutex<bool>,
}

impl GoingData for Register {
    fn set_going(&self, regional_id: i64, player_id: i64, going: Going) -> Result<(), PlayerError> {
        let write = (regional_id, player_id, going);
        self.asked.lock().expect("the writes").push(write);
        let hold = self.hold.lock().expect("the hold").clone();
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(20));
        }
        if *self.broken.lock().expect("the switch") {
            let locked = StoreError::Failed("database is locked".to_owned());
            return Err(locked.into());
        }
        let mut all = self.going.lock().expect("who goes");
        match going {
            Going::Yes => all.insert((regional_id, player_id)),
            Going::No => all.remove(&(regional_id, player_id)),
        };
        Ok(())
    }
}

/// The saved players: Ana Lago with every detail, and Bo.
pub fn players() -> Vec<Player> {
    let ana = Player {
        id: Some(ANA),
        username: "ana_op".to_owned(),
        first_name: "Ana".to_owned(),
        last_name: "Lago".to_owned(),
        email: "ana@example.test".to_owned(),
        phone: "600 000 000".to_owned(),
        phone_country: "ES".to_owned(),
        ..Player::default()
    };
    let bo = Player {
        id: Some(4),
        first_name: "Bo".to_owned(),
        ..Player::default()
    };
    vec![ana, bo]
}

/// A tournament 55 days away with a prize table: the champion's playmat has its picture, and one picture is nobody's.
pub fn cup() -> RegionalView {
    RegionalView {
        id: CUP,
        regional: regional(),
        span: None,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: Some(842.0),
        price: Some(TicketPrice {
            money: Some(Money::new(6000, "EUR")),
            checked_at: start(),
        }),
        prizes: vec![
            PrizeTier::new("Top 8", &["Serialised leader card x1", "Booster box x1"]),
            PrizeTier::new("Champion", &["Promotion Playmat x1", "Trophy x1"]),
        ],
        prize_pictures: vec![
            PrizePicture::new(
                "Promotion Playmat",
                &[
                    "https://img.test/playmat.webp",
                    "https://img.test/back.webp",
                ],
            ),
            PrizePicture::new("Participation pack", &["https://img.test/pack.webp"]),
        ],
        tournament: "Regional".to_owned(),
        country: "ES".to_owned(),
        going: BTreeSet::new(),
    }
}

pub struct Tournaments {
    pub panels: Entity<TournamentPanels>,
    pub register: Arc<Register>,
    pub cup: RegionalView,
    pub players: Vec<Player>,
    browsers: Arc<Browsers>,
    /// What the panels told, in order.
    pub heard: Vec<PanelsChange>,
    scroll: ScrollHandle,
}

impl Tournaments {
    pub fn new(
        (prizes, players): (&[i64], &[i64]),
        browsers: &Arc<Browsers>,
        image: &ImageOf,
        cx: &mut Context<Self>,
    ) -> Self {
        let register = Arc::<Register>::default();
        let services = PanelServices {
            going: Arc::clone(&register) as _,
            image: Arc::clone(image),
            browsers: Arc::clone(browsers),
        };
        let open = (prizes.to_vec(), players.to_vec());
        let panels = TournamentPanels::new(services, open.0, open.1);
        let panels = cx.new(|_| panels.kept_until_read_again());
        cx.subscribe(&panels, |tab, _, change: &PanelsChange, cx| {
            tab.heard.push(*change);
            if *change == PanelsChange::Reread {
                tab.read_again(cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            panels,
            register,
            cup: cup(),
            players: self::players(),
            browsers: Arc::clone(browsers),
            heard: Vec::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// Reads who goes again and shows it, as a tab does.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        let going = self.register.going.lock().expect("who goes");
        let here = going.iter().filter(|(id, _)| *id == CUP);
        self.cup.going = here.map(|(_, player)| *player).collect();
        drop(going);
        self.panels.update(cx, |panels, _| panels.read_again());
    }

    fn card(&self, cx: &Context<Self>) -> Div {
        let parts = TournamentPanels::of(&self.panels, &self.cup);
        let badges = [
            price_badge("cup-price", self.cup.price.as_ref(), cx),
            countdown_badge("cup-days", Some(55), cx),
            distance_badge("cup-distance", self.cup.distance_km, cx),
        ];
        let buttons = row()
            .flex_wrap()
            .gap(px(6.0))
            .child(parts.prizes_button(cx))
            .child(parts.going_button(cx))
            .child(event_page_button(
                "cup-page",
                "https://example.test/cup",
                &self.browsers,
            ));
        let title = div()
            .font_weight(FontWeight::BOLD)
            .child(self.cup.regional.venue.clone());
        let body = column()
            .gap(px(6.0))
            .child(title)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(badges.into_iter().flatten()),
            )
            .children(parts.going_line(&self.players, cx))
            .child(buttons)
            .children(parts.prize_table(cx))
            .children(parts.player_strip(&self.players, cx));
        event_card(date_block("28", "11/26", cx), body, cx)
    }
}

impl Render for Tournaments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = self.card(cx).located("cup");
        let page = column().p(px(16.0)).child(card);
        column()
            .size_full()
            .child(ScrollArea::new("tournaments", &self.scroll).child(page))
    }
}
