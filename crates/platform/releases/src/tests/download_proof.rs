/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.306486
+ Revised: 	2026/12/20 01:11:57.278749
*/

//! `HttpDownloader`'s proof: a release's `.b3` read first, its `.minisig` checked against the release keys
//! before the build is asked for at all, and the build held to both once it is in (`tests/adapters/
//! test_update_download.py`, the checksum and signature cases).

use super::{
    client,
    release_world::{B3, BUILD, SIG, World, checksum, nothing_but, program, signed, signed_with},
};
use crate::files::HttpDownloader;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, refused_url};
use bounty_board_update::{
    UpdateProblem,
    download::MAX_SMALL_BYTES,
    names::EXECUTABLE,
    signature::encode,
    testing::{Files, release_with},
};
use tracing::Level;

/// Another key's secret half, nobody trusts.
fn stranger() -> String {
    encode(&[9_u8; 32])
}

#[test]
fn test_a_checksum_mismatch_deletes_the_zip_and_logs_both_hashes() {
    let world = World::new();
    let content = program();
    let b3 = checksum(b"something else");
    world.serve_files(&b3, &signed(&b3, &content), Reply::ok(&content));
    let (error, logs) = logs_at(Level::WARN, || world.fetch().unwrap_err());
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(nothing_but(&world.target(), &[]));
    assert!(
        logs.contains(blake3::hash(&content).to_hex().as_str()),
        "{logs}"
    );
    assert!(
        logs.contains(blake3::hash(b"something else").to_hex().as_str()),
        "{logs}"
    );
}

#[test]
fn test_a_changed_byte_is_caught_and_nothing_is_unpacked() {
    let world = World::new();
    let content = program();
    let mut spoiled = content.clone();
    spoiled[100] ^= 1;
    let b3 = checksum(&content);
    world.serve_files(&b3, &signed(&b3, &content), Reply::ok(&spoiled));
    let error = world.fetch().unwrap_err();
    assert!(error.to_string().contains("damaged"), "{error}");
    assert!(!world.target().join(EXECUTABLE).exists());
}

#[test]
fn test_a_file_that_isnt_a_zip_is_damaged() {
    // The Rust build is one program, not a zip: what isn't a Windows program is damaged, even signed.
    let world = World::new();
    world.serve(b"<html>error page</html>");
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(error.detail.contains("is not a Windows program"), "{error}");
    assert!(nothing_but(&world.target(), &[]));
}

#[test]
fn test_an_unreadable_checksum_file_stops_before_the_download() {
    let world = World::new();
    world.serve_files(
        "not a hash\n",
        &signed("not a hash\n", &program()),
        Reply::ok(program()),
    );
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(!world.build_asked());
}

#[test]
fn test_an_empty_or_huge_checksum_file_is_damaged() {
    let huge = "x".repeat(MAX_SMALL_BYTES as usize + 1);
    for text in ["", "\n", huge.as_str()] {
        let world = World::new();
        // The signature is never read: the checksum is refused first.
        world.serve_files(text, "", Reply::ok(program()));
        let error = world.fetch().unwrap_err();
        assert_eq!(
            error.problem,
            UpdateProblem::Damaged,
            "{text:.10?}: {error}"
        );
        assert!(
            !world.build_asked() && world.server.count(SIG) == 0,
            "{text:.10?}"
        );
    }
}

#[test]
fn test_the_b3_files_hash_and_name_format_parses() {
    // The release workflow writes `<hash>  <name>`, like `b3sum`; only the hash counts, whatever its case or line end.
    let content = program();
    let plain = checksum(&content);
    let variants = [
        plain.clone(),
        plain.to_uppercase(),
        plain.trim_end_matches('\n').to_owned(),
        plain.replace('\n', "\r\n"),
    ];
    for text in variants {
        let world = World::new();
        world.serve_files(&text, &signed(&plain, &content), Reply::ok(&content));
        assert!(world.fetch().is_ok(), "{text:?}");
    }
}

