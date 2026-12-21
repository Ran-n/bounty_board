/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.350187
+ Revised: 	2026/12/21 01:46:38.350187
*/

//! How the tab looks: its two buttons, and under them an entry per alert, which opens in place.

use crate::AlertsTab;
use bounty_board_alerts::{
    Delivery, NotificationRecord,
    log_view::{AlertMark, AlertTone, anything_unread, delivery_chip, delivery_hint, look_of},
};
use bounty_board_core::words::words;
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{
        Button, CardList, IconButton, Tile, badge, empty_state, hinted, loading_state, role_badge,
    },
    icon, links,
    style::{ROUND, SMALL, TEXT, column, row},
    theme::{self, Role, mix},
};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled,
    Window, div, px,
};
use jiff::Timestamp;

/// The room between entries, and between the buttons and the list.
const GAP: f32 = 8.0;
/// How big the mark of an entry's kind is.
const MARK: f32 = 22.0;
/// What the body of an open entry is written in, as the alert went out.
const BODY_FONT: &str = "Consolas";

/// The icon the window draws for a mark.
pub(crate) fn icon_of(mark: AlertMark) -> Icon {
    match mark {
        AlertMark::FiberNew => Icon::FiberNewOutlined,
        AlertMark::EditCalendar => Icon::EditCalendarOutlined,
        AlertMark::EventBusy => Icon::EventBusyOutlined,
        AlertMark::Alarm => Icon::Alarm,
        AlertMark::HowToReg => Icon::HowToRegOutlined,
        AlertMark::Warning => Icon::WarningAmber,
        AlertMark::Storefront => Icon::StorefrontOutlined,
        AlertMark::AlarmOn => Icon::AlarmOn,
        AlertMark::NewReleases => Icon::NewReleasesOutlined,
        AlertMark::Edit => Icon::EditOutlined,
        AlertMark::ShoppingBag => Icon::ShoppingBagOutlined,
        AlertMark::Notifications => Icon::NotificationsOutlined,
    }
}

/// The colour of a tone.
pub(crate) fn role_of(tone: AlertTone) -> Role {
    match tone {
        AlertTone::New => Role::New,
        AlertTone::Changed => Role::Changed,
        AlertTone::Removed => Role::Removed,
        AlertTone::Soon => Role::Soon,
        AlertTone::Info => Role::Info,
        AlertTone::Danger => Role::Danger,
    }
}

impl AlertsTab {
    /// "Mark all read" can be clicked: nothing is being marked, and something is unread (or not read yet).
    pub(crate) fn can_mark_read(&self) -> bool {
        !self.marking && (!self.loader.loaded() || anything_unread(&self.records))
    }

    fn buttons(&self, cx: &Context<Self>) -> AnyElement {
        let mark = Button::new("alerts-mark-read", t("alerts.mark_all_read"))
            .quiet()
            .icon(Icon::DoneAll)
            .enabled(self.can_mark_read())
            .on_click(cx.listener(|tab, _, _, cx| tab.mark_all_read(cx)));
        let test = Button::new("alerts-send-test", t("alerts.send_test"))
            .quiet()
            .icon(Icon::Send)
            .enabled(!self.testing)
            .on_click(cx.listener(|tab, _, _, cx| tab.send_test(cx)));
        row()
            .flex_wrap()
            .gap(px(GAP))
            .child(mark)
            .child(test)
            .into_any_element()
    }

    fn entries(&self, cx: &Context<Self>) -> AnyElement {
        if !self.loader.loaded() {
            return loading_state(cx).into_any_element();
        }
        if self.records.is_empty() {
            let nothing = empty_state(t("alerts.empty"), Icon::NotificationsNone, cx);
            return nothing.located("alerts-nothing").into_any_element();
        }
        let tab = cx.entity();
        let list = CardList::new("alerts-list", &self.scroll, move |at, _, cx| {
            let shown = tab.read(cx);
            let drawn = match shown.records.get(at) {
                Some(record) => shown.entry(&tab, record, cx).into_any_element(),
                None => div().into_any_element(), // the list is about to be laid out anew
            };
            div().pb(px(GAP)).child(drawn).into_any_element()
        });
        list.into_any_element()
    }

