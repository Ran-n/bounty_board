/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:06:44.120175
+ Revised: 	2026/12/15 19:09:10.867841
*/

//! The order an event page's fields are read in, as the Python app read them: the first unreadable field is the
//! one named, a hidden capacity's maximum is never read, and the formats (which can read the master data) are
//! named only once the fields before them were read. `goldens/json_numbers.json` holds every case to Python's.

use super::Answers;
use crate::details::TcgPlusEventDetails;
use bounty_board_stores::StoreEventDetailSource;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

#[test]
fn regression_the_master_data_is_not_read_for_a_page_that_cant_be_read() {
    // the formats were named, which can read the master data, before an unreadable count of applicants
    let page = r#"{"success": {"count_applicants": Infinity, "event": {"id": 5, "game_format_ids": [7]}}}"#;
    let site = Answers::new(page);
    let pages =
        TcgPlusEventDetails::at(site.clone(), "https://tcg.test/api", Arc::new(Instant::now));
    let refused = pages.details(5).expect_err("an infinite count");
    assert_eq!(
        refused.to_string(),
        "TCG+ event page: unreadable event (OverflowError('cannot convert float infinity to integer'))"
    );
    assert_eq!(site.master_reads.load(Ordering::SeqCst), 0);
    assert_eq!(
        *site.asked.lock().expect("asked"),
        ["https://tcg.test/api/user/event/5"]
    );
    assert!(!pages.reading_master());
}

#[test]
fn regression_a_hidden_capacity_is_never_read() {
    // the maximum of a hidden capacity was read anyway: an infinite one lost the whole page
    let page = r#"{"success": {"event": {"id": 5, "is_capacity_hidden": true, "max_join_count": Infinity}}}"#;
    let pages = TcgPlusEventDetails::at(
        Answers::new(page),
        "https://tcg.test/api",
        Arc::new(Instant::now),
    );
    let details = pages.details(5).expect("a page");
    assert_eq!(details.capacity, None);
}
