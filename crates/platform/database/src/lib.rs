/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.621345
+ Revised: 	2026/12/22 18:28:16.314859
*/

//! The SQLite database (`rusqlite`): the schema, its migrations, the hand-over from the Python app's last Alembic
//! revision, and every repository the model's ports ask for.
//!
//! [`Database::open`] opens (or creates) the file and brings its schema up to date; it is the
//! `UnitOfWorkFactory` the use cases begin their [`Work`] from. One `Work` is one transaction over every
//! repository: it implements each repository trait of the model crates and each accessor (`events()`,
//! `players()`…) hands back the work itself.

mod database;
mod errors;
mod migrate;
mod repositories;
mod time;
mod work;
mod zones;

#[cfg(test)]
mod tests;

pub use database::Database;
pub use errors::OpenError;
pub use migrate::{HANDOVER_REVISION, SCHEMA_VERSION, TAKEN_OVER_REVISIONS};
pub use work::Work;
