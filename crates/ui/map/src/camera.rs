/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.122102
+ Revised: 	2026/12/23 15:00:27.389372
*/

//! Moving the tab's camera: where it looks now, framing every pin, a focus, the zoom buttons, a drag and the wheel;
//! and asking for the tiles each new view needs.

use crate::MapTab;
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{
    Camera, FOCUS_ZOOM, PixelBox, PlacedTile, Shade, Size, ZOOM_STEP, tiles_in_view, view_box,
};
use bounty_board_ui_shared::theme;
use gpui::{App, Context, Window};

/// The tiles' shade in the palette in use.
pub(crate) fn shade(cx: &App) -> Shade {
    if theme::active(cx).dark {
        Shade::Dark
    } else {
        Shade::Light
    }
}

impl MapTab {
    /// Where the camera looks: where it was left or sent, or else at every pin as first framed (chips and new data
    /// leave it there).
    pub(crate) fn camera(&self) -> Camera {
        self.choices
            .camera_now(|| self.all_points(), self.stage.size)
    }

    /// The map is shown with its data: an unmoved camera frames every pin now and stays there.
    pub(crate) fn frame_once(&mut self) {
        let points = self.all_points();
        self.choices.frame_once(points, self.stage.size);
    }

    /// What the camera shows, in pixels of its zoom: labels stay inside it.
    pub(crate) fn view(&self) -> PixelBox {
        let camera = self.camera();
        view_box(camera.centre, camera.zoom, self.stage.size)
    }

    /// Every pin on the map, home included.
    pub(crate) fn all_points(&self) -> Vec<Coordinates> {
        let places = self
            .shown
            .places
            .iter()
            .filter_map(|place| place[0].coordinates);
        let stores = self
            .shown
            .stores
            .iter()
            .filter_map(|place| place[0].event.coordinates);
        places.chain(stores).chain(self.home()).collect()
    }

    /// Sends the camera to `camera`; it is remembered from now on.
    pub(crate) fn move_to(&mut self, camera: Camera, cx: &mut Context<Self>) {
        self.choices.camera = Some(camera);
        cx.notify();
    }

    /// Looks closely at `point`, as a focus does.
    pub(crate) fn look_at(&mut self, point: Coordinates, cx: &mut Context<Self>) {
        self.move_to(Camera::new(point, FOCUS_ZOOM), cx);
    }

    /// A zoom button: a level closer (`steps` 1) or farther (-1).
    pub(crate) fn zoom_by(&mut self, steps: f64, cx: &mut Context<Self>) {
        let camera = self.camera().zoomed(steps * ZOOM_STEP);
        self.move_to(camera, cx);
    }

    /// "Show every pin": the focus no longer holds, and the camera frames every pin.
    pub(crate) fn fit_all(&mut self, cx: &mut Context<Self>) {
        self.choices.filters_changed();
        self.choices.move_pending = false;
        self.lay_out(cx);
        let camera = Camera::framing(&self.all_points(), self.stage.size);
        self.move_to(camera, cx);
    }

    /// The map was dragged by (`dx`, `dy`) pixels.
    pub(crate) fn pan(&mut self, (dx, dy): (f64, f64), cx: &mut Context<Self>) {
        let camera = self.camera().panned(dx, dy);
        self.move_to(camera, cx);
    }

    /// The wheel turned by `by` zoom levels with the pointer at `at`, from the map's top left corner.
    pub(crate) fn wheel(&mut self, by: f64, at: (f64, f64), cx: &mut Context<Self>) {
        let camera = self.camera().zoomed_at(by, self.stage.size, at);
        self.move_to(camera, cx);
    }

    /// The map is drawn `size` big now (a size of nothing, before it is laid out, is no news): an unmoved camera frames
    /// the pins it first framed on it.
    pub(crate) fn resized(&mut self, size: Size, cx: &mut Context<Self>) {
        if size.width > 0.0 && size.height > 0.0 && size != self.stage.size {
            self.stage.size = size;
            self.choices.resized(size);
            cx.notify();
        }
    }

    /// The tiles of what the camera shows, in the palette's shade.
    pub(crate) fn tiles_in_view(&self, cx: &App) -> Vec<PlacedTile> {
        tiles_in_view(&self.camera(), self.stage.size, shade(cx))
    }

    /// Reads the tiles the view needs that aren't there yet, in the palette's shade (a new palette tries the failed
    /// ones again).
    pub(crate) fn ask_tiles(&mut self, cx: &mut Context<Self>) {
        self.tiles.palette_is(*theme::active(cx));
        let keys = self.tiles_in_view(cx);
        self.tiles
            .ask(keys.into_iter().map(|tile| tile.key).collect(), cx);
    }

    /// Asks for the tiles of what is drawn now, after the frame: drawing itself changes nothing.
    pub(crate) fn tiles_after_frame(&self, window: &mut Window, cx: &mut Context<Self>) {
        let keys: Vec<_> = self.tiles_in_view(cx).iter().map(|tile| tile.key).collect();
        if self.tiles.lacks(keys.iter().copied())
            || self.tiles.sees_others(keys)
            || self.tiles.palette_changed(*theme::active(cx))
        {
            cx.defer_in(window, |tab, _, cx| tab.ask_tiles(cx));
        }
    }
}
