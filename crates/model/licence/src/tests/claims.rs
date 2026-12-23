/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.709203
+ Revised: 	2026/12/15 15:10:42.709203
*/

//! Ported from `tests/domain/test_licence.py`: what a token carries, read without checking its signature, and
//! what the app may do with each status.

use crate::base64url::b64encode;
use crate::claims::unverified_claims;
use crate::status::{LicenceKind, LicenceStatus, Refusal};
use serde_json::{Value, json};

fn token(claims: &Value) -> String {
    format!(
        "{}.{}.sig",
        b64encode(b"{}"),
        b64encode(claims.to_string().as_bytes())
    )
}

fn claims() -> Value {
    json!({"aud": "bounty-board", "act": "a", "dev": "d", "iat": 10, "exp": 20})
}

fn with(name: &str, value: Value) -> Value {
    let mut claims = claims();
    claims[name] = value;
    claims
}

#[test]
fn test_unverified_claims_reads_what_the_token_carries() {
    let mut carried = with("lic_exp", json!(15));
    carried["test"] = json!(true);
    let claims = unverified_claims(&token(&carried)).expect("claims");
    assert_eq!(
        (
            claims.aud.as_str(),
            claims.act.as_str(),
            claims.iat,
            claims.exp,
            claims.lic_exp,
            claims.test
        ),
        ("bounty-board", "a", 10, 20, Some(15), true)
    );
}

#[test]
fn test_a_test_claim_only_counts_when_it_is_true() {
    assert!(
        !unverified_claims(&token(&with("test", json!("yes"))))
            .expect("claims")
            .test
    );
    assert_eq!(
        unverified_claims(&token(&claims()))
            .expect("claims")
            .lic_exp,
        None
    );
}

#[test]
fn test_anything_else_is_no_claims() {
    let mut without_act = claims();
    without_act
        .as_object_mut()
        .expect("an object")
        .remove("act");
    let tokens = [
        "not a token".to_owned(),
        "a.b".to_owned(),
        "a.!!!.c".to_owned(),
        format!("a.{}.c", b64encode(b"[1]")),
        token(&with("iat", json!("10"))),
        token(&with("exp", json!(true))),
        token(&without_act),
        format!("a.{}.c", b64encode(b"not json")),
    ];
    for token in tokens {
        assert_eq!(unverified_claims(&token), None, "{token}");
    }
}

#[test]
fn test_only_licensed_runs() {
    assert!(LicenceStatus::of(LicenceKind::Licensed).licensed());
    let others = LicenceKind::ALL
        .into_iter()
        .filter(|kind| *kind != LicenceKind::Licensed);
    assert!(
        !others
            .into_iter()
            .any(|kind| LicenceStatus::of(kind).licensed())
    );
}

#[test]
fn unit_kinds_and_refusals_keep_the_python_names() {
    let names: Vec<String> = LicenceKind::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(
        names,
        [
            "licensed",
            "needs_activation",
            "invalid_key",
            "already_activated_elsewhere",
            "revoked",
            "expired",
            "product_unavailable",
            "needs_check",
            "rate_limited",
            "unreachable"
        ]
    );
    for refusal in [
        Refusal::Revoked,
        Refusal::Expired,
        Refusal::ProductUnavailable,
    ] {
        assert_eq!(Refusal::from_name(&refusal.to_string()), Some(refusal));
        assert_eq!(refusal.kind().as_str(), refusal.as_str());
    }
    assert_eq!(Refusal::from_name("licensed"), None);
}

#[test]
fn unit_a_time_past_what_a_moment_can_hold_is_held_to_it() {
    use crate::claims::from_timestamp;
    use jiff::Timestamp;
    assert_eq!(from_timestamp(i64::MAX), Timestamp::MAX);
    assert_eq!(from_timestamp(i64::MIN), Timestamp::MIN);
    assert_eq!(from_timestamp(0), Timestamp::UNIX_EPOCH);
}

#[test]
fn unit_an_answer_gives_only_non_empty_text() {
    use crate::ports::ServerAnswer;
    let answer = ServerAnswer {
        status: 200,
        body: json!({"token": "t", "empty": "", "number": 5})
            .as_object()
            .cloned(),
        retry_after: None,
    };
    assert_eq!(answer.text("token"), Some("t"));
    assert_eq!(
        (
            answer.text("empty"),
            answer.text("number"),
            answer.text("missing")
        ),
        (None, None, None)
    );
    assert_eq!(
        ServerAnswer {
            body: None,
            ..answer
        }
        .text("token"),
        None
    );
}
