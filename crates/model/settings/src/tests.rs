/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.491946
+ Revised: 	2026/12/21 21:09:14.499595
*/

//! The ported Python tests of the settings (`tests/domain/test_preferences.py`,
//! `tests/adapters/test_settings_golden.py`, `test_settings_json.py`, `test_settings_json_robustness.py`,
//! `test_settings_writer.py`, `tests/application/test_browsers.py`), case by case, and the tests of what the
//! Python suite reached only through other modules (start at logon, the vault names, the fakes), and of the floats
//! JSON can't hold (`NaN`, `Infinity`), which Python writes and reads back bare.

mod browsers;
mod choices;
mod disk;
mod every_setting;
mod golden;
mod golden_reading;
mod json_file;
mod placement;
mod preferences;
mod python_floats;
mod robustness;
mod startup;
mod writer;
