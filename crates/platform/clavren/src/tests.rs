/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:45.133068
+ Revised: 	2026/12/15 15:10:45.133068
*/

//! The ported Python tests of the Clavren adapters (`tests/adapters/test_clavren.py`, `test_live_clavren.py`):
//! Ed25519 tokens checked against the trusted keys, the licence file protected with the real Windows DPAPI, and
//! the HTTPS API against a local server; then the licence wired to all three.

mod crypto;
mod live;
mod local_server;
mod server;
mod store;
#[cfg(windows)]
mod wired;
