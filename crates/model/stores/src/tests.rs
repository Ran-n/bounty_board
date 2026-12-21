/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.052791
+ Revised: 	2026/12/20 15:29:46.419944
*/

//! The ported Python tests of the stores (`tests/domain/test_store_events.py` but its alert cases,
//! `test_store_event_details.py`, `tests/application/test_store_event_details.py`), case by case, plus the golden
//! that holds the tracked fields to the Python app's output and the tests of what the Python suite reached only
//! through other modules (the venue geocoding, the in-memory repositories, Python's number parsing).

mod details;
mod fakes;
mod geocode_venues;
mod goldens;
mod memory;
mod page_reads;
mod page_text;
mod pages;
mod store_events;
mod store_kinds;
