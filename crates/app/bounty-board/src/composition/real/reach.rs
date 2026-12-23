/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:46:24.376721
+ Revised: 	2026/12/23 17:22:56.637737
*/

//! How a run reaches what is outside the app: the route of its client, its registry, its credential store, its variables
//! and its names under the user's account (the scratch PC's own under the switch, see [`super::scratch`]).

use super::{Names, Variables, scratch};
use bounty_board_http::Route;
use bounty_board_update::FolderAccess;
use bounty_board_vault::KeyringBackend;
use bounty_board_windows::{Packaged, Registry, update};
use std::sync::Arc;

/// How a run reaches what is outside the app.
#[derive(Clone)]
pub struct Reach {
    /// How the client goes out: through the proxy the variables name, in a person's run.
    pub route: Route,
    /// Start at logon, the browsers, the installer's entry.
    pub registry: Arc<dyn Registry>,
    /// The credential store (`NoKeyring` is none at all: every secret fails to save, saying so).
    pub keyring: Arc<dyn KeyringBackend>,
    pub variables: Variables,
    /// How this copy was built and started.
    pub packaged: Packaged,
    /// Clavren's address.
    pub licence_server: String,
    /// The credential service, the AppUserModelID and its key: the user's, or a scratch PC's ([`scratch`]).
    pub names: Names,
}

impl Reach {
    /// The folder the installer put this copy in, when it is the installer's copy (it updates through the setup);
    /// `None` for a portable copy or a build from source, and for a copy installed where only an administrator can
    /// write: the setup installs for one user and never runs as an administrator, so that one is swapped as a portable
    /// copy is (docs/design-decisions.md, "Updates in protected folders go through one prompt"). Read from the registry this reach writes to.
    pub fn install_location(&self) -> Option<std::path::PathBuf> {
        let app = self
            .packaged
            .app_folder()
            .filter(|app| update::access(app) != FolderAccess::NeedsAdmin)?;
        bounty_board_windows::installed::install_location(
            self.registry.as_ref(),
            bounty_board_windows::installed::UNINSTALL_KEY,
            &app,
        )
    }

    /// Which build of a release this copy takes: the setup when the installer put it in place.
    pub fn build(&self) -> bounty_board_update::names::Build {
        if self.install_location().is_some() {
            bounty_board_update::names::Build::Setup
        } else {
            bounty_board_update::names::Build::Portable
        }
    }

    /// The real ones: the proxy variables, Windows' registry and Credential Manager, this process's environment. With
    /// the [`SCRATCH_PC_ENV`] set in the environment, the scratch PC's ones instead ([`Reach::on_system`]).
    #[cfg(windows)]
    pub fn system() -> Self {
        Self::on_system(Arc::new(|name: &str| std::env::var_os(name)))
    }

    /// The system's reach, the switch read from `variables`: a scratch registry, credential service and app id when
    /// it is set, else the user's own. The switch only isolates (see [`scratch`]), so this is the same in a release
    /// build.
    #[cfg(windows)]
    pub fn on_system(variables: Variables) -> Self {
        let (registry, names): (Arc<dyn Registry>, Names) = match scratch::switched(&variables) {
            Some(run) => (
                Arc::new(bounty_board_windows::registry::WinRegistry::scratch(
                    &scratch::registry_base(&run),
                )),
                Names::scratch(&run),
            ),
            None => (
                Arc::new(bounty_board_windows::registry::WinRegistry::new()),
                Names::real(),
            ),
        };
        Self {
            route: Route::Environment,
            registry,
            keyring: bounty_board_vault::keyring_choice(),
            variables,
            packaged: Packaged::detect(),
            licence_server: bounty_board_clavren::LICENCE_SERVER.to_owned(),
            names,
        }
    }
}
