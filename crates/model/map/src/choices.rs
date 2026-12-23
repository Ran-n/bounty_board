/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.560970
+ Revised: 	2026/12/21 03:55:25.226966
*/

//! What the Map tab shows and why (the state of the Python app's `MapView`): the type and region chips, the store
//! events chip, the venue in focus, the panel that is open, the list of a shared pin's venues, where the camera was
//! left and whether a click sets home. Each change is a fact; the words are made when drawn.

use crate::camera::Camera;
use crate::projection::Size;
use crate::shown::{Read, Shown};
use crate::store_places::{StorePlace, store_places};
use crate::venues::Ident;
use bounty_board_check::{RegionalFilter, filter_regionals, group_by_place};
use bounty_board_core::geo::Coordinates;
use bounty_board_core::option_filter::OptionFilter;
use bounty_board_settings::view_state::MapFilters;

/// The first framing of every pin: the pins it framed then and the camera that frames them now.
#[derive(Clone, Debug, PartialEq)]
pub struct Framing {
    pub points: Vec<Coordinates>,
    pub camera: Camera,
}

/// The tab's choices.
#[derive(Clone, Debug)]
pub struct MapChoices {
    pub types: OptionFilter,
    pub regions: OptionFilter,
    /// Store events on the map.
    pub stores: bool,
    /// The venue a Map button asked for, shown whatever the chips say.
    pub focus: Option<Ident>,
    /// The first tournament of the venue whose panel is open.
    pub selected: Option<i64>,
    /// The store whose panel is open.
    pub selected_store: Option<i64>,
    /// The venues of a shared pin zooming can't split, listed in the panel to pick one.
    pub chooser: Option<Vec<Ident>>,
    /// Where the camera was left or sent; `None` until it was moved (every pin is framed then).
    pub camera: Option<Camera>,
    /// The framing of every pin when the map was first shown with its data, kept until the camera is moved: chips
    /// and new data only change the pins, as Python's map keeps its first camera. Not saved: only a move is.
    pub framed: Option<Framing>,
    /// Move the camera to the venue in focus once it is read.
    pub move_pending: bool,
    /// The next click on the map sets home.
    pub picking: bool,
}

impl MapChoices {
    /// The choices as saved last time.
    pub fn from_saved(saved: &MapFilters) -> Self {
        let events = saved.shared_events.iter().map(|id| Ident::Event(*id));
        let stores = saved.shared_stores.iter().map(|id| Ident::Store(*id));
        let shared: Vec<Ident> = events.chain(stores).collect();
        Self {
            types: OptionFilter::new(saved.types.as_deref()),
            regions: OptionFilter::new(saved.regions.as_deref()),
            stores: saved.stores,
            focus: None,
            selected: saved.selected,
            selected_store: saved.selected_store,
            chooser: (!shared.is_empty()).then_some(shared),
            camera: Camera::saved(saved),
            framed: None,
            move_pending: false,
            picking: false,
        }
    }

    /// Where the camera looks: where it was left or sent, or else the first framing of every pin, or else (before
    /// the map was first shown with its data) `points` framed on a map of `size`.
    pub fn camera_now(&self, points: impl FnOnce() -> Vec<Coordinates>, size: Size) -> Camera {
        let framed = self.framed.as_ref().map(|framing| framing.camera);
        self.camera
            .or(framed)
            .unwrap_or_else(|| Camera::framing(&points(), size))
    }

    /// The map is shown with its data: unless the camera was moved or framed already, it frames `points` on a map
    /// of `size` and stays there.
    pub fn frame_once(&mut self, points: Vec<Coordinates>, size: Size) {
        if self.camera.is_none() && self.framed.is_none() {
            let camera = Camera::framing(&points, size);
            self.framed = Some(Framing { points, camera });
        }
    }

    /// The map is `size` big now: an unmoved camera frames the same pins as it first did on it, so they stay in
    /// sight; a camera that was moved stays.
    pub fn resized(&mut self, size: Size) {
        if self.camera.is_some() {
            return;
        }
        if let Some(framing) = &mut self.framed {
            framing.camera = Camera::framing(&framing.points, size);
        }
    }