#[test]
fn test_a_release_without_a_signature_is_refused_before_the_zip_is_requested() {
    let world = World::new();
    world.serve(&program());
    let mut release = world.release();
    release.signature_url = release_with("0.17.0", Files::Unsigned).signature_url;
    let (error, logs) = logs_at(Level::WARN, || world.fetch_release(&release).unwrap_err());
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(error.detail.contains("no .minisig file"), "{error}");
    assert!(!world.build_asked() && !world.target().exists());
    assert!(logs.contains("refusing version 0.17.0"), "{logs}");
}

#[test]
fn test_an_unreadable_signature_is_refused_before_the_zip_is_requested() {
    let oversized = "x".repeat(MAX_SMALL_BYTES as usize * 3);
    let wrong_bytes = "A".repeat(86);
    let cases: [&[u8]; 6] = [
        b"",
        b"\n",
        b"not a signature",
        wrong_bytes.as_bytes(),
        &[0xff; 86],
        oversized.as_bytes(),
    ];
    for signature in cases {
        let world = World::new();
        let content = program();
        world.serve_files(&checksum(&content), "", Reply::ok(&content));
        world.server.route(SIG, vec![Reply::ok(signature)]);
        let (error, logs) = logs_at(Level::WARN, || world.fetch().unwrap_err());
        assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
        assert!(!world.build_asked() && !world.target().exists());
        assert!(logs.contains("refusing version 0.17.0"), "{logs}");
    }
}

#[test]
fn test_a_signature_by_a_key_nobody_trusts_is_refused_before_the_zip() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    world.serve_files(
        &b3,
        &signed_with(&stranger(), &b3, &content),
        Reply::ok(&content),
    );
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(error.detail.contains("under any trusted key"), "{error}");
    assert!(!world.build_asked());
}

#[test]
fn test_a_signature_of_another_checksum_is_refused_before_the_zip() {
    let world = World::new();
    let content = program();
    let other = checksum(b"another release");
    world.serve_files(
        &checksum(&content),
        &signed(&other, b"another release"),
        Reply::ok(&content),
    );
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(!world.build_asked());
}

#[test]
fn test_a_signature_is_checked_against_the_checksum_it_came_with_not_the_zip() {
    // A build swapped for another (with its checksum) is refused by the signature, before a byte of it is read.
    let world = World::new();
    let genuine = program();
    let forged = b"MZ evil".to_vec();
    world.serve_files(
        &checksum(&forged),
        &signed(&checksum(&genuine), &genuine),
        Reply::ok(&forged),
    );
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(!world.build_asked());
}

#[test]
fn test_the_build_is_refused_when_its_bytes_are_not_the_ones_signed() {
    // The `.b3` and the comment agree, but the build's bytes aren't those the release key signed.
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    world.serve_files(&b3, &signed(&b3, b"MZ other bytes"), Reply::ok(&content));
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(
        error.detail.contains("isn't the file its signature covers"),
        "{error}"
    );
    assert!(nothing_but(&world.target(), &[]));
}

#[test]
fn test_an_unreachable_signature_is_unreachable_and_the_zip_is_not_requested() {
    for status in [404, 503] {
        let world = World::new();
        world.serve(&program());
        world.server.route(SIG, vec![Reply::status(status)]);
        let error = world.fetch().unwrap_err();
        assert_eq!(
            error.problem,
            UpdateProblem::Unreachable,
            "{status}: {error}"
        );
        assert!(!world.build_asked(), "{status}");
    }
}

#[test]
fn test_an_offline_signature_is_unreachable() {
    let world = World::new();
    world.serve(&program());
    let mut release = world.release();
    release.signature_url = Some(refused_url(SIG));
    let error = world.fetch_release(&release).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable, "{error}");
    assert!(!world.build_asked());
}

#[test]
fn test_a_signed_release_downloads_and_unpacks() {
    let world = World::new();
    world.serve(&program());
    assert_eq!(std::fs::read(world.fetch().unwrap()).unwrap(), program());
    assert_eq!(world.server.count(BUILD), 1);
    assert_eq!(world.server.count(B3), 1);
}

#[test]
fn test_a_downloader_trusting_no_key_refuses_every_release() {
    let world = World::with(HttpDownloader::new(client(), Vec::new()));
    world.serve(&program());
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(!world.build_asked());
}
