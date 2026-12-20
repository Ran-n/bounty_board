/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:38.895087
+ Revised: 	2026/12/20 11:52:11.478927
*/

//! The tabs' names and icons, and the rail at the window's side that goes from one to another.

use crate::workspace::Workspace;
use bounty_board_i18n::t;
use bounty_board_ui_shared::{Icon, controls::RailItem, style::column, tab::TabId};
use gpui::{Context, IntoElement, ParentElement, Styled, px};

const WIDTH: f32 = 92.0;

/// The tab's name, in the language in use.
pub fn name_of(tab: TabId) -> String {
    t(match tab {
        // Its ID is from before the other tournament types.
        TabId::Regionals => "tab.tournaments",
        TabId::Stores => "tab.stores",
        TabId::Events => "tab.events",
        TabId::Products => "tab.products",
        TabId::Map => "tab.map",
        TabId::Players => "tab.players",
        TabId::Alerts => "tab.alerts",
        TabId::Settings => "tab.settings",
    })
}

pub fn icon_of(tab: TabId) -> Icon {
    match tab {
        TabId::Regionals => Icon::EmojiEventsOutlined,
        TabId::Stores => Icon::StorefrontOutlined,
        TabId::Events => Icon::ViewModuleOutlined,
        TabId::Products => Icon::Inventory2Outlined,
        TabId::Map => Icon::MapOutlined,
        TabId::Players => Icon::GroupOutlined,
        TabId::Alerts => Icon::NotificationsOutlined,
        TabId::Settings => Icon::SettingsOutlined,
    }
}

/// `tabs` one under the other, `open` marked, the unread alerts counted on theirs.
pub fn rail(
    tabs: &[TabId],
    open: TabId,
    unread: i64,
    cx: &Context<Workspace>,
) -> impl IntoElement + use<> {
    let items = tabs.iter().map(|&tab| {
        let count = if tab == TabId::Alerts { unread } else { 0 };
        RailItem::new(format!("tab-{}", tab.key()), icon_of(tab), name_of(tab))
            .selected(tab == open)
            .count(count)
            .on_click(cx.listener(move |workspace, _, _, cx| workspace.go_to(tab, cx)))
    });
    let items: Vec<_> = items.collect();
    column()
        .flex_none()
        .w(px(WIDTH))
        .h_full()
        .px(px(4.0))
        .py(px(10.0))
        .gap(px(4.0))
        .children(items)
}
