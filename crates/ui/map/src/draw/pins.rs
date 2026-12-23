/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.181329
+ Revised: 	2026/12/23 18:00:02.547257
*/

//! The pins (the Python app's `map_dots.venue_pin`): a round dot on the venue, filled with how soon its events are and
//! carrying a cup or a shop, and its one-line label beside it where there is room; and home, a house in a ring.

use crate::{MapTab, TARGET, draw::stage::shadow, stage::told};
use bounty_board_core::clock::local_date;
use bounty_board_i18n::t_with;
use bounty_board_map::{
    Fill, Glyph, Ident, LabelBox, Pin, PinBox, PinLayout, PinRole, Selection, Side, Size,
    dots::OUTLINE, entries, lay_out, pin_box, pins::HOME_SIZE,
};
use bounty_board_map::{Marks, dots::LABEL_SIZE};
use bounty_board_ui_shared::{
    Color, Icon, Located, Palette, Role,
    controls::{ring, tip},
    icon, theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Stateful, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use std::rc::Rc;

/// How much of the map a label's fill lets through.
const LABEL_FILL: f32 = 0.92;
/// The house in the home pin.
const HOUSE: f32 = 16.0;

/// The name the UI tests find a pin by: its first venue's.
pub(crate) fn pin_name(venue: Ident) -> String {
    match venue {
        Ident::Event(id) => format!("pin-event-{id}"),
        Ident::Store(id) => format!("pin-store-{id}"),
    }
}

/// What a pin is filled with, as the UI tests read it.
#[cfg(feature = "test-driver")]
pub(crate) fn fill_name(fill: Fill) -> &'static str {
    match fill {
        Fill::Selected => "selected",
        Fill::Role(PinRole::Accent) => "accent",
        Fill::Role(PinRole::Soon) => "soon",
        Fill::Role(PinRole::Removed) => "removed",
        Fill::Role(PinRole::Info) => "info",
    }
}

/// The colour of a pin's fill.
pub(crate) fn fill_of(fill: Fill, palette: &Palette) -> Color {
    match fill {
        Fill::Selected => palette.fg,
        Fill::Role(role) => palette.role(match role {
            PinRole::Accent => Role::Accent,
            PinRole::Soon => Role::Soon,
            PinRole::Removed => Role::Removed,
            PinRole::Info => Role::Info,
        }),
    }
}

impl MapTab {
    /// The pins of the camera's zoom, least important first.
    pub(crate) fn laid_pins(&self) -> Vec<Pin> {
        let settings = self.services.settings.current();
        let marks = Marks {
            today: local_date(self.services.clock.now()),
            remind_days: settings.remind_days_before,
            selected: self.choices.selected,
            selected_store: self.choices.selected_store,
        };
        let venues =
            entries(&self.shown.places, &self.shown.stores, &marks).unwrap_or_else(|bug| {
                tracing::error!(target: TARGET, "the map can't show its venues: {bug}");
                Vec::new()
            });
        let layout = PinLayout {
            zoom: self.camera().zoom,
            view: Some(self.view()),
            home: self.home(),
        };
        lay_out(&venues, &layout)
    }

    /// The pins in sight, drawn where they stand.
    pub(crate) fn pins(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ringed = self.ringed();
        let (camera, size) = (self.camera(), self.stage.size);
        let pins = self.laid_pins().into_iter().filter_map(|pin| {
            let at = camera.screen_of(size, pin.at);
            let ringed = ringed == Some(pin.lead().ident);
            in_sight(&pin, at, size).then(|| {
                let ring = ringed.then(|| self.pin_ring(&pin, window, cx)).flatten();
                self.pin((Rc::new(pin), ring), at, cx)
            })
        });
        pins.collect()
    }

    /// The keyboard's ring round the dot of `pin`, while the ring shows.
    fn pin_ring(&self, pin: &Pin, window: &Window, cx: &App) -> Option<AnyElement> {
        let shape = shape_of(pin);
        let ring = ring(&self.keyboard, shape.dot as f32 / 2.0, window, cx)?;
        let round = div()
            .absolute()
            .left(px(shape.dot_left as f32))
            .top(px(shape.dot_top as f32))
            .size(px(shape.dot as f32))
            .child(ring)
            .located("map-pin-ring");
        Some(round.into_any_element())
    }

