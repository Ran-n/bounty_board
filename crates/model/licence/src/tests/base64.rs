/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.556887
+ Revised: 	2026/12/15 15:10:42.556887
*/

//! Ported from `tests/domain/test_licence.py`: unpadded base64url and the check message, pinned by Clavren's test
//! vectors.

use crate::base64url::{b64decode, b64encode};
use crate::claims::check_message;
use proptest::prelude::*;

#[test]
fn test_the_check_message_matches_the_vector() {
    let nonce: Vec<u8> = (0..32).collect();
    let message = check_message(
        "01900000-0000-7000-8000-000000000001",
        "01900000-0000-7000-8000-000000000002",
        &nonce,
    );
    assert_eq!(
        message,
        "clavren-check-v1\n01900000-0000-7000-8000-000000000001\n01900000-0000-7000-8000-000000000002\n\
         AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
    );
}

#[test]
fn test_base64url_is_unpadded_and_refuses_padding() {
    assert_eq!(b64encode(&[0xFB, 0xFF]), "-_8");
    assert_eq!(b64decode("-_8"), Some(vec![0xFB, 0xFF]));
    assert_eq!(b64decode("-_8="), None);
    assert_eq!(b64decode("A"), None);
    assert_eq!(b64decode("*-*-"), None);
}

#[test]
fn unit_python_leniency_is_kept() {
    assert_eq!(
        b64decode("AAAA****"),
        Some(vec![0, 0, 0]),
        "characters outside the alphabet are skipped"
    );
    assert_eq!(
        b64decode("+/8"),
        Some(vec![0xFB, 0xFF]),
        "the standard alphabet reads too"
    );
    assert_eq!(
        b64decode("AR"),
        Some(vec![1]),
        "the bits after the last byte are dropped"
    );
    assert_eq!(b64decode("\u{f1}AAA"), None, "only ASCII");
    assert_eq!(b64decode("AAAAA"), None, "one past a multiple of four");
}

proptest! {
    #[test]
    fn property_base64url_round_trips(data in proptest::collection::vec(any::<u8>(), 0..=64)) {
        prop_assert_eq!(b64decode(&b64encode(&data)), Some(data));
    }
}
