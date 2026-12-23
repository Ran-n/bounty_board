/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:39:47.715658
+ Revised: 	2026/12/23 17:52:39.131694
*/

//! The map from the keyboard. It is one stop of Tab, however many pins there are: the arrow keys move the ring from pin
//! to pin (or the map, when none is left that way), Enter or Space opens the one with the ring, and Escape gives the ring
//! back to the map. The zoom buttons and the credits are stops of their own, after it.

use crate::MapTab;
use bounty_board_map::{Ident, Pin, Way, next_place};
use gpui::{Context, KeyDownEvent, Window};

impl MapTab {
    /// The pins whose dot is on the map as it is shown, with where.
    fn pins_on_screen(&self) -> Vec<(Pin, (f64, f64))> {
        let (camera, size) = (self.camera(), self.stage.size);
        let placed = self.laid_pins().into_iter().map(|pin| {
            let at = camera.screen_of(size, pin.at);
            (pin, at)
        });
        placed
            .filter(|(_, (x, y))| (0.0..=size.width).contains(x) && (0.0..=size.height).contains(y))
            .collect()
    }

    /// The venue whose pin has the ring, while that pin is on the map: zooming may give it to a pin it shares.
    pub(crate) fn ringed(&self) -> Option<Ident> {
        let venue = self.ringed?;
        let pins = self.pins_on_screen();
        let pin = pins.iter().find(|(pin, _)| stands_for(pin, venue));
        pin.map(|(pin, _)| pin.lead().ident)
    }

    /// A key pressed while the map itself has the keyboard; one of its buttons' is theirs.
    pub(crate) fn key(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if !self.keyboard.is_focused(window) || modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "left" => self.step(Way::Left, cx),
            "right" => self.step(Way::Right, cx),
            "up" => self.step(Way::Up, cx),
            "down" => self.step(Way::Down, cx),
            "enter" | "space" => {
                let Some(venue) = self.ringed() else { return };
                let pins = self.pins_on_screen();
                if let Some((pin, _)) = pins.iter().find(|(pin, _)| stands_for(pin, venue)) {
                    self.tap(pin, cx);
                }
            }
            "escape" if self.ringed.is_some() => self.ringed = None,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The ring goes to the nearest pin `way` of the one that has it (of the middle of the map, when none has); with none
    /// left that way, the map moves.
    fn step(&mut self, way: Way, cx: &mut Context<Self>) {
        let size = self.stage.size;
        let pins = self.pins_on_screen();
        let places: Vec<_> = pins.iter().map(|(_, at)| *at).collect();
        let from = self
            .ringed
            .and_then(|venue| pins.iter().find(|(pin, _)| stands_for(pin, venue)))
            .map_or((size.width / 2.0, size.height / 2.0), |(_, at)| *at);
        match next_place(&places, from, way) {
            Some(at) => self.ringed = Some(pins[at].0.lead().ident),
            None => self.pan(way.pan((size.width, size.height)), cx),
        }
    }
}

fn stands_for(pin: &Pin, venue: Ident) -> bool {
    pin.members.iter().any(|entry| entry.ident == venue)
}