    /// Writes what is remembered between runs (the open prizes and players' strips are the panels').
    pub fn save_into(&self, saved: &mut MapFilters) {
        saved.regions = self.regions.saved();
        saved.types = self.types.saved();
        saved.stores = self.stores;
        if let Some(camera) = &self.camera {
            camera.save_into(saved);
        }
        saved.selected = self.selected;
        saved.selected_store = self.selected_store;
        let chooser = self.chooser.as_deref().unwrap_or_default();
        let ids = |store: bool| -> Vec<i64> {
            let ids = chooser.iter().filter_map(|ident| match (ident, store) {
                (Ident::Event(id), false) | (Ident::Store(id), true) => Some(*id),
                _ => None,
            });
            ids.collect()
        };
        saved.shared_events = ids(false);
        saved.shared_stores = ids(true);
    }

    /// Whether the store events are to be read: the chip is on, or a store is in focus.
    pub fn stores_wanted(&self) -> bool {
        self.stores || matches!(self.focus, Some(Ident::Store(_)))
    }

    fn focus_store(&self) -> Option<i64> {
        match self.focus {
            Some(Ident::Store(id)) => Some(id),
            _ => None,
        }
    }

    /// Look at `venue` and open its panel, whatever the chips say, once it is read.
    pub fn focus_on(&mut self, venue: Ident) {
        self.focus = Some(venue);
        (self.selected, self.selected_store) = match venue {
            Ident::Event(id) => (Some(id), None),
            Ident::Store(id) => (None, Some(id)),
        };
        self.move_pending = true;
    }

    /// Open the panel of `venue`, or close the one open.
    pub fn select(&mut self, venue: Option<Ident>) {
        (self.selected, self.selected_store) = match venue {
            Some(Ident::Event(id)) => (Some(id), None),
            Some(Ident::Store(id)) => (None, Some(id)),
            None => (None, None),
        };
        self.chooser = None;
    }

    /// A chip changed: the focus no longer holds.
    pub fn filters_changed(&mut self) {
        self.focus = None;
    }

    /// What the chips and the focus leave on the map of `read`.
    pub fn shown(&self, read: &Read<'_>) -> Shown {
        let (types, regions) = (self.types.selected(), self.regions.selected());
        let mut upcoming = if types.is_empty() || regions.is_empty() {
            Vec::new()
        } else {
            let wanted = RegionalFilter {
                regions: regions.into_iter().map(str::to_owned).collect(),
                types: types.into_iter().map(str::to_owned).collect(),
                ..RegionalFilter::default()
            };
            filter_regionals(read.views, &wanted, read.today)
        };
        let focused = match self.focus {
            Some(Ident::Event(id)) => read.views.iter().find(|view| view.id == id),
            _ => None,
        };
        if let Some(view) = focused.filter(|view| !upcoming.contains(view)) {
            upcoming.push(view.clone());
        }
        let focus_store = self.focus_store();
        let stores = store_places(read.store_views.unwrap_or_default(), read.now, focus_store);
        let wanted =
            |place: &StorePlace| self.stores || Some(place[0].event.store_id) == focus_store;
        Shown {
            places: group_by_place(&upcoming),
            stores: stores.into_iter().filter(wanted).collect(),
            upcoming: upcoming.len(),
            stores_on: self.stores,
        }
    }

    /// Where the venue in focus is, when it is on the map.
    pub fn focus_point(&self, shown: &Shown) -> Option<Coordinates> {
        match self.focus? {
            Ident::Event(id) => shown.place_of(id)?[0].coordinates,
            Ident::Store(id) => shown.store(id)?[0].event.coordinates,
        }
    }

    /// Lets go of what is no longer on the map: a shared pin's list with fewer than two of its venues left, or else
    /// the panel of a store or tournament that is gone.
    pub fn settle(&mut self, shown: &Shown) {
        if let Some(chooser) = &self.chooser {
            if chooser.iter().filter(|ident| shown.has(**ident)).count() >= 2 {
                return;
            }
            self.chooser = None;
        }
        if self
            .selected_store
            .is_some_and(|id| shown.store(id).is_some())
        {
            return;
        }
        self.selected_store = None;
        self.selected = self.selected.filter(|id| shown.place_of(*id).is_some());
    }
}
