/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.623510
+ Revised: 	2026/12/15 16:22:10.438532
*/

//! Ported from `tests/adapters/test_clavren.py`, "crypto": the device hash, the shipped keys, signatures, and
//! every token the app can't run on.

use crate::crypto::{Ed25519Crypto, TRUSTED_KEYS};
use crate::keys::{private_key, public_keys, public_text};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_licence::testing::{FakeClavren, fresh_seed};
use bounty_board_licence::{LicenceCrypto, b64encode};
use ed25519_dalek::{SigningKey, Verifier, VerifyingKey};
use serde_json::{Value, json};
use std::sync::Arc;

fn now() -> i64 {
    start().as_second()
}

fn claims() -> Value {
    json!({"aud": "bounty-board", "act": "a", "dev": "d", "iat": now(), "exp": now() + 100, "sub": "s", "jti": "j"})
}

fn clavren() -> FakeClavren {
    FakeClavren::new(Arc::new(FakeClock::new(start())))
}

/// Real crypto trusting the fake server's key.
fn crypto_of(clavren: &FakeClavren) -> Ed25519Crypto {
    Ed25519Crypto::trusting(&[(clavren.kid(), &clavren.public_key())]).expect("a key")
}

#[test]
fn test_the_device_hash_matches_clavrens_vector() {
    let crypto = Ed25519Crypto::shipped().expect("the shipped keys");
    assert_eq!(
        crypto.device_hash(&[0; 32]),
        "KtqDwYGaU3La4SOPwd7RI8gQT9qhWGKq7mlCihgg_No"
    );
}

#[test]
fn test_the_shipped_keys_are_the_servers_v1_and_v2() {
    let kids: Vec<&str> = TRUSTED_KEYS.iter().map(|(kid, _)| *kid).collect();
    assert_eq!(kids, ["v1", "v2"]);
    assert!(Ed25519Crypto::shipped().is_ok(), "every one is a valid key");
}

#[test]
fn test_a_trusted_key_that_isnt_one_is_refused() {
    for text in [
        "short".to_owned(),
        format!("{}=", "A".repeat(44)),
        b64encode(&[0; 31]),
    ] {
        let error = Ed25519Crypto::trusting(&[("v1", &text)])
            .err()
            .expect("refused");
        assert!(error.to_string().contains("trusted key v1"), "{error}");
    }
}

#[test]
fn regression_32_bytes_off_the_curve_load_but_verify_nothing() {
    // The Python app's `cryptography` loads any 32 bytes as a public key; one off the curve (y = 2 has no x)
    // fails only when a token is verified with it, as a wrong signature.
    let mut off_curve = [0; 32];
    off_curve[0] = 2;
    assert!(VerifyingKey::from_bytes(&off_curve).is_err(), "not a point");
    let clavren = clavren();
    let crypto =
        Ed25519Crypto::trusting(&[(clavren.kid(), &b64encode(&off_curve))]).expect("loaded");
    let error = crypto
        .verify_token(&clavren.sign(&claims()), "bounty-board", now())
        .expect_err("refused");
    assert_eq!(error.to_string(), "the token's signature is wrong");
}

#[test]
fn test_a_signature_made_with_the_device_key_verifies() {
    let crypto = Ed25519Crypto::shipped().expect("the shipped keys");
    let seed = crypto.new_device_key().expect("random bytes");
    assert_ne!(seed, crypto.new_device_key().expect("random bytes"));
    let public = crypto.public_key(&seed);
    let signature = crypto.sign(&seed, b"message");
    let key = VerifyingKey::from_bytes(&public).expect("a public key");
    key.verify(
        b"message",
        &ed25519_dalek::Signature::from_bytes(&signature),
    )
    .expect("it verifies");
}

#[test]
fn test_a_good_token_gives_its_claims() {
    let clavren = clavren();
    let mut test = claims();
    test["test"] = json!(true);
    let claims = crypto_of(&clavren)
        .verify_token(&clavren.sign(&test), "bounty-board", now())
        .expect("claims");
    assert!(claims.act == "a" && claims.test);
}

