/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:55:18.742332
+ Revised: 	2026/12/15 18:55:18.742332
*/

//! What a test captured with `logs_at`, read back line by line as Python's `caplog.records` would hold it: the
//! level, the logger (tracing's target) and the whole message, from every target.

/// One logged line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) level: String,
    pub(super) target: String,
    pub(super) message: String,
}

/// Every line `logs_at` captured (`<time> <LEVEL> <target>: <message>`), from every target.
pub(super) fn all_records(logged: &str) -> Vec<Record> {
    logged
        .lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once(' ')?;
            let (level, rest) = rest.trim_start().split_once(' ')?;
            let (target, message) = rest.split_once(": ")?;
            Some(Record {
                level: level.to_owned(),
                target: target.to_owned(),
                message: message.to_owned(),
            })
        })
        .collect()
}

/// Every message captured, whole (`caplog.messages`).
pub(super) fn messages(logged: &str) -> Vec<String> {
    all_records(logged)
        .into_iter()
        .map(|record| record.message)
        .collect()
}

#[test]
fn unit_a_captured_line_reads_back_as_its_level_target_and_message() {
    let logged =
        "2026-12-15T10:00:00.000001Z  WARN bounty_board::site: fetching a: b failed\nnot a line\n";
    let expected = Record {
        level: "WARN".to_owned(),
        target: "bounty_board::site".to_owned(),
        message: "fetching a: b failed".to_owned(),
    };
    assert_eq!(all_records(logged), [expected]);
    assert_eq!(messages(logged), ["fetching a: b failed"]);
}
