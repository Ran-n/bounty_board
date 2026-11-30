#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:50:08.557396
Revised: 2026/11/15 00:18:26.643313

The desktop tests' fake update (``tests.desktop.world.HeldDownloader``), without a window: its release is signed with
the test key the harness passes in, and its download checks that signature the way the real downloader does, so a
release signed with another key is refused the same way. (The desktop tests themselves are ``-m desktop``.)
"""

import threading

import pytest
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from bounty_board.adapters.ed25519_keys import public_text
from bounty_board.adapters.release_signing import ReleaseVerifier
from bounty_board.application.ports.updates import UpdateError, UpdateProblem
from tests.desktop import world
from tests.fakes import release


def downloader_for(home, signer: Ed25519PrivateKey, trusted: Ed25519PrivateKey) -> world.HeldDownloader:
    verifier = ReleaseVerifier({world.TEST_KEY_ID: public_text(trusted.public_key())})
    return world.HeldDownloader(home, verifier, world.fake_signature(signer))


def test_the_fake_release_downloads_when_the_harness_key_signed_it(tmp_path):
    key = Ed25519PrivateKey.generate()
    (tmp_path / world.DOWNLOAD_FLAG).write_bytes(b"")  # nothing to hold for
    folder = downloader_for(tmp_path, key, key).download(
        release(world.UPDATE_VERSION), tmp_path / "99.0.0", lambda *_: None, threading.Event()
    )
    assert (folder / "bounty-board.exe").read_bytes() == b"MZ new"


def test_a_fake_release_signed_by_another_key_is_refused_before_anything_is_unpacked(tmp_path):
    key, other = Ed25519PrivateKey.generate(), Ed25519PrivateKey.generate()
    (tmp_path / world.DOWNLOAD_FLAG).write_bytes(b"")
    with pytest.raises(UpdateError) as raised:
        downloader_for(tmp_path, other, key).download(
            release(world.UPDATE_VERSION), tmp_path / "99.0.0", lambda *_: None, threading.Event()
        )
    assert raised.value.problem == UpdateProblem.UNSIGNED
    assert not (tmp_path / "99.0.0").exists()
