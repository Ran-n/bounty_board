/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.611483
+ Revised: 	2026/12/21 14:39:27.976451
*/

//! Who the user and the players are elsewhere, and how they are told: the TCG+ accounts and window, the credential
//! store, the licence from Clavren, and the alerts (Windows' toasts, e-mail, Telegram).

use super::{Ground, RealError, naming::LICENCE_FILE, naming::LICENCE_PRODUCT, web};
use crate::composition::{Accounts, Channels, Pictures};
use bounty_board_alerts::{Notifier, PersonalNotifier};
use bounty_board_clavren::{Ed25519Crypto, FileLicenceStore, HttpLicenceServer};
use bounty_board_core::{APP_USER_MODEL_ID, clock::Clock};
use bounty_board_licence::LicencePorts;
use bounty_board_notify::{
    EmailNotifier, SavedPhotos, TelegramNotifier, ToastNotifier, toast::WinRtToasts,
};
use bounty_board_settings::SecretVault;
use bounty_board_sign_in::{AppSignInWindow, child::SIGN_IN, child::look::Look};
use bounty_board_tcg_plus::TcgPlusAccounts;
use bounty_board_ui_players::sign_in_window_look;
use bounty_board_ui_shared::theme;
use bounty_board_vault::{KeyringVault, SERVICE};
use std::sync::Arc;

/// Where the TCG+ window keeps its browser's data (the sessions), in the data folder.
pub const SIGN_IN_FOLDER: &str = "tcg_plus_window";
/// Its log, in the log folder.
pub const SIGN_IN_LOG: &str = "sign-in-window.log";

/// The TCG+ window's places in `ground`'s folder.
pub fn sign_in_places(ground: &Ground<'_>) -> web::WindowPlaces {
    web::WindowPlaces {
        storage: ground.folder.root().join(SIGN_IN_FOLDER),
        log_file: ground.folder.logs().join(SIGN_IN_LOG),
    }
}

/// The TCG+ window's look now: the language in use, and the palette the window was last drawn in.
pub fn sign_in_look() -> Look {
    let look = sign_in_window_look(theme::shown());
    Look {
        title: look.title,
        visit_title: look.visit_title,
        loading: look.loading,
        close: look.close,
        bg: look.bg,
        fg: look.fg,
        dim: look.dim,
        line: look.line,
    }
}

/// The secrets, in the credential store `ground` reaches.
pub fn vault(ground: &Ground<'_>) -> Arc<dyn SecretVault> {
    Arc::new(KeyringVault::new(
        SERVICE,
        Some(ground.reach.keyring.clone()),
    ))
}

/// The accounts, the TCG+ window, the secrets and the licence.
pub fn accounts(
    ground: &Ground<'_>,
    vault: Arc<dyn SecretVault>,
    clock: Arc<dyn Clock>,
) -> Result<Accounts, RealError> {
    let places = sign_in_places(ground);
    let reach = ground.reach.clone();
    let window = AppSignInWindow::new(
        Arc::new(move || web::self_command(&reach, SIGN_IN)),
        Arc::new(sign_in_look),
        places.storage,
        places.log_file,
    );
    Ok(Accounts {
        tcg_plus: Arc::new(TcgPlusAccounts::new(ground.client.clone())),
        sign_in: Arc::new(window),
        vault,
        licence: licence(ground, clock)?,
    })
}

/// The licence from Clavren, kept in the data folder protected for this Windows account.
pub fn licence(ground: &Ground<'_>, clock: Arc<dyn Clock>) -> Result<LicencePorts, RealError> {
    let path = ground.folder.root().join(LICENCE_FILE);
    let server = HttpLicenceServer::new(ground.client.clone(), &ground.reach.licence_server)?;
    Ok(LicencePorts {
        store: Arc::new(FileLicenceStore::for_windows(path, LICENCE_PRODUCT)?),
        server: Arc::new(server),
        crypto: Arc::new(Ed25519Crypto::shipped()?),
        clock,
    })
}

/// Where alerts go: a toast on this PC, e-mail and Telegram; the last two also reach a player at their own address,
/// and Telegram sends the pictures saved beside the database.
pub fn channels(
    ground: &Ground<'_>,
    vault: &Arc<dyn SecretVault>,
    pictures: &Pictures,
) -> Channels {
    let client = &ground.client;
    let saved = vec![pictures.products.clone(), pictures.prizes.clone()];
    let photos = Arc::new(SavedPhotos::new(saved, client.clone()));
    let email = Arc::new(EmailNotifier::smtp(vault.clone()));
    let telegram =
        Arc::new(TelegramNotifier::new(vault.clone(), client.clone()).with_photos(photos));
    let toast = ToastNotifier::new(Arc::new(WinRtToasts::new(APP_USER_MODEL_ID)));
    let notifiers: Vec<Arc<dyn Notifier>> = vec![Arc::new(toast), email.clone(), telegram.clone()];
    let personal: Vec<Arc<dyn PersonalNotifier>> = vec![email, telegram.clone()];
    Channels {
        notifiers,
        personal,
        chat_finder: telegram,
    }
}
