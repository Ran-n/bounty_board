/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.266990
+ Revised: 	2026/12/22 12:14:01.728632
*/

//! Window state kept between runs, as part of the settings: each tab's filters, what is open, the map camera and
//! the window placement. Saved in `settings.json` under `view` ([`crate::Settings::view`]).

pub use crate::window_size::WindowSize;
use serde::{Deserialize, Serialize};

/// The "who's going" and "registered" filters' value for any saved player.
pub const GOING_ANYONE: &str = "*";
/// How the Events tab orders its pages.
pub const EVENT_ORDERS: [&str; 2] = ["soon", "published"];
/// How the Products tab orders its products.
pub const PRODUCT_ORDERS: [&str; 2] = ["coming_soon", "announced"];

/// The Regionals tab.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RegionalFilters {
    pub query: String,
    /// Region chips picked on the Regionals tab; `None` until first changed (then followed regions apply).
    pub regions: Option<Vec<String>>,
    pub show_past: bool,
    pub show_removed: bool,
    /// 0 = any distance.
    pub max_distance_km: i64,
    /// Tournament types picked; `None` = every type.
    pub types: Option<Vec<String>>,
    /// Who's going filter: empty = everything, [`GOING_ANYONE`] = any saved player, else one player's ID.
    pub going: String,
    /// IDs of the tournaments whose change history is open.
    pub expanded: Vec<i64>,
    /// IDs of the tournaments whose prizes are open.
    pub prizes_open: Vec<i64>,
    /// IDs of the tournaments whose saved players are open.
    pub players_open: Vec<i64>,
}

/// The Events tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventFilters {
    pub query: String,
    pub show_removed: bool,
    /// [`EVENT_ORDERS`]: "soon" (coming up soonest first, then on now, over and undated) or "published" (newest
    /// first seen first).
    pub order: String,
    /// Event levels picked (`bounty_board_core::events::EVENT_LEVELS`); `None` = every level.
    pub levels: Option<Vec<String>>,
}

impl Default for EventFilters {
    fn default() -> Self {
        Self {
            query: String::new(),
            show_removed: false,
            order: EVENT_ORDERS[0].to_owned(),
            levels: None,
        }
    }
}

/// The Stores tab.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreFilters {
    pub query: String,
    pub favourites_only: bool,
    pub show_past: bool,
    /// Store event types picked; `None` = every type.
    pub types: Option<Vec<String>>,
    /// TCG+ ID of the store whose page is open on the Stores tab; `None` = the event list.
    pub open_store: Option<i64>,
    /// Registered filter: empty = every event, [`GOING_ANYONE`] = any player signed in to TCG+, else one player's
    /// ID; only the events those players are entered in on TCG+ show.
    pub registered: String,
    /// TCG+ IDs of the store events whose details are open, on the Stores tab and the Map tab's store panel.
    pub open_details: Vec<i64>,
    /// Those of `open_details` whose second step ("More details") is open too.
    pub more_details: Vec<i64>,
    /// Radius picked on the Stores tab; `None` = the one in settings (`StoreEventSettings::radius_km`).
    pub radius_km: Option<i64>,
    /// TCG+ IDs of the store events whose change history is open on the Stores tab.
    pub history_open: Vec<i64>,
}

/// The Products tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProductFilters {
    pub query: String,
    /// Product categories picked; `None` = every category.
    pub categories: Option<Vec<String>>,
    /// Only products not out yet.
    pub upcoming_only: bool,
    /// [`PRODUCT_ORDERS`]: "coming_soon" (not out yet first, by release date) or "announced" (newest first).
    pub order: String,
    /// ID of the product whose page is open on the Products tab; `None` = the list.
    pub open_product: Option<i64>,
    /// Link of the picture shown big on the open product's page; empty = the first one.
    pub picked_picture: String,
}

impl Default for ProductFilters {
    fn default() -> Self {
        Self {
            query: String::new(),
            categories: None,
            upcoming_only: false,
            order: PRODUCT_ORDERS[0].to_owned(),
            open_product: None,
            picked_picture: String::new(),
        }
    }
}

/// The Map tab.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MapFilters {
    /// Region chips picked on the Map tab; `None` = every region.
    pub regions: Option<Vec<String>>,
    /// Tournament types picked on the Map tab; `None` = every type.
    pub types: Option<Vec<String>>,
    /// Store events shown on the Map tab.
    pub stores: bool,
    #[serde(with = "crate::python_floats::optional")]
    pub center_latitude: Option<f64>,
    #[serde(with = "crate::python_floats::optional")]
    pub center_longitude: Option<f64>,
    /// Where the camera was left; `None` until the map has been moved (then every pin is framed).
    #[serde(with = "crate::python_floats::optional")]
    pub zoom: Option<f64>,
    /// ID of the first tournament at the pin whose panel is open; `None` = no tournament panel.
    pub selected: Option<i64>,
    /// TCG+ ID of the store whose panel is open; `None` = no store panel.
    pub selected_store: Option<i64>,
    /// IDs of the tournaments whose prizes are open in the panel.
    pub prizes_open: Vec<i64>,
    /// IDs of the tournaments whose saved players are open in the panel.
    pub players_open: Vec<i64>,
    /// Tournament IDs listed in the panel for a shared pin zooming can't split.
    pub shared_events: Vec<i64>,
    /// Store IDs listed in the panel for a shared pin; both lists empty = no list.
    pub shared_stores: Vec<i64>,
}

/// The Alerts tab.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertsState {
    /// IDs of the notifications expanded on the Alerts tab.
    pub open: Vec<i64>,
}

/// Where the window was and how big: the whole window, its frame included, in pixels of its screen's own scale (what
/// Windows' `GetWindowRect` says, divided by that scale), as the 0.x app's Flutter window saved it. Its normal place:
/// a maximized window keeps the one it goes back to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPlacement {
    pub width: WindowSize,
    pub height: WindowSize,
    #[serde(with = "crate::python_floats::optional")]
    pub left: Option<f64>,
    /// `None` until the window has been moved: the OS places it.
    #[serde(with = "crate::python_floats::optional")]
    pub top: Option<f64>,
    pub maximized: bool,
}

impl Default for WindowPlacement {
    fn default() -> Self {
        Self {
            width: WindowSize::whole(1180),
            height: WindowSize::whole(820),
            left: None,
            top: None,
            maximized: false,
        }
    }
}

/// The window state as a whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewState {
    pub tab: String,
    pub regionals: RegionalFilters,
    pub events: EventFilters,
    pub stores: StoreFilters,
    pub products: ProductFilters,
    pub map: MapFilters,
    pub alerts: AlertsState,
    pub window: WindowPlacement,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            tab: "regionals".to_owned(),
            regionals: RegionalFilters::default(),
            events: EventFilters::default(),
            stores: StoreFilters::default(),
            products: ProductFilters::default(),
            map: MapFilters::default(),
            alerts: AlertsState::default(),
            window: WindowPlacement::default(),
        }
    }
}
