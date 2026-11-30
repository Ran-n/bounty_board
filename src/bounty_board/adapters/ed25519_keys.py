#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:25:38.242016
Revised: 2026/11/15 00:17:34.125356

Ed25519 keys kept as text: unpadded base64url, the way every binary value of the protocol is written
(``domain.licence.b64encode``). Shared by the licence server's tokens (``clavren/crypto.py``) and the signed
releases (``release_signing.py``), so both read and refuse a key the same way.
"""

from collections.abc import Mapping

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

from bounty_board.domain.licence import b64decode, b64encode

KEY_BYTES = 32
"""An Ed25519 public or private key, as raw bytes."""


def public_keys(texts: Mapping[str, str]) -> dict[str, Ed25519PublicKey]:
    """The public keys written as ``texts`` (key id → base64url), by the same id; ``ValueError`` naming the id
    when one isn't a key."""
    keys: dict[str, Ed25519PublicKey] = {}
    for kid, text in texts.items():
        raw = b64decode(text)
        if raw is None or len(raw) != KEY_BYTES:
            raise ValueError(f"trusted key {kid} is not a 32-byte base64url Ed25519 key")
        keys[kid] = Ed25519PublicKey.from_public_bytes(raw)
    return keys


def private_key(text: str) -> Ed25519PrivateKey:
    """The private key written as ``text`` (its raw 32 bytes, base64url); ``ValueError`` when it isn't one. The
    error never includes the text itself."""
    raw = b64decode(text)
    if raw is None or len(raw) != KEY_BYTES:
        raise ValueError("not a 32-byte base64url Ed25519 private key")
    return Ed25519PrivateKey.from_private_bytes(raw)


def public_text(key: Ed25519PublicKey) -> str:
    """A public key as text, the form ``public_keys`` reads back."""
    return b64encode(key.public_bytes(Encoding.Raw, PublicFormat.Raw))
