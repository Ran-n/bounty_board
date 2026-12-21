/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.063290
+ Revised: 	2026/12/20 15:56:54.126356
*/

//! What the last frame showed: where each named element was drawn, and what the page said of itself then. Both are of
//! one frame, so a test that reads "focused" knows the field takes characters, which gpui arranges as it draws.

use gpui::{App, Bounds, Global, Pixels, SharedString, Size, Window};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, rc::Rc};

/// What a page says of itself.
pub(super) type Inspector = Rc<dyn Fn(&Window, &App) -> Value>;

/// The named elements of the frame being drawn, which between frames is the last one.
#[derive(Default)]
pub(crate) struct Registry {
    frame: u64,
    /// The window's inside as this frame was drawn: a resize changes it before the elements move.
    size: Size<Pixels>,
    elements: BTreeMap<SharedString, Drawn>,
    /// Names two elements of one frame carry: a mistake a test must hear of, since it would click either.
    repeated: Vec<SharedString>,
    /// What each picture shows and is said to show, by its name.
    pictures: Map<String, Value>,
    /// The words of the hints under the pointer.
    hints: Vec<SharedString>,
    inspector: Option<Inspector>,
    page: Value,
    /// What the frame's messages said, the newest last.
    messages: Value,
}

impl Global for Registry {}

struct Drawn {
    whole: Bounds<Pixels>,
    /// The part inside what clips it (the window, a scrolled list); empty when scrolled out of sight.
    visible: Bounds<Pixels>,
}

/// From the next frame on, ask `inspector` what the page says once it is drawn.
pub(super) fn inspect_with(inspector: Inspector, window: &mut Window, cx: &mut App) {
    cx.default_global::<Registry>().inspector = Some(inspector);
    window.refresh();
}

/// Forget the elements of the frame before, and ask the page about itself once this one is drawn: before anything
/// else can change it, and when the views being drawn can be read again.
pub(crate) fn begin_frame(window: &Window, cx: &mut App) {
    let registry = cx.default_global::<Registry>();
    registry.frame += 1;
    registry.size = window.viewport_size();
    registry.elements.clear();
    registry.repeated.clear();
    registry.pictures.clear();
    registry.hints.clear();
    let Some(inspector) = registry.inspector.clone() else {
        return;
    };
    window.defer(cx, move |window, cx| {
        let page = inspector(window, cx);
        let messages = crate::messages::told(cx);
        let registry = cx.global_mut::<Registry>();
        registry.page = page;
        registry.messages = messages;
    });
}

/// Note that `name` is being drawn at `bounds`, and how much of it what clips it leaves in sight.
pub(super) fn record(name: SharedString, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    if !cx.has_global::<Registry>() {
        return; // a window nobody drives, in a build that has the driver
    }
    let drawn = Drawn {
        whole: bounds,
        visible: bounds.intersect(&window.content_mask().bounds),
    };
    let registry = cx.global_mut::<Registry>();
    if registry.elements.insert(name.clone(), drawn).is_some() {
        registry.repeated.push(name);
    }
}

/// Note that the picture `name` is being drawn from `source`, a file or an address, and whether it was read (or could
/// not be): until then only its place is drawn.
pub(crate) fn picture(
    name: &SharedString,
    (source, label, read): (&str, &str, bool),
    cx: &mut App,
) {
    if cx.has_global::<Registry>() {
        let shown = json!({"source": source, "label": label, "read": read});
        let pictures = &mut cx.global_mut::<Registry>().pictures;
        pictures.insert(name.to_string(), shown);
    }
}

/// Note that a hint saying `words` is being drawn.
pub(crate) fn hint(words: &SharedString, cx: &mut App) {
    if cx.has_global::<Registry>() {
        cx.global_mut::<Registry>().hints.push(words.clone());
    }
}

/// Where `name` was drawn in the last frame, for this crate's tests in gpui's own test application.
#[cfg(test)]
pub(crate) fn place_of(name: &str, cx: &App) -> Option<Bounds<Pixels>> {
    let drawn = cx.try_global::<Registry>()?.elements.get(name)?;
    Some(drawn.whole)
}

/// The frame's number, its elements' places in window coordinates, the names used twice and the page's words.
/// Frames drawn before the page could be asked count as none.
pub(super) fn snapshot(cx: &App) -> Value {
    let Some(registry) = cx
        .try_global::<Registry>()
        .filter(|registry| !registry.page.is_null())
    else {
        return json!({"drawn": {"frame": 0, "size": [0, 0], "elements": {}, "repeated": []}});
    };
    let elements: Map<String, Value> = registry
        .elements
        .iter()
        .map(|(name, drawn)| {
            let places = json!({"whole": place(drawn.whole), "visible": place(drawn.visible)});
            (name.to_string(), places)
        })
        .collect();
    let repeated: Vec<&str> = registry.repeated.iter().map(AsRef::as_ref).collect();
    let size = [registry.size.width, registry.size.height].map(f32::from);
    let hints: Vec<&str> = registry.hints.iter().map(AsRef::as_ref).collect();
    let drawn = json!({
        "frame": registry.frame, "size": size, "elements": elements, "repeated": repeated,
        "pictures": registry.pictures, "hints": hints,
    });
    let given = super::given::told(cx);
    json!({"drawn": drawn, "page": registry.page, "messages": registry.messages, "given": given})
}

/// `[left, top, width, height]`; a width or height under zero (nothing in common) is zero.
fn place(bounds: Bounds<Pixels>) -> Value {
    let (width, height) = (bounds.size.width.into(), bounds.size.height.into());
    json!([
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        0f32.max(width),
        0f32.max(height)
    ])
}
