#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.541710
Revised: 2026/11/13 19:02:24.584162

``ZipDownloader``: a release's zip streamed, checked against its BLAKE3 file and unpacked, in that order, with
nothing partial left behind when any step fails (a cut download, a wrong checksum, zip slip, no executable,
the app shutting down).
"""

import io
import logging
import threading
import zipfile
import zlib
from pathlib import Path

import blake3
import httpx
import pytest
import respx

from bounty_board.adapters.update_download import CHUNK, ZipDownloader
from bounty_board.application.ports.updates import UpdateError, UpdateProblem
from tests.fakes import release

RELEASE = release("0.17.0")
ZIP_URL, B3_URL = RELEASE.zip_url, RELEASE.checksum_url


def make_zip(entries: dict[str, bytes] | None = None) -> bytes:
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as bundle:
        for name, content in (entries or {"bounty-board.exe": b"MZ", "data/app.so": b"x" * 5000}).items():
            bundle.writestr(name, content)
    return data.getvalue()


def checksum(content: bytes, name: str = "bounty-board-0.17.0-windows.zip") -> str:
    """The ``.b3`` file as ``scripts/build_windows.py`` writes it."""
    return f"{blake3.blake3(content).hexdigest()}  {name}\n"


def serve(content: bytes, b3: str | None = None, **headers) -> None:
    respx.get(B3_URL).respond(200, text=checksum(content) if b3 is None else b3)
    respx.get(ZIP_URL).respond(200, content=content, headers=headers)


@pytest.fixture
def downloader():
    with httpx.Client() as client:
        yield ZipDownloader(client)


@pytest.fixture
def target(tmp_path):
    return tmp_path / "updates" / "0.17.0"


def nothing_but(folder, *names):
    return sorted(p.name for p in folder.iterdir()) == sorted(names)


@respx.mock
def test_the_happy_path_unpacks_the_app_and_deletes_the_zip(downloader, target):
    serve(make_zip())
    folder = downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert folder == target / "app" and (folder / "bounty-board.exe").read_bytes() == b"MZ"
    assert (folder / "data" / "app.so").stat().st_size == 5000
    assert nothing_but(target, "app")


@respx.mock
def test_progress_is_reported_from_nothing_to_the_whole_size(downloader, target):
    content = make_zip({"bounty-board.exe": bytes(range(256)) * 1000})
    serve(content)
    seen = []
    downloader.download(RELEASE, target, lambda done, total: seen.append((done, total)), threading.Event())
    assert seen[0] == (0, len(content)) and seen[-1] == (len(content), len(content))
    assert [d for d, _ in seen] == sorted(d for d, _ in seen)


@respx.mock
def test_without_a_length_progress_has_no_total(downloader, target):
    content = make_zip()
    respx.get(B3_URL).respond(200, text=checksum(content))
    respx.get(ZIP_URL).mock(return_value=httpx.Response(200, stream=httpx.ByteStream(content)))
    seen = []
    downloader.download(RELEASE, target, lambda done, total: seen.append((done, total)), threading.Event())
    assert {total for _, total in seen} == {None} and seen[-1][0] == len(content)


@respx.mock
def test_a_checksum_mismatch_deletes_the_zip_and_logs_both_hashes(downloader, target, caplog):
    content = make_zip()
    serve(content, b3=checksum(b"something else"))
    with caplog.at_level(logging.WARNING), pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DAMAGED
    assert nothing_but(target)
    assert (
        blake3.blake3(content).hexdigest() in caplog.text
        and blake3.blake3(b"something else").hexdigest() in caplog.text
    )


@respx.mock
def test_a_changed_byte_is_caught_and_nothing_is_unpacked(downloader, target):
    content = make_zip()
    spoiled = content[:100] + bytes([content[100] ^ 1]) + content[101:]
    serve(spoiled, b3=checksum(content))
    with pytest.raises(UpdateError, match="damaged"):
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert not (target / "app").exists()


@respx.mock
def test_a_download_cut_short_is_refused(downloader, target):
    content = make_zip()
    respx.get(B3_URL).respond(200, text=checksum(content))
    respx.get(ZIP_URL).mock(
        return_value=httpx.Response(
            200, headers={"Content-Length": str(len(content) + 10)}, stream=httpx.ByteStream(content)
        )
    )
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.UNREACHABLE and nothing_but(target)


@respx.mock
@pytest.mark.parametrize(
    "name", ["../evil.txt", "app/../../evil.txt", "/abs.txt", "C:/Windows/evil.txt", "\\\\server\\x"]
)
def test_zip_slip_and_absolute_entries_are_refused_with_nothing_written_outside(downloader, target, tmp_path, name):
    serve(make_zip({"bounty-board.exe": b"MZ", name: b"gotcha"}))
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.UNSAFE
    assert not any(p.name == "evil.txt" for p in tmp_path.rglob("*")) and nothing_but(target)


@respx.mock
def test_a_zip_without_the_executable_is_refused(downloader, target):
    serve(make_zip({"readme.txt": b"hi", "sub/bounty-board.exe": b"MZ"}))
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.NO_EXE and nothing_but(target)


@respx.mock
def test_a_file_that_isnt_a_zip_is_damaged(downloader, target):
    serve(b"<html>error page</html>")
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DAMAGED and nothing_but(target)


@pytest.mark.regression
@pytest.mark.parametrize(
    "error",
    [
        zlib.error("invalid stored block lengths"),
        EOFError(),
        NotImplementedError("compression type 99"),
        RuntimeError("encrypted"),
    ],
)
@respx.mock
def test_a_zip_zipfile_cant_read_is_damaged_not_a_crash(downloader, target, monkeypatch, error):
    """``zipfile`` raises more than ``BadZipFile`` for an archive it can't read; those used to escape the downloader
    and crash its thread with the install left stuck."""
    serve(make_zip())

    def broken(*_args, **_kwargs):
        raise error

    monkeypatch.setattr(zipfile.ZipFile, "extract", broken)
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DAMAGED and nothing_but(target)


@respx.mock
def test_stopping_mid_download_leaves_no_partial_file(downloader, target):
    content = make_zip({"bounty-board.exe": b"x" * (CHUNK * 4)})
    serve(content)
    stop = threading.Event()

    def progress(done, _total):
        if done >= CHUNK:
            stop.set()

    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, progress, stop)
    assert raised.value.problem == UpdateProblem.CANCELLED and nothing_but(target)


@respx.mock
def test_an_unreadable_checksum_file_stops_before_the_download(downloader, target):
    respx.get(B3_URL).respond(200, text="not a hash\n")
    zip_route = respx.get(ZIP_URL).respond(200, content=make_zip())
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DAMAGED and not zip_route.called


@respx.mock
@pytest.mark.parametrize("missing", ["b3", "zip"])
def test_a_missing_file_is_unreachable(downloader, target, missing):
    content = make_zip()
    respx.get(B3_URL).respond(404 if missing == "b3" else 200, text=checksum(content))
    respx.get(ZIP_URL).respond(404 if missing == "zip" else 200, content=content)
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.UNREACHABLE and "HTTP 404" in raised.value.detail


@respx.mock
def test_being_offline_is_unreachable(downloader, target):
    respx.get(B3_URL).mock(side_effect=httpx.ConnectError("no route"))
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.UNREACHABLE


@respx.mock
def test_a_503_on_the_zip_is_tried_again(downloader, target, pauses):
    content = make_zip()
    respx.get(B3_URL).respond(200, text=checksum(content))
    respx.get(ZIP_URL).mock(side_effect=[httpx.Response(503), httpx.Response(200, content=content)])
    assert (downloader.download(RELEASE, target, lambda *_: None, threading.Event()) / "bounty-board.exe").exists()
    assert len(pauses) == 1


@respx.mock
def test_githubs_redirect_to_its_file_host_is_followed(downloader, target):
    content = make_zip()
    respx.get(B3_URL).respond(302, headers={"Location": "https://objects.test/b3"})
    respx.get("https://objects.test/b3").respond(200, text=checksum(content))
    respx.get(ZIP_URL).respond(302, headers={"Location": "https://objects.test/zip"})
    respx.get("https://objects.test/zip").respond(200, content=content)
    assert downloader.download(RELEASE, target, lambda *_: None, threading.Event()).name == "app"


@respx.mock
def test_a_folder_left_from_an_earlier_try_is_replaced(downloader, target):
    (target / "app").mkdir(parents=True)
    (target / "app" / "stale.dll").write_bytes(b"old")
    (target / "app.partial").mkdir()
    serve(make_zip())
    folder = downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert not (folder / "stale.dll").exists() and nothing_but(target, "app")


@respx.mock
def test_a_disk_that_refuses_the_write_is_a_disk_problem(downloader, target, monkeypatch):
    serve(make_zip())

    def refuse(self, *a, **k):
        raise OSError(28, "No space left on device")

    monkeypatch.setattr(Path, "open", refuse)
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DISK


def test_a_release_without_its_files_is_refused_at_once(downloader, target):
    with pytest.raises(UpdateError):
        downloader.download(release("0.17.0", installable=False), target, lambda *_: None, threading.Event())
    assert not target.exists()


@pytest.mark.regression
@pytest.mark.parametrize(
    "text",
    [checksum(b"abc"), checksum(b"abc").upper(), checksum(b"abc").rstrip("\n"), checksum(b"abc").replace("\n", "\r\n")],
)
@respx.mock
def test_the_b3_files_hash_and_name_format_parses(downloader, text):
    """``scripts/build_windows.py`` writes ``<hash>  <name>``, like ``b3sum``; only the hash counts."""
    respx.get(B3_URL).respond(200, text=text)
    assert downloader._expected_hash(B3_URL) == blake3.blake3(b"abc").hexdigest()


@respx.mock
def test_a_folder_windows_wont_create_is_a_disk_problem(downloader, target, monkeypatch):
    serve(make_zip())

    def refuse(self, *a, **k):
        raise PermissionError("denied")

    monkeypatch.setattr(Path, "mkdir", refuse)
    with pytest.raises(UpdateError) as raised:
        downloader.download(RELEASE, target, lambda *_: None, threading.Event())
    assert raised.value.problem == UpdateProblem.DISK


@respx.mock
def test_a_compressed_answer_has_no_total_to_hold_it_to(downloader, target):
    import gzip

    content = make_zip()
    respx.get(B3_URL).respond(200, text=checksum(content))
    respx.get(ZIP_URL).respond(200, content=gzip.compress(content), headers={"Content-Encoding": "gzip"})
    seen = []
    downloader.download(RELEASE, target, lambda done, total: seen.append(total), threading.Event())
    assert set(seen) == {None}


def test_a_leftover_that_wont_delete_is_logged_not_raised(tmp_path, monkeypatch, caplog):
    from bounty_board.adapters import update_download

    (tmp_path / "f").write_bytes(b"x")
    (tmp_path / "d").mkdir()

    def refuse(*a, **k):
        raise PermissionError("in use")

    monkeypatch.setattr(Path, "unlink", refuse)
    monkeypatch.setattr(update_download.shutil, "rmtree", refuse)
    with caplog.at_level(logging.WARNING):
        update_download._remove(tmp_path / "f")
        update_download._remove_tree(tmp_path / "d")
    assert caplog.text.count("could not delete") == 2


def test_removing_a_folder_that_isnt_there_is_quiet(tmp_path, caplog):
    from bounty_board.adapters import update_download

    update_download._remove_tree(tmp_path / "gone")
    assert caplog.text == ""
