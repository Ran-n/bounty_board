/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.594090
+ Revised: 	2026/12/20 13:05:18.154130
*/

//! The ported Python tests of the base (`tests/domain/test_dates.py`, `test_diff.py`, `test_events.py`,
//! `test_geo.py`, `test_pricing.py`, `test_web_links.py`, `tests/application/test_failures.py`,
//! `test_fan_out.py`), case by case, plus the goldens that hold the hand-ported rules to the Python app's output
//! and the tests of what the Python suite reached only through other modules.

mod barrier;
mod dates;
mod diff;
mod diff_editions;
mod enlarged;
mod events;
mod failures;
mod fan_out;
mod goldens;
mod line_edit;
mod log_capture;
mod option_filter;
mod pictures;
mod pricing;
mod python_json;
mod python_numbers;
mod python_repr;
mod python_values;
mod selection;
mod store;
mod text;
mod web_links;
mod words;
