/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:16.490192
+ Revised: 	2026/12/21 01:39:36.799222
*/

//! The ported Python tests of the events (`tests/domain/test_registration.py`, `test_calendar.py`,
//! `test_prizes.py`, `test_phone_countries.py`, `test_world_regions.py`, the registration case of
//! `test_dates.py`, `tests/application/test_prize_pictures.py`), case by case, the goldens that hold the
//! hand-ported rules to the Python app's output, and the tests of the fakes.

mod barrier;
mod calendar;
mod fakes;
mod goldens;
mod phone_countries;
mod prize_pictures;
mod prizes;
mod registration;
mod tournament_list;
mod world_regions;
