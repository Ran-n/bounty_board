/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 01:19:58.868392
+ Revised: 	2026/12/22 02:51:42.715431
*/

//! The app's Windows identity, shared by the window and its toasts.

/// The AppUserModelID Windows groups the window under and shows toasts as.
pub const APP_USER_MODEL_ID: &str = "com.breren.BountyBoard";

/// The AppUserModelID a scratch PC registers and sends its toasts as: the test id, never the user's own.
pub const TEST_APP_USER_MODEL_ID: &str = "com.breren.BountyBoard.test";

/// The environment variable that takes a person's run under test off the user's own places: its value is the run's
/// name, and the run then keeps its registry, its credential service and its toasts' identity on a scratch PC (see
/// `composition::real`). It only isolates: it narrows what a run reaches and never widens it, so honouring it in a
/// release build is safe.
pub const SCRATCH_PC_ENV: &str = "BOUNTY_BOARD_SCRATCH_PC";

/// Where a scratch PC's registry lives under `HKEY_CURRENT_USER`: `<root>\<run>`, deleted with the run.
pub const SCRATCH_REGISTRY_ROOT: &str = r"Software\BountyBoardTests";

/// The credential service prefix of a scratch PC: `bounty_board-test-<run>`, never the app's `bounty_board`.
pub const SCRATCH_SERVICE_PREFIX: &str = "bounty_board-test-";
