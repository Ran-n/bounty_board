/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:11.037774
+ Revised: 	2026/12/22 16:02:36.905529
*/

//! The screen drawn: one card in the middle of the window.

use super::{Asking, LicenceScreen};
use bounty_board_i18n::{t, t_with};
use bounty_board_licence::{
    Tone,
    words::{KEY_HINT, SUPPORT_EMAIL},
};
use bounty_board_ui_shared::{
    Icon, Located, Role, TITLE,
    controls::{Button, Link, SelectableText, card, spinner},
    fields::TextField,
    icon,
    style::{CONTROL, SMALL, column, row},
    theme,
};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div,
    px,
};

const WIDTH: f32 = 460.0;
const MARK: f32 = 28.0;
/// A key is easier to compare with the one received when its letters are all as wide; on every Windows.
const KEY_FONT: &str = "Consolas";

impl LicenceScreen {
    fn title(cx: &Context<Self>) -> Div {
        let name = div()
            .text_size(px(22.0))
            .font_weight(FontWeight::BOLD)
            .child(TITLE);
        row()
            .gap_2()
            .child(icon(Icon::Key, MARK, theme::active(cx).primary))
            .child(name)
    }

    fn message(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = theme::active(cx);
        let color = match self.said.tone() {
            Tone::Plain => palette.fg,
            Tone::Problem => palette.ink(Role::Danger),
        };
        let words = div().text_color(color).child(self.said.text());
        words.located("licence-message")
    }

    fn key_field(&self, cx: &Context<Self>) -> Div {
        let label = div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(t("licence.key"));
        let field = TextField::new(&self.key).hint(KEY_HINT);
        column()
            .gap(px(4.0))
            .child(label)
            .child(div().font_family(KEY_FONT).child(field))
    }

    fn buttons(&self, cx: &Context<Self>) -> Div {
        let free = self.asking == Asking::Nothing;
        let activate = Button::new("activate", t("licence.activate"))
            .primary()
            .icon(Icon::Key)
            .enabled(free)
            .on_click(cx.listener(|screen, _, _, cx| screen.activate(cx)));
        let check = self.confirmable.then(|| {
            Button::new("check-licence", t("licence.check_now"))
                .icon(Icon::Refresh)
                .enabled(free)
                .on_click(cx.listener(|screen, _, _, cx| screen.check_now(cx)))
        });
        row()
            .gap_3()
            .min_h(px(CONTROL))
            .child(activate)
            .children(check)
            .children((!free).then(|| self.at_work(cx)))
    }

    /// The licence server's page on how to get a key.
    fn apply_link(&self, cx: &Context<Self>) -> Option<Div> {
        let page = self.services.data.apply_page()?;
        let open = cx.listener(|screen, _, _, cx| screen.open_apply_page(cx));
        let link = Link::new("licence-get-key", t("licence.get_key"))
            .tooltip(page)
            .on_click(open);
        Some(div().flex().child(link))
    }

    fn at_work(&self, cx: &Context<Self>) -> AnyElement {
        let mark = spinner(18.0, theme::active(cx).fg_dim, cx);
        div()
            .child(mark)
            .located("licence-at-work")
            .into_any_element()
    }
}

impl Render for LicenceScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_model();
        let asked = div()
            .text_size(px(16.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(t("licence.title"));
        let support = t_with("licence.support", &[("email", &SUPPORT_EMAIL)]);
        let support = div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(SelectableText::new("licence-support", support));
        let card = card(cx)
            .w(px(WIDTH))
            .max_w_full()
            .rounded(px(16.0))
            .p(px(28.0))
            .gap(px(14.0))
            .child(Self::title(cx))
            .child(asked)
            .child(self.message(cx))
            .child(self.key_field(cx))
            .child(self.buttons(cx))
            .children(self.apply_link(cx))
            .child(support);
        column()
            .size_full()
            .p(px(16.0))
            .items_center()
            .justify_center()
            .child(card)
    }
}
