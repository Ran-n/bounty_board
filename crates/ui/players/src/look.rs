/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.791289
+ Revised: 	2026/12/20 15:43:35.689749
*/

//! How the TCG+ window is dressed: in the app's language and theme.

use bounty_board_i18n::t;
use bounty_board_ui_shared::theme::Palette;

/// The TCG+ window's words, and its title bar's colours as `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInWindowLook {
    pub title: String,
    /// The title when it shows an event's page instead.
    pub visit_title: String,
    pub loading: String,
    pub close: String,
    pub bg: String,
    pub fg: String,
    pub dim: String,
    pub line: String,
}

/// The TCG+ window's look in `palette` and the language in use.
pub fn sign_in_window_look(palette: &Palette) -> SignInWindowLook {
    SignInWindowLook {
        title: t("players.tcg_plus.window_title"),
        visit_title: t("entry.window_title"),
        loading: t("players.tcg_plus.loading"),
        close: t("common.close"),
        bg: palette.surface.hex(),
        fg: palette.fg.hex(),
        dim: palette.fg_dim.hex(),
        line: palette.outline.hex(),
    }
}

#[cfg(test)]
mod tests {
    use super::sign_in_window_look;
    use bounty_board_ui_shared::theme::catalogue::{GRUVBOX_DARK, GRUVBOX_LIGHT};

    #[test]
    fn test_the_sign_in_window_is_dressed_in_the_current_themes_colours_and_words() {
        bounty_board_i18n::choose("en");
        for palette in [&GRUVBOX_DARK, &GRUVBOX_LIGHT] {
            let look = sign_in_window_look(palette);
            assert_eq!(
                (look.bg, look.fg),
                (palette.surface.hex(), palette.fg.hex())
            );
            assert_eq!(
                (look.dim, look.line),
                (palette.fg_dim.hex(), palette.outline.hex())
            );
            assert_eq!(look.close, "Close");
            for words in [look.title, look.visit_title, look.loading] {
                assert!(!words.is_empty() && !words.contains("window_title"));
            }
        }
    }
}
