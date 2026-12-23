/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.549521
+ Revised: 	2026/12/20 17:14:08.220906
*/

//! A player's TCG+ account at the top right of their card: who is signed in, or the two ways to sign in, and the field
//! for a token under the header.

use super::header::Corner;
use crate::{
    account::signed_in_text,
    card::{Card, part},
    failure::sign_in_words,
    tab::PlayersTab,
};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon, Located, Palette,
    controls::{Button, spinner},
    fields::TextField,
    icons::small_icon,
    native::app_area,
    style::row,
    theme,
};
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, px};

const PILL: f32 = 28.0;

/// The state of an account in words, as its pill says it; nothing to say of one signed out.
pub(crate) fn pill_text(corner: &Corner<'_>) -> Option<String> {
    let state = match corner {
        Corner::SignedIn(account) => signed_in_text(account),
        Corner::Waiting => t("players.tcg_plus.waiting"),
        Corner::Asking(_) | Corner::SignedOut => return None,
    };
    Some(t_with("players.tcg_plus.pill", &[("state", &state)]))
}

/// What the account is doing, at a glance.
fn pill(leading: AnyElement, text: String, palette: &Palette) -> Div {
    row()
        .min_w_0()
        .gap(px(6.0))
        .min_h(px(PILL))
        .px(px(10.0))
        .rounded(px(PILL / 2.0))
        .bg(palette.primary_soft())
        .child(leading)
        .child(div().min_w_0().child(text))
}

impl PlayersTab {
    /// Why the last sign-in through the window failed, in words.
    pub(crate) fn sign_in_problem(&self, shown: &Card) -> Option<String> {
        let problem = shown.account.problem.as_ref()?;
        let handle = shown.player.handle();
        Some(sign_in_words(problem, &handle, |id| self.handle_of(id)))
    }

    /// Why the token typed was not taken, in words.
    pub(crate) fn token_problem(&self, shown: &Card) -> Option<String> {
        let problem = shown.account.token.as_ref()?.problem.as_ref()?;
        let handle = shown.player.handle();
        Some(sign_in_words(problem, &handle, |id| self.handle_of(id)))
    }

    pub(super) fn account_controls(
        &self,
        shown: &Card,
        corner: &Corner<'_>,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let id = shown.id;
        let palette = theme::active(cx);
        let mut controls: Vec<AnyElement> = Vec::new();
        if let Some(text) = pill_text(corner) {
            let leading = match corner {
                Corner::Waiting => spinner(16.0, palette.fg, cx),
                _ => small_icon(Icon::VerifiedUser, palette.primary).into_any_element(),
            };
            let pill = pill(leading, text, palette).located(part(id, "account"));
            controls.push(pill.into_any_element());
        }
        match corner {
            Corner::SignedIn(_) => controls.push(
                Button::new(part(id, "sign_out"), t("players.tcg_plus.sign_out"))
                    .quiet()
                    .icon(Icon::Logout)
                    .busy(shown.account.signing_out)
                    .on_click(cx.listener(move |tab, _, _, cx| tab.sign_out(id, cx)))
                    .into_any_element(),
            ),
            Corner::Waiting => controls.push(
                Button::new(part(id, "cancel"), t("common.cancel"))
                    .quiet()
                    .icon(Icon::Close)
                    .enabled(!self.sign_in.closing)
                    .on_click(cx.listener(|tab, _, _, cx| tab.cancel_sign_in(cx)))
                    .into_any_element(),
            ),
            Corner::SignedOut | Corner::Asking(_) => controls.extend(self.ways_in(id, cx)),
        }
        controls.push(Self::more(id, cx).into_any_element());
        controls
    }

    /// The two ways to sign in: the window, and a token copied by hand.
    fn ways_in(&self, id: i64, cx: &Context<Self>) -> [AnyElement; 2] {
        let window = Button::new(part(id, "sign_in"), t("players.tcg_plus.sign_in_header"))
            .primary()
            .icon(Icon::Login)
            .tooltip(t("players.tcg_plus.sign_in_tip"))
            .enabled(self.sign_in.waiting.is_none() && !self.is_going(id))
            .on_click(
                cx.listener(move |tab, _, window, cx| tab.open_sign_in(id, app_area(window), cx)),
            );
        let token = Button::new(part(id, "use_token"), t("players.tcg_plus.use_token"))
            .quiet()
            .icon(Icon::Key)
            .tooltip(t("players.tcg_plus.use_token_tip"))
            .on_click(cx.listener(move |tab, _, window, cx| tab.toggle_token(id, window, cx)));
        [window.into_any_element(), token.into_any_element()]
    }

    /// The field for a token, the whole width under the header while it is open.
    pub(super) fn token_row(&self, shown: &Card) -> Option<TextField> {
        if !matches!(self.corner(shown), Corner::SignedOut | Corner::Asking(_)) {
            return None;
        }
        let token = shown.account.token.as_ref()?;
        let mut field = TextField::new(&token.input)
            .label(t("players.tcg_plus.token"))
            .hint(t("players.tcg_plus.token_hint"));
        if let Some(problem) = self.token_problem(shown) {
            field = field.error(problem);
        }
        Some(field)
    }
}

#[cfg(test)]
mod tests {
    use super::{Corner, pill_text};
    use bounty_board_entries::TcgPlusAccount;

    #[test]
    fn unit_the_pill_says_who_is_signed_in_or_that_the_window_is_open() {
        bounty_board_i18n::choose("en");
        let ana = TcgPlusAccount::new("Ana", "bnid-2");
        let said = |corner: Corner<'_>| pill_text(&corner);
        assert_eq!(
            said(Corner::SignedIn(&ana)).as_deref(),
            Some("TCG+ · Signed in as Ana")
        );
        assert_eq!(
            said(Corner::Waiting).as_deref(),
            Some("TCG+ · Sign in in the TCG+ window…")
        );
        assert_eq!(said(Corner::SignedOut), None);
    }
}
