#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:25:38.311146
Revised: 2026/11/15 00:17:36.790091

Signed releases. The build signs the BLAKE3 digest of each release file (the 64 hex digits its ``.b3`` holds) with
the release's Ed25519 key and writes the signature to ``<file>.sig``: unpadded base64url and a newline. The app
checks that signature against the public keys pinned here (``TRUSTED_RELEASE_KEYS``) before it downloads a zip,
so a zip and checksum swapped together (both made by someone else) are still refused.

To rotate the key: ship a version that trusts both keys, then sign with the new one once that version is out.
"""

import base64
import re
from collections.abc import Mapping

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey

from bounty_board.adapters.ed25519_keys import public_keys
from bounty_board.domain.licence import b64encode

TRUSTED_RELEASE_KEYS = {"r1": "4hd_tVJxL6goNr6wvoLAJGRJ6xuvk46b6Q7t3erMR2s"}
"""The public keys release signatures are checked against, by key id; ``r1`` signs the releases from 2026-11-14."""
SIGNATURE_CHARS = 86
"""A signature is 64 bytes; unpadded base64url writes those as 86 characters (a padded one would be 88)."""
SIGNATURE_TEXT = re.compile(rb"[A-Za-z0-9_-]{%d}" % SIGNATURE_CHARS)


class SignatureError(ValueError):
    """A ``.sig`` that doesn't check out. The text says why; it is for the log, never the screen."""


def signature_file(key: Ed25519PrivateKey, digest: str) -> str:
    """The ``.sig`` text for ``digest`` (the hex digits of a ``.b3``), signed with ``key``."""
    return b64encode(key.sign(digest.encode("ascii"))) + "\n"


class ReleaseVerifier:
    def __init__(self, trusted_keys: Mapping[str, str]) -> None:
        """``trusted_keys``: base64url public keys by key id; raises ``ValueError`` when one isn't a key."""
        self._keys: tuple[Ed25519PublicKey, ...] = tuple(public_keys(trusted_keys).values())

    def check(self, digest: str, signature: bytes) -> None:
        """Return when ``signature`` (the bytes of a ``.sig``) is a signature of ``digest`` by one of the trusted
        keys; ``SignatureError`` saying why otherwise."""
        raw = _signature_bytes(signature)
        message = digest.encode("ascii")
        if not any(_verifies(key, raw, message) for key in self._keys):
            raise SignatureError("it doesn't match the checksum under any trusted key")


def _signature_bytes(data: bytes) -> bytes:
    """The 64 signature bytes in a ``.sig``'s content: 86 base64url characters, around optional whitespace."""
    text = data.strip()
    if SIGNATURE_TEXT.fullmatch(text) is None:
        raise SignatureError("it isn't an Ed25519 signature")
    return base64.urlsafe_b64decode(text + b"==")  # 86 characters take two of padding to decode: 64 bytes


def _verifies(key: Ed25519PublicKey, signature: bytes, message: bytes) -> bool:
    try:
        key.verify(signature, message)
    except InvalidSignature:
        return False
    return True