fn with_header(clavren: &FakeClavren, header: &Value) -> String {
    let token = clavren.sign(&claims());
    let payload = token.split('.').nth(1).expect("a payload");
    let part = b64encode(header.to_string().as_bytes());
    let signature = ed25519_dalek::Signer::sign(
        clavren.signing_key(),
        format!("{part}.{payload}").as_bytes(),
    );
    format!("{part}.{payload}.{}", b64encode(&signature.to_bytes()))
}

fn changed(name: &str, value: Value) -> Value {
    let mut claims = claims();
    claims[name] = value;
    claims
}

type Make = fn(&FakeClavren) -> String;

/// Tokens the app can't run on, and why (a word of the error).
fn unusable() -> [(Make, &'static str); 10] {
    [
        (|_| "a.b".to_owned(), "malformed"),
        (|_| "!!.b.c".to_owned(), "malformed"),
        (
            |c| with_header(c, &json!({"alg": "HS256", "typ": "JWT", "kid": "test"})),
            "malformed",
        ),
        (
            |c| with_header(c, &json!({"alg": "EdDSA", "typ": "JWS", "kid": "test"})),
            "malformed",
        ),
        (
            |c| with_header(c, &json!({"alg": "EdDSA", "typ": "JWT", "kid": "v1"})),
            "doesn't trust",
        ),
        (
            |c| {
                format!(
                    "{}.AAAA",
                    c.sign(&claims()).rsplit_once('.').expect("parts").0
                )
            },
            "malformed",
        ),
        (
            |c| c.sign_as(&claims(), c.kid(), &SigningKey::from_bytes(&fresh_seed())),
            "signature is wrong",
        ),
        (
            |c| c.sign(&changed("aud", json!("avalio-lite"))),
            "another product",
        ),
        (|c| c.sign(&changed("exp", json!(now()))), "expired"),
        (|c| c.sign(&changed("iat", json!("now"))), "malformed"),
    ]
}

#[test]
fn test_a_token_the_app_cant_run_on_is_refused() {
    let clavren = clavren();
    for (make, reason) in unusable() {
        let token = make(&clavren);
        let error = crypto_of(&clavren)
            .verify_token(&token, "bounty-board", now())
            .expect_err("refused");
        assert!(error.to_string().contains(reason), "{token}: {error}");
    }
}

#[test]
fn regression_a_key_id_that_isnt_text_is_untrusted_not_a_crash() {
    // A list or object as `kid` used to raise TypeError (unhashable) out of the lookup, which the licence check
    // doesn't expect from a token.
    let clavren = clavren();
    for kid in [json!(["v1"]), json!({"k": 1}), json!(1), Value::Null] {
        let token = with_header(&clavren, &json!({"alg": "EdDSA", "typ": "JWT", "kid": kid}));
        let error = crypto_of(&clavren)
            .verify_token(&token, "x", now())
            .expect_err("refused");
        assert!(
            error.to_string().contains("doesn't trust"),
            "{kid}: {error}"
        );
    }
}

#[test]
fn unit_keys_kept_as_text_read_back() {
    let key = SigningKey::from_bytes(&fresh_seed());
    let text = public_text(&key.verifying_key());
    let keys = public_keys(&[("k", &text)]).expect("a key");
    assert_eq!(keys["k"].as_bytes(), key.verifying_key().as_bytes());
    let private = private_key(&b64encode(&key.to_bytes())).expect("a private key");
    assert_eq!(private.to_bytes(), key.to_bytes());
    let secret = b64encode(&[7; 31]);
    let error = private_key(&secret).expect_err("refused");
    assert!(
        !error.to_string().contains(&secret),
        "the text is never shown: {error}"
    );
}

/// A random source that always fails, as a broken system's does.
fn no_random(_: &mut [u8]) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}

#[test]
fn regression_a_failing_random_source_is_an_error_not_a_panic() {
    // The Python app's `secrets.token_bytes` raised; the port panicked instead until 2026-12-15.
    let crypto = Ed25519Crypto::shipped()
        .expect("the shipped keys")
        .with_random(no_random);
    let error = crypto.new_device_key().expect_err("no random bytes");
    assert!(
        error.to_string().starts_with("no random bytes: "),
        "{error}"
    );
}
