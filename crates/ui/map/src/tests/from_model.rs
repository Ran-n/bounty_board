/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 03:55:24.873524
+ Revised: 	2026/12/21 04:15:44.890534
*/

//! The tab over the model itself ([`crate::FromModel`], what the window plugs in), not over
//! [`super::made_up::FakeMap`]: the board reads the tournaments and the store events around home from the model's
//! in-memory stores (`model_world`), a point picked on the map is saved as home by the geocoding use case, the store
//! search is asked of the scheduler and a favourite is kept by the store watch.

use super::{
    made_up::World,
    model_world::{Uow, model, stocked},
    support::{Shown, read, resize, settle},
};
use crate::{FromModel, MapTab, Services};
use bounty_board_core::{geo::Coordinates, log_capture::logs_at};
use bounty_board_map::GUESS_VIEW;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::testing::home;
use gpui::{TestAppContext, VisualTestContext};
use std::sync::Arc;

/// The tab over the model of `uow`, read.
fn opened<'a>(
    world: &World,
    data: FromModel<Uow>,
    cx: &'a mut TestAppContext,
) -> (Shown, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = Services {
        data: Arc::new(data),
        ..world.services()
    };
    let (tab, cx) = cx.add_window_view(|window, cx| MapTab::new(services, window, cx));
    resize(&tab, GUESS_VIEW, cx);
    read(&tab, cx);
    (tab, cx)
}

#[gpui::test]
fn test_the_tab_reads_and_acts_on_the_model(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    world
        .settings
        .update(&mut |settings| settings.home = home())
        .expect("saved");
    let (data, scheduler) = model(&stocked(), &world);
    let (tab, cx) = opened(&world, data, cx);
    let located = tab.read_with(cx, |tab, _| tab.shown.places.len());
    assert_eq!(located, 1, "Porto's venue on the map");
    tab.update(cx, |tab, cx| tab.toggle_stores(cx));
    settle(&tab, cx);
    let near = tab.read_with(cx, |tab, _| {
        let stores = tab.store_views.clone().unwrap_or_default();
        stores
            .iter()
            .map(|view| view.distance_km.is_some())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        near,
        vec![true],
        "Dragon Cards, its distance from home worked out"
    );
    tab.update(cx, |tab, cx| tab.toggle_favourite(7, cx));
    settle(&tab, cx);
    assert_eq!(world.settings.current().stores.favourite_stores, vec![7]);
    let picked = Coordinates::new(41.0, -8.0);
    let ((), logged) = logs_at(tracing::Level::INFO, || {
        tab.update(cx, |tab, cx| tab.set_home(picked, cx));
    });
    let home = world.settings.current().home.clone();
    assert_eq!((home.latitude, home.longitude), (Some(41.0), Some(-8.0)));
    assert!(
        logged.contains("home location picked on the map"),
        "{logged}"
    );
    assert!(
        scheduler.checking_stores(),
        "the store events around the new home searched now"
    );
}