    /// One alert: its mark, title, deliveries and age; open, its whole text and the link it is about.
    fn entry(&self, tab: &Entity<Self>, record: &NotificationRecord, cx: &App) -> Tile {
        let (id, name) = (record.id, format!("alert-{}", record.id));
        let palette = theme::active(cx);
        let open = self.open.is_open(id);
        let mut content = column().gap(px(6.0)).child(self.header(tab, record, cx));
        if open {
            content = content
                .child(body(&name, record))
                .children(link(&name, record, self, cx));
        }
        let fill = if record.read {
            mix(palette.surface, palette.bg, 0.5)
        } else {
            palette.surface
        };
        let content = content
            .p(px(12.0))
            .rounded(px(ROUND))
            .bg(fill)
            .border_1()
            .border_color(palette.outline);
        let toggled = tab.clone();
        Tile::new(name, content)
            .plain()
            .on_click(move |_, _, cx| toggled.update(cx, |tab, cx| tab.toggle(id, cx)))
    }

    fn header(&self, tab: &Entity<Self>, record: &NotificationRecord, cx: &App) -> AnyElement {
        let (id, name) = (record.id, format!("alert-{}", record.id));
        let palette = theme::active(cx);
        let look = look_of(&record.kind);
        let color = look
            .tone
            .map_or(palette.fg_dim, |tone| palette.role(role_of(tone)));
        let title = div()
            .flex_1()
            .min_w_0()
            .text_size(px(TEXT))
            .child(record.title.clone());
        let title = if record.read {
            title
        } else {
            title.font_weight(FontWeight::SEMIBOLD)
        };
        let chips = self.chips(&name, record, cx);
        let time = self.time(&name, record.created_at, cx);
        let toggle = self.toggle_button(tab, &name, id);
        row()
            .gap(px(8.0))
            .child(icon(icon_of(look.mark), MARK, color).located(format!("{name}-mark")))
            .child(title)
            .children(chips)
            .child(time)
            .child(toggle)
            .into_any_element()
    }

    /// A chip per channel the alert went to, saying whether it went out, and why not under the pointer.
    fn chips(&self, name: &str, record: &NotificationRecord, cx: &App) -> Vec<AnyElement> {
        let chip = |(at, delivery): (usize, &Delivery)| {
            let text = delivery_chip(delivery, &self.names);
            let shown = if delivery.ok {
                badge(text, cx)
            } else {
                role_badge(text, Role::Danger, cx)
            };
            let chip = format!("{name}-chip-{at}");
            let hinted = hinted(chip.clone(), shown, delivery_hint(delivery));
            hinted.located(chip).into_any_element()
        };
        record.deliveries.iter().enumerate().map(chip).collect()
    }

    /// The arrow that opens the entry, or closes it.
    fn toggle_button(&self, tab: &Entity<Self>, name: &str, id: i64) -> IconButton {
        let (arrow, hint) = if self.open.is_open(id) {
            (Icon::ExpandLess, "alerts.hide_details")
        } else {
            (Icon::ExpandMore, "alerts.show_details")
        };
        let toggled = tab.clone();
        IconButton::new(format!("{name}-toggle"), arrow, t(hint))
            .on_click(move |_, _, cx| toggled.update(cx, |tab, cx| tab.toggle(id, cx)))
    }

    /// How long ago it was sent, with the moment under the pointer.
    fn time(&self, name: &str, created_at: Timestamp, cx: &App) -> AnyElement {
        let said = words();
        let now = self.services.clock.now();
        let text = div()
            .flex_none()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .whitespace_nowrap()
            .child(said.relative_time(created_at, now));
        let time = format!("{name}-time");
        hinted(time.clone(), text, said.local_stamp(created_at))
            .located(time)
            .into_any_element()
    }
}

/// The alert's whole text, as it was sent, to select and copy.
fn body(name: &str, record: &NotificationRecord) -> AnyElement {
    let text = bounty_board_ui_shared::controls::SelectableText::new(
        format!("{name}-body"),
        record.body.clone(),
    );
    div()
        .text_size(px(TEXT))
        .font_family(BODY_FONT)
        .child(text)
        .into_any_element()
}

/// "Open link", when the alert is about a page.
fn link(name: &str, record: &NotificationRecord, tab: &AlertsTab, _: &App) -> Option<AnyElement> {
    if record.link.is_empty() {
        return None;
    }
    let (browsers, url) = (tab.services.browsers.clone(), record.link.clone());
    let button = Button::new(format!("{name}-link"), t("alerts.open_link"))
        .quiet()
        .icon(Icon::OpenInNew)
        .on_click(move |_, _, cx| links::open(&browsers, &url, cx));
    Some(div().flex().child(button).into_any_element())
}

impl Render for AlertsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        column()
            .size_full()
            .gap(px(GAP))
            .child(self.buttons(cx))
            .child(self.entries(cx))
    }
}
