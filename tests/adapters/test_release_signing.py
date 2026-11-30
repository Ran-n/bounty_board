#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:25:38.376034
Revised: 2026/11/15 00:18:09.308929

``adapters.release_signing``: a release's ``.sig`` is an Ed25519 signature of the digest in its ``.b3``. The
verifier accepts it only under a key it trusts, and refuses a missing, malformed, oversized, foreign or tampered
one with a ``SignatureError``; the build's ``signature_file`` writes what the verifier reads. The shared key helpers
(``adapters.ed25519_keys``) read and refuse keys the same way for the licence server.
"""

import base64

import blake3
import pytest
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat

from bounty_board.adapters.ed25519_keys import private_key, public_keys, public_text
from bounty_board.adapters.release_signing import (
    TRUSTED_RELEASE_KEYS,
    ReleaseVerifier,
    SignatureError,
    signature_file,
)
from bounty_board.domain.licence import b64encode

KEY = Ed25519PrivateKey.generate()
OTHER = Ed25519PrivateKey.generate()
DIGEST = blake3.blake3(b"a release").hexdigest()
TRUSTED = {"test": public_text(KEY.public_key())}


def sig(key: Ed25519PrivateKey = KEY, digest: str = DIGEST) -> bytes:
    """The ``.sig`` bytes the build would write for ``digest``."""
    return signature_file(key, digest).encode("ascii")


@pytest.fixture
def verifier() -> ReleaseVerifier:
    return ReleaseVerifier(TRUSTED)


def test_the_pinned_release_key_is_a_valid_public_key():
    assert set(TRUSTED_RELEASE_KEYS) == {"r1"}
    assert len(public_keys(TRUSTED_RELEASE_KEYS)) == 1
    assert TRUSTED_RELEASE_KEYS["r1"] == "4hd_tVJxL6goNr6wvoLAJGRJ6xuvk46b6Q7t3erMR2s"


def test_the_sig_file_is_the_signature_in_unpadded_base64url_and_a_newline():
    text = signature_file(KEY, DIGEST)
    assert text.endswith("\n") and len(text) == 87 and "=" not in text
    KEY.public_key().verify(base64.urlsafe_b64decode(text.strip() + "=="), DIGEST.encode("ascii"))


def test_a_signature_of_the_digest_by_a_trusted_key_is_accepted(verifier):
    verifier.check(DIGEST, sig())


def test_surrounding_whitespace_around_the_signature_is_fine(verifier):
    verifier.check(DIGEST, b"  " + sig().strip() + b"\r\n")


def test_a_signature_by_a_key_nobody_trusts_is_refused(verifier):
    with pytest.raises(SignatureError, match="under any trusted key"):
        verifier.check(DIGEST, sig(OTHER))


def test_a_signature_of_another_digest_is_refused(verifier):
    with pytest.raises(SignatureError, match="under any trusted key"):
        verifier.check(DIGEST, sig(digest=blake3.blake3(b"tampered").hexdigest()))


def test_a_signature_is_accepted_under_any_one_of_several_trusted_keys():
    verifier = ReleaseVerifier({"old": public_text(OTHER.public_key()), "new": public_text(KEY.public_key())})
    verifier.check(DIGEST, sig())


def test_no_trusted_key_at_all_refuses_everything():
    with pytest.raises(SignatureError):
        ReleaseVerifier({}).check(DIGEST, sig())


@pytest.mark.parametrize(
    "data",
    [
        b"",
        b"\n",
        b"not a signature",
        b"A" * 85 + b"\n",
        b"A" * 87,
        b"A" * 85 + b"!",
        b"\xff" * 86,
        b"=" * 86,
        sig()[:-2],
        sig() * 50,
    ],
    ids=[
        "empty",
        "newline only",
        "text",
        "one short",
        "one long",
        "bad character",
        "not ascii",
        "padding",
        "cut short",
        "oversized",
    ],
)
def test_a_malformed_or_oversized_sig_is_refused_before_any_key_is_tried(verifier, data):
    with pytest.raises(SignatureError, match="isn't an Ed25519 signature"):
        verifier.check(DIGEST, data)


def test_a_trusted_key_that_isnt_a_key_is_refused_at_construction():
    with pytest.raises(ValueError, match="trusted key r1"):
        ReleaseVerifier({"r1": "short"})


def test_ed25519_signatures_are_deterministic_and_depend_on_the_key():
    assert signature_file(KEY, DIGEST) == signature_file(KEY, DIGEST)
    assert signature_file(KEY, DIGEST) != signature_file(OTHER, DIGEST)


def test_a_private_key_text_reads_back_to_the_same_key():
    raw = KEY.private_bytes(Encoding.Raw, PrivateFormat.Raw, NoEncryption())
    restored = private_key(b64encode(raw))
    assert public_text(restored.public_key()) == public_text(KEY.public_key())


@pytest.mark.parametrize("text", ["", "short", b64encode(bytes(31)), b64encode(bytes(33)), "A" * 44 + "="])
def test_a_private_key_text_that_isnt_one_is_refused_without_echoing_it(text):
    with pytest.raises(ValueError) as raised:
        private_key(text)
    assert str(raised.value) == "not a 32-byte base64url Ed25519 private key"
