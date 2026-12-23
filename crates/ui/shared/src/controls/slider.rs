/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.374730
+ Revised: 	2026/12/23 15:00:28.863108
*/

//! A number picked by dragging, or with the arrow keys.

use super::{Availability, Picked, Place, focus_of, part, ring};
use crate::{
    Located,
    style::{CONTROL, DIMMED},
    theme::{self, Palette},
};
use gpui::{
    App, DispatchPhase, Div, ElementId, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderOnce, SharedString,
    Stateful, Styled, Window, canvas, div, px, relative,
};
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

const TRACK: f32 = 4.0;
const KNOB: f32 = 16.0;

#[derive(IntoElement)]
pub struct Slider {
    id: SharedString,
    value: f64,
    low: f64,
    high: f64,
    step: f64,
    availability: Availability,
    on_change: Option<Picked<f64>>,
    on_release: Option<Picked<f64>>,
}

impl Slider {
    /// A slider over `range` in steps of 1.
    pub fn new(id: impl Into<SharedString>, value: f64, range: RangeInclusive<f64>) -> Self {
        let (low, high) = range.into_inner();
        Self {
            id: id.into(),
            value,
            low,
            high,
            step: 1.0,
            availability: Availability::Enabled,
            on_change: None,
            on_release: None,
        }
    }

    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    /// Each value it passes while it is dragged.
    #[must_use]
    pub fn on_change(mut self, act: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(act));
        self
    }

    /// The value it is left at: the one to save.
    #[must_use]
    pub fn on_release(mut self, act: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_release = Some(Rc::new(act));
        self
    }

    fn scale(&self) -> Scale {
        Scale {
            low: self.low,
            high: self.high,
            step: self.step,
        }
    }

    fn track(&self, palette: &Palette) -> Div {
        let part = self.scale().part(self.value);
        let ink = match self.availability {
            Availability::Enabled => palette.primary.into(),
            Availability::Disabled => Hsla::from(palette.fg).opacity(DIMMED),
        };
        let line = || div().absolute().h(px(TRACK)).rounded(px(TRACK / 2.0));
        let middle = px((CONTROL - TRACK) / 2.0);
        // The knob's middle goes from end to end of the track, which leaves room for half of it on each side.
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(KNOB / 2.0))
            .right(px(KNOB / 2.0))
            .child(line().top(middle).w_full().bg(palette.surface_high))
            .child(line().top(middle).w(relative(part)).bg(ink))
            .child(
                div()
                    .absolute()
                    .top(px((CONTROL - KNOB) / 2.0))
                    .left(relative(part))
                    .ml(px(-KNOB / 2.0))
                    .size(px(KNOB))
                    .rounded(px(KNOB / 2.0))
                    .bg(palette.bg)
                    .child(div().size_full().rounded(px(KNOB / 2.0)).bg(ink)),
            )
    }

    /// Takes the pointer and the arrow keys.
    fn moves(
        self,
        control: Stateful<Div>,
        place: &Place,
        dragged: &Rc<Cell<Option<f64>>>,
    ) -> Stateful<Div> {
        let (scale, value) = (self.scale(), self.value);
        let (change, release) = (self.on_change, self.on_release);
        let keys = {
            let (change, release) = (change.clone(), release.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if let Some(to) = scale.keyed(value, &event.keystroke.key) {
                    cx.stop_propagation();
                    tell(change.as_ref(), to, window, cx);
                    tell(release.as_ref(), to, window, cx);
                }
            }
        };
        let press = {
            let (place, dragged, change) = (place.clone(), Rc::clone(dragged), change.clone());
            move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
                let to = scale.under(event.position.x, &place);
                dragged.set(Some(to));
                tell(change.as_ref(), to, window, cx);
            }
        };
        let (place, dragged) = (place.clone(), Rc::clone(dragged));
        let follow = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                follows(
                    &Drag {
                        scale,
                        place,
                        dragged,
                        change,
                        release,
                    },
                    window,
                )
            },
        );
        control
            .on_key_down(keys)
            .on_mouse_down(MouseButton::Left, press)
            .child(follow.absolute().inset_0())
    }
}

fn tell(act: Option<&Picked<f64>>, value: f64, window: &mut Window, cx: &mut App) {
    if let Some(act) = act {
        act(&value, window, cx);
    }
}

