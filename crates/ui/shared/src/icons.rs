/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:49:53.016857
+ Revised: 	2026/12/23 04:18:08.799748
*/

//! The icons: Google's Material Icons (Apache 2.0, `assets/fonts/LICENSE.txt`), as Flutter ships them (and the 0.x
//! Python app drew them), cut down to the ones named here. After adding one, run `uv run scripts/rust_icon_font.py`,
//! which reads this list.

use crate::style;
use gpui::{App, Div, Hsla, ParentElement, Styled, div, px};
use std::borrow::Cow;

/// The cut-down font's own name, so an installed copy of Material Icons is never taken for it.
const FAMILY: &str = "Bounty Board Icons";
const FONT: &[u8] = include_bytes!("../assets/fonts/bounty-board-icons.otf");

macro_rules! icons {
    ($($icon:ident => $glyph:literal,)*) => {
        /// An icon, under its Material name.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon { $($icon),* }

        impl Icon {
            pub const ALL: &[Self] = &[$(Self::$icon),*];

            /// Its character in the icon font.
            pub const fn glyph(self) -> char {
                match self { $(Self::$icon => $glyph),* }
            }
        }
    };
}

icons! {
    Add => '\u{e047}',
    AddLocationAltOutlined => '\u{ee44}',
    Alarm => '\u{e072}',
    AlarmOn => '\u{e075}',
    ArrowBack => '\u{e092}',
    ArrowDropDown => '\u{e098}',
    ArrowDropUp => '\u{e09a}',
    BrokenImageOutlined => '\u{eeff}',
    CalendarMonth => '\u{f06bb}',
    Check => '\u{e156}',
    CheckBox => '\u{e157}',
    CheckBoxOutlineBlank => '\u{e158}',
    CheckCircle => '\u{e159}',
    ChevronLeft => '\u{e15e}',
    ChevronRight => '\u{e15f}',
    Clear => '\u{e168}',
    Close => '\u{e16a}',
    ConfirmationNumberOutlined => '\u{ef75}',
    ContentCopy => '\u{e190}',
    ContentCut => '\u{e191}',
    ContentPaste => '\u{e192}',
    Delete => '\u{e1b9}',
    DeleteOutline => '\u{e1bb}',
    Description => '\u{e1bf}',
    Directions => '\u{e1d1}',
    DoneAll => '\u{e1f7}',
    Download => '\u{e201}',
    EditCalendarOutlined => '\u{f05ef}',
    EditOutlined => '\u{f00d}',
    EmojiEvents => '\u{e22c}',
    EmojiEventsOutlined => '\u{f01a}',
    Error => '\u{e237}',
    ErrorOutline => '\u{e238}',
    EventBusy => '\u{e240}',
    EventBusyOutlined => '\u{f02d}',
    EventOutlined => '\u{f02f}',
    EventRepeat => '\u{f04fb}',
    ExpandLess => '\u{e245}',
    ExpandMore => '\u{e246}',
    FiberNewOutlined => '\u{f055}',
    FilterList => '\u{e280}',
    FitScreen => '\u{e28c}',
    FolderOpen => '\u{e2a4}',
    GroupOutlined => '\u{f0d9}',
    History => '\u{e314}',
    Home => '\u{e318}',
    HomeRounded => '\u{f7f5}',
    HourglassEmpty => '\u{e325}',
    HowToReg => '\u{e32b}',
    HowToRegOutlined => '\u{f117}',
    ImageOutlined => '\u{f120}',
    InboxOutlined => '\u{f126}',
    IndeterminateCheckBox => '\u{e33b}',
    InfoOutline => '\u{e33d}',
    Inventory2Outlined => '\u{f134}',
    Key => '\u{f052b}',
    Language => '\u{e366}',
    Link => '\u{e380}',
    Login => '\u{e3b2}',
    Logout => '\u{e3b3}',
    MapOutlined => '\u{f1ae}',
    MoreVert => '\u{e404}',
    MyLocation => '\u{e418}',
    NearMeOutlined => '\u{f206}',
    NewReleasesOutlined => '\u{f20e}',
    NotificationsNone => '\u{e451}',
    NotificationsOutlined => '\u{f237}',
    OpenInNew => '\u{e45c}',
    Person => '\u{e491}',
    PersonAddAlt1 => '\u{e494}',
    Public => '\u{e4f0}',
    Refresh => '\u{e514}',
    Remove => '\u{e516}',
    RestartAlt => '\u{e531}',
    Save => '\u{e550}',
    Search => '\u{e567}',
    SelectAll => '\u{e56e}',
    Send => '\u{e571}',
    SettingsOutlined => '\u{f36e}',
    ShoppingBagOutlined => '\u{f37d}',
    SkipNext => '\u{e5bd}',
    SouthEast => '\u{e5d6}',
    Star => '\u{e5f9}',
    StarBorder => '\u{e5fa}',
    Storefront => '\u{e60c}',
    StorefrontOutlined => '\u{f3ef}',
    Summarize => '\u{e61c}',
    SystemUpdate => '\u{e636}',
    Undo => '\u{e68c}',
    UnfoldLess => '\u{e68d}',
    UnfoldMore => '\u{e68e}',
    Verified => '\u{e699}',
    VerifiedUser => '\u{e69a}',
    ViewModuleOutlined => '\u{f499}',
    Visibility => '\u{e6bd}',
    VisibilityOff => '\u{e6be}',
    WarningAmber => '\u{e6cc}',
    ZoomIn => '\u{e6fd}',
}

/// Loads the icon font; once, before the first window is drawn.
pub fn install(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![Cow::Borrowed(FONT)]) {
        tracing::error!(target: "bounty_board::window", "the icons can't be drawn: {error:#}");
    }
}

/// `icon` in a square `size` pixels wide, which it fills.
pub fn icon(icon: Icon, size: f32, color: impl Into<Hsla>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .font(gpui::font(FAMILY))
        .text_size(px(size))
        .line_height(px(size))
        .text_color(color)
        .whitespace_nowrap()
        .child(icon.glyph().to_string())
}

/// `icon` at the size of one beside text.
pub fn small_icon(which: Icon, color: impl Into<Hsla>) -> Div {
    icon(which, style::ICON, color)
}

#[cfg(test)]
mod tests {
    use super::{FAMILY, FONT, Icon};
    use std::collections::HashSet;

    #[test]
    fn unit_the_font_holds_every_icon_and_goes_by_its_own_name() {
        let font = ttf_parser::Face::parse(FONT, 0).expect("the font reads");
        let missing: Vec<_> = Icon::ALL
            .iter()
            .filter(|icon| font.glyph_index(icon.glyph()).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "run scripts/rust_icon_font.py: {missing:?}"
        );
        let family = font
            .names()
            .into_iter()
            .find(|name| name.name_id == ttf_parser::name_id::FAMILY);
        assert_eq!(
            family.and_then(|name| name.to_string()).as_deref(),
            Some(FAMILY)
        );
    }

    #[test]
    fn unit_no_two_icons_share_a_glyph() {
        let glyphs: HashSet<char> = Icon::ALL.iter().map(|icon| icon.glyph()).collect();
        assert_eq!(glyphs.len(), Icon::ALL.len());
    }
}
