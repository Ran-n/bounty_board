/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.227464
+ Revised: 	2026/12/23 17:52:38.100635
*/

//! The controls every tab is built from, in the theme's colours. Each takes an ID, unique in the window, which is
//! also the name the UI tests find it by ([`Located`](crate::Located)): `Button::new("check-now", t("shell.check_now"))`.
//!
//! They keep no state of the view's: a switch shows what it is given and says what was asked of it. What is only
//! theirs (an open list, the search typed in it) they keep by their ID, for as long as they are drawn.

mod badges;
mod buttons;
mod chips;
mod clamped;
mod dropdown;
mod filters;
mod keyboard;
mod look;
mod menu;
mod popover;
mod progress;
mod radio;
mod rail;
mod reveal;
mod scroll;
mod segmented;
mod selectable;
mod slider;
mod status_chip;
mod surfaces;
mod toggles;
mod tooltip;
mod wrapped;

pub use badges::{badge, hinted, role_badge, tag};
pub use buttons::{Button, IconButton, Link, Tile, actions};
pub use chips::{Chip, ChipFilter};
pub use clamped::Clamped;
pub use dropdown::{Choice, Dropdown, Mark};
pub use filters::{CheckMenu, PlayerFilterWords, order_button, player_filter};
pub use keyboard::ring;
pub use look::{Availability, Emphasis, Look, look};
pub use menu::{MenuButton, MenuItem, right_click_menu};
pub use progress::{Meter, ProgressBar, spinner};
pub use radio::Radio;
pub use rail::RailItem;
pub use scroll::{CardList, RowList, ScrollArea};
pub use segmented::Segmented;
pub use selectable::SelectableText;
pub use slider::Slider;
pub use status_chip::{ChipTone, StatusChip};
pub use surfaces::{Expandable, card, empty_state, loading_state, panel, section, section_title};
pub use toggles::{Checkbox, Switch};
pub use tooltip::{Tip, tip};
pub use wrapped::Wrapped;

pub(crate) use keyboard::{Pressable, focus_of, hear_tab, ring_leaves_with_a_click};
pub(crate) use look::{BoxLook, box_look};
pub(crate) use reveal::Place;

use gpui::{App, ClickEvent, SharedString, Window};
use std::rc::Rc;

/// What a click, Enter or Space on a control does.
pub(crate) type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// What a pick of `E` does.
pub(crate) type Picked<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;

/// The name of a part of the control `id`: `stores-type` and `open` give `stores-type-open`.
pub(crate) fn part(id: &SharedString, part: impl std::fmt::Display) -> SharedString {
    format!("{id}-{part}").into()
}