/// A drag under way: wherever the pointer goes, it moves the knob until the button is let go.
struct Drag {
    scale: Scale,
    place: Place,
    dragged: Rc<Cell<Option<f64>>>,
    change: Option<Picked<f64>>,
    release: Option<Picked<f64>>,
}

fn follows(drag: &Drag, window: &mut Window) {
    let (dragged, place, scale) = (Rc::clone(&drag.dragged), drag.place.clone(), drag.scale);
    let (change, let_go) = (drag.change.clone(), drag.release.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let Some(last) = dragged.get().filter(|_| phase == DispatchPhase::Capture) else {
            return;
        };
        if !event.dragging() {
            dragged.set(None); // let go outside the window, where nobody said so
            tell(let_go.as_ref(), last, window, cx);
            return;
        }
        let to = scale.under(event.position.x, &place);
        if (to - last).abs() > f64::EPSILON {
            dragged.set(Some(to));
            tell(change.as_ref(), to, window, cx);
        }
    });
    let (dragged, release) = (Rc::clone(&drag.dragged), drag.release.clone());
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && let Some(value) = dragged.take()
        {
            tell(release.as_ref(), value, window, cx);
        }
    });
}

/// From a place on the track to a value and back.
#[derive(Clone, Copy)]
struct Scale {
    low: f64,
    high: f64,
    step: f64,
}

impl Scale {
    /// How far along the track `value` is, from 0 to 1.
    fn part(self, value: f64) -> f32 {
        let part = (value - self.low) / (self.high - self.low);
        if part.is_finite() {
            part.clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    /// The step nearest to `part` of the track.
    fn at(self, part: f64) -> f64 {
        let steps = (part.clamp(0.0, 1.0) * (self.high - self.low) / self.step).round();
        (self.low + steps * self.step).clamp(self.low, self.high)
    }

    /// The value under the pointer at `x`, for a slider drawn at `place`.
    fn under(self, x: Pixels, place: &Place) -> f64 {
        let drawn = place.get();
        let from = drawn.left() + px(KNOB / 2.0);
        let long = drawn.size.width - px(KNOB);
        self.at(if long > px(0.) {
            f64::from((x - from) / long)
        } else {
            0.0
        })
    }

    /// Where `key` takes `value`.
    fn keyed(self, value: f64, key: &str) -> Option<f64> {
        let to = match key {
            "left" | "down" => value - self.step,
            "right" | "up" => value + self.step,
            "home" => self.low,
            "end" => self.high,
            _ => return None,
        };
        Some(to.clamp(self.low, self.high))
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let id = self.id.clone();
        let base = div()
            .id(ElementId::Name(id.clone()))
            .relative()
            .w_full()
            .h(px(CONTROL));
        let base = base.child(self.track(palette));
        if !self.availability.is_enabled() {
            return base.located(id).into_any_element();
        }
        let key = part(&id, "drag");
        let dragged = window.use_keyed_state(key, cx, |_, _| Rc::new(Cell::new(None)));
        let dragged = dragged.read(cx).clone();
        let focus = focus_of(&id, window, cx);
        let place = Place::default();
        let control = place
            .answers(base)
            .track_focus(&focus)
            .tab_index(0)
            .cursor_pointer()
            .child(place.tracker())
            .children(ring(&focus, crate::style::ROUND, window, cx));
        self.moves(control, &place, &dragged)
            .located(id)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;

    const KM: Scale = Scale {
        low: 10.0,
        high: 200.0,
        step: 10.0,
    };

    #[test]
    fn unit_a_place_on_the_track_is_the_nearest_step() {
        assert_eq!((KM.at(0.0), KM.at(0.5), KM.at(2.0)), (10.0, 110.0, 200.0));
        assert_eq!(
            (KM.part(10.0), KM.part(200.0), KM.part(900.0)),
            (0.0, 1.0, 1.0)
        );
        let nothing = Scale { high: 10.0, ..KM };
        assert_eq!(nothing.part(10.0), 0.0);
    }

    #[test]
    fn unit_the_arrow_keys_go_a_step_and_stop_at_the_ends() {
        assert_eq!(KM.keyed(50.0, "right"), Some(60.0));
        assert_eq!(KM.keyed(10.0, "left"), Some(10.0));
        assert_eq!(
            (KM.keyed(50.0, "home"), KM.keyed(50.0, "end")),
            (Some(10.0), Some(200.0))
        );
        assert_eq!(KM.keyed(50.0, "a"), None);
    }
}