    fn pin(
        &self,
        (pin, ring): (Rc<Pin>, Option<AnyElement>),
        (x, y): (f64, f64),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shape = shape_of(&pin);
        let name = pin_name(pin.lead().ident);
        let me = cx.entity().downgrade();
        let tapped: Tapped = Rc::new({
            let pin = Rc::clone(&pin);
            move |cx: &mut App| told(me.update(cx, |tab, cx| tab.tap(&pin, cx)))
        });
        let look = Look {
            palette: theme::active(cx),
            fill: fill_of(pin.fill(), theme::active(cx)),
            selected: pin.is_selected(),
        };
        let dot = dot(&name, (&shape, pin.glyph()), &look, &tapped);
        let label = shape
            .label
            .as_ref()
            .map(|label| label_of(&name, label, &look, &tapped));
        div()
            .id(ElementId::Name(name.clone().into()))
            .absolute()
            .left(px((x - shape.width / 2.0) as f32))
            .top(px((y - shape.height / 2.0) as f32))
            .w(px(shape.width as f32))
            .h(px(shape.height as f32))
            // What lies under a pin (home's, a pin drawn before it) isn't under the pointer: its tooltip came up
            // instead of the pin's now and then where Porto's dot covers home's.
            .block_mouse_except_scroll()
            .tooltip(tip(pin.tooltip().join("\n")))
            .child(dot)
            .children(label)
            .children(ring)
            .located(name)
            .into_any_element()
    }

    /// Home, under the pins: a house in a ring of the "info" colour.
    pub(crate) fn home_pin(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let home = self.home()?;
        let (x, y) = self.camera().screen_of(self.stage.size, home);
        let palette = theme::active(cx);
        let ring = palette.role(Role::Info);
        let place = self.services.settings.current().home.label.clone();
        let pin = div()
            .id("map-home")
            .absolute()
            .left(px((x - HOME_SIZE / 2.0) as f32))
            .top(px((y - HOME_SIZE / 2.0) as f32))
            .size(px(HOME_SIZE as f32))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ring)
            .border_2()
            .border_color(palette.bg)
            .shadow(shadow(6.0, 0.35))
            .tooltip(tip(t_with("map.home", &[("place", &place)])))
            .child(icon(Icon::HomeRounded, HOUSE, palette.on(ring)))
            .located("map-home");
        Some(pin.into_any_element())
    }
}

/// The box `pin` is drawn in.
fn shape_of(pin: &Pin) -> PinBox {
    let selection = if pin.is_selected() {
        Selection::Selected
    } else {
        Selection::Plain
    };
    pin_box(pin.at, selection, pin.label.as_deref(), pin.side)
}

/// Whether any of the pin's box, centred on `at`, is on a map of `size`.
fn in_sight(pin: &Pin, (x, y): (f64, f64), size: Size) -> bool {
    let shape = pin_box(
        pin.at,
        Selection::Selected,
        pin.label.as_deref(),
        Side::Right,
    );
    let (half_width, half_height) = (shape.width / 2.0, shape.height / 2.0);
    x + half_width >= 0.0
        && x - half_width <= size.width
        && y + half_height >= 0.0
        && y - half_height <= size.height
}

/// What a click on a pin's dot or label does.
type Tapped = Rc<dyn Fn(&mut App)>;

/// The colours of a pin.
struct Look {
    palette: &'static Palette,
    fill: Color,
    selected: bool,
}

/// `tapped`, as a click's handler.
fn on_tap(tapped: &Tapped) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let tapped = Rc::clone(tapped);
    move |_, _, cx| tapped(cx)
}

/// The round dot on the venue, with the pin's glyph; called `<pin>-dot`, where a click is sure to reach the pin.
fn dot(name: &str, (shape, glyph): (&PinBox, Glyph), look: &Look, tapped: &Tapped) -> AnyElement {
    let glyph = match glyph {
        Glyph::Cup => Icon::EmojiEvents,
        Glyph::Shop => Icon::Storefront,
    };
    div()
        .id(ElementId::Name(format!("{name}-dot").into()))
        .absolute()
        .left(px(shape.dot_left as f32))
        .top(px(shape.dot_top as f32))
        .size(px(shape.dot as f32))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(look.fill)
        .border(px(OUTLINE as f32))
        .border_color(look.palette.bg)
        .shadow(shadow(4.0, 0.4))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_tap(tapped))
        .child(icon(glyph, shape.glyph as f32, look.palette.on(look.fill)))
        .located(format!("{name}-dot"))
        .into_any_element()
}

/// The one-line label beside the dot: on the map's colour, or on the pin's own when it is selected.
fn label_of(name: &str, label: &LabelBox, look: &Look, tapped: &Tapped) -> Stateful<Div> {
    let back = if look.selected {
        look.fill
    } else {
        look.palette.bg
    };
    div()
        .id(ElementId::Name(format!("{name}-label").into()))
        .absolute()
        .left(px(label.left as f32))
        .top(px(label.top as f32))
        .w(px(label.width as f32))
        .h(px(label.height as f32))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(label.height as f32 / 2.0))
        .bg(Hsla::from(back).opacity(LABEL_FILL))
        .border_1()
        .border_color(look.fill)
        .shadow(shadow(4.0, 0.4))
        .text_size(px(LABEL_SIZE as f32))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(look.palette.on(back))
        .whitespace_nowrap()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_tap(tapped))
        .child(label.text.clone())
}
