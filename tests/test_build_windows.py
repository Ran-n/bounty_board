#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:59:13.261363
Revised: 2026/12/21 16:33:49.724725

``scripts/build_windows.py``: the shipped interpreter matches the bundled
Python, the zip holds the build folder with forward-slash names and a b3sum
checksum, the installer is compiled by Inno Setup from the same files with a
checksum of its own, and the build group always leaves ``.venv`` again. Each file has a ``.sig`` that verifies
with the pinned release keys, and a build without a readable signing key stops before Flet runs.
(``tests/test_installer.py`` compiles and runs the real installer.)
"""

import importlib.metadata
import importlib.util
import subprocess
import sys
import zipfile
from pathlib import Path

import blake3
import pytest
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat

from bounty_board.adapters.ed25519_keys import public_text
from bounty_board.adapters.release_signing import ReleaseVerifier, SignatureError
from bounty_board.domain.licence import b64encode

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "build_windows.py"
spec = importlib.util.spec_from_file_location("build_windows", SCRIPT)
build_windows = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build_windows)


def fake_build(folder: Path, dll: str = "python312.dll") -> Path:
    (folder / "data").mkdir(parents=True)
    (folder / "bounty-board.exe").write_bytes(b"exe")
    (folder / dll).write_bytes(b"dll")
    (folder / "data" / "app.so").write_bytes(b"so")
    return folder


def fake_home(folder: Path) -> Path:
    folder.mkdir()
    (folder / "pythonw.exe").write_bytes(b"pythonw")
    return folder


ISCC = Path("C:/inno/ISCC.exe")
TEST_KEY = Ed25519PrivateKey.generate()
TRUSTED = {"test": public_text(TEST_KEY.public_key())}
SIGNED_ENV = {
    build_windows.SIGNING_ENV: b64encode(TEST_KEY.private_bytes(Encoding.Raw, PrivateFormat.Raw, NoEncryption()))
}


def build_with(run, root, **kwargs) -> list[Path]:
    """``build`` with the test release key in the environment and the test key trusted, as a real build has its own."""
    return build_windows.build(run, root, environ=SIGNED_ENV, trusted_keys=TRUSTED, **kwargs)


def is_compile(args) -> bool:
    return args[0] == str(ISCC)


def fake_compile(args) -> None:
    """What Inno Setup does with the command: write the setup into the ``/O`` folder."""
    out = Path(next(a[2:] for a in args if a.startswith("/O")))
    version = next(a.split("=", 1)[1] for a in args if a.startswith("/DAppVersion="))
    (out / f"bounty-board-{version}-windows-setup.exe").write_bytes(b"setup " + version.encode())


def test_the_version_is_pyprojects():
    assert build_windows.project_version() == importlib.metadata.version("bounty-board")


def test_the_bundled_python_is_read_from_its_dll(tmp_path):
    assert build_windows.bundled_python(fake_build(tmp_path)) == (3, 12)
    assert build_windows.bundled_python(fake_build(tmp_path / "next", "python313.dll")) == (3, 13)


def test_a_build_without_python_is_refused(tmp_path):
    (tmp_path / "python3.dll").write_bytes(b"stable ABI only")
    with pytest.raises(build_windows.BuildError, match="no python3XX.dll"):
        build_windows.bundled_python(tmp_path)


def test_the_launcher_comes_from_the_python_of_the_bundled_series(tmp_path):
    out = fake_build(tmp_path / "build")
    home = fake_home(tmp_path / "py")
    assert build_windows.launcher_for(out, home, (3, 12)) == home / "pythonw.exe"


def test_a_launcher_of_another_series_is_refused(tmp_path):
    out = fake_build(tmp_path / "build")
    with pytest.raises(build_windows.BuildError, match=r"this Python is 3.14 but the build bundles 3.12"):
        build_windows.launcher_for(out, fake_home(tmp_path / "py"), (3, 14))


def test_a_python_without_a_launcher_is_refused(tmp_path):
    out = fake_build(tmp_path / "build")
    (tmp_path / "py").mkdir()
    with pytest.raises(build_windows.BuildError, match="pythonw.exe not found"):
        build_windows.launcher_for(out, tmp_path / "py", (3, 12))


def test_the_zip_holds_the_build_and_the_launcher_with_a_b3sum_checksum(tmp_path):
    out = fake_build(tmp_path / "build")
    launcher = fake_home(tmp_path / "py") / "pythonw.exe"
    archive, checksum = build_windows.pack(out, tmp_path / "dist", "9.8.7", {"pythonw.exe": launcher})
    assert archive.name == "bounty-board-9.8.7-windows.zip"
    with zipfile.ZipFile(archive) as bundle:
        assert sorted(bundle.namelist()) == ["bounty-board.exe", "data/app.so", "python312.dll", "pythonw.exe"]
        assert bundle.read("data/app.so") == b"so" and bundle.read("pythonw.exe") == b"pythonw"
    assert checksum.read_bytes() == f"{blake3.blake3(archive.read_bytes()).hexdigest()}  {archive.name}\n".encode()


def test_a_build_runs_flet_adds_the_launcher_syncs_and_packs(tmp_path, monkeypatch):
    (tmp_path / "pyproject.toml").write_text('[project]\nversion = "1.2.3"\n', encoding="utf-8")
    (tmp_path / "LICENSE").write_text("licence text", encoding="utf-8")
    monkeypatch.setattr(sys, "base_prefix", str(fake_home(tmp_path / "py")))
    monkeypatch.setattr(sys, "version_info", (3, 12, 13, "final", 0))
    runs = []

    def run(args, cwd, check, env=None):
        runs.append((args, env and env.get("PYTHONIOENCODING")))
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")
        if is_compile(args):
            fake_compile(args)

    archive, checksum, signature, setup, setup_checksum, setup_signature = build_with(
        run, tmp_path, find_compiler=lambda: ISCC
    )
    assert [r for r in runs if not is_compile(r[0])] == [
        (build_windows.FLET_BUILD, "utf-8"),
        (build_windows.SYNC, None),
    ]
    assert is_compile(runs[-1][0]), "the installer is compiled last, from the finished build"
    assert archive == tmp_path / "dist" / "bounty-board-1.2.3-windows.zip" and checksum.exists()
    assert signature == archive.with_name(archive.name + ".sig") and signature.exists()
    assert setup == tmp_path / "dist" / "bounty-board-1.2.3-windows-setup.exe"
    assert setup_checksum.read_bytes() == f"{blake3.blake3(b'setup 1.2.3').hexdigest()}  {setup.name}\n".encode()
    assert setup_signature.name == setup.name + ".sig" and setup_signature.exists()
    with zipfile.ZipFile(archive) as bundle:
        assert bundle.read("pythonw.exe") == b"pythonw", "the 0.16.0 zip had none: no sign-in window could open"


@pytest.mark.regression
def test_the_build_folder_keeps_only_flets_executable(tmp_path, monkeypatch):
    """A pythonw.exe in build/windows became the Flet window of every source run, which then ended at once."""
    (tmp_path / "pyproject.toml").write_text('[project]\nversion = "1.2.3"\n', encoding="utf-8")
    (tmp_path / "LICENSE").write_text("licence text", encoding="utf-8")
    monkeypatch.setattr(sys, "base_prefix", str(fake_home(tmp_path / "py")))
    monkeypatch.setattr(sys, "version_info", (3, 12, 13, "final", 0))

    def run(args, cwd, check, env=None):
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")
        if is_compile(args):
            fake_compile(args)

    build_with(run, tmp_path, find_compiler=lambda: ISCC)
    assert [path.name for path in (tmp_path / "build" / "windows").glob("*.exe")] == ["bounty-board.exe"]


def test_the_build_group_leaves_the_venv_even_when_the_launcher_is_refused(tmp_path, monkeypatch):
    (tmp_path / "pyproject.toml").write_text('[project]\nversion = "1.2.3"\n', encoding="utf-8")
    (tmp_path / "LICENSE").write_text("licence text", encoding="utf-8")
    monkeypatch.setattr(sys, "version_info", (3, 14, 0, "final", 0))
    runs = []

    def run(args, cwd, check, env=None):
        runs.append(args)
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")

    with pytest.raises(build_windows.BuildError):
        build_with(run, tmp_path, find_compiler=lambda: ISCC)
    assert runs == [build_windows.FLET_BUILD, build_windows.SYNC]


@pytest.mark.regression
def test_a_failed_flet_build_still_takes_the_build_group_out_again(tmp_path, monkeypatch):
    """The sync ran only once Flet had finished: a failed build left click, rich and pygments in the
    environment, loaded by httpx at every start from source."""
    project(tmp_path, monkeypatch)
    runs = []

    def run(args, cwd, check, env=None):
        runs.append(args)
        if args == build_windows.FLET_BUILD:
            raise subprocess.CalledProcessError(1, args)

    with pytest.raises(subprocess.CalledProcessError):
        build_with(run, tmp_path, find_compiler=lambda: ISCC)
    assert runs == [build_windows.FLET_BUILD, build_windows.SYNC]


@pytest.mark.regression
def test_a_tool_that_isnt_installed_is_a_failed_build_not_a_traceback(monkeypatch, caplog):
    def no_uv(**_):
        raise FileNotFoundError(2, "The system cannot find the file specified", "uv")

    monkeypatch.setattr(build_windows, "build", no_uv)
    with caplog.at_level("ERROR"):
        assert build_windows.main([]) == 1
    assert "build failed" in caplog.text and "uv" in caplog.text


def project(tmp_path, monkeypatch, version="1.2.3") -> None:
    (tmp_path / "pyproject.toml").write_text(f'[project]\nversion = "{version}"\n', encoding="utf-8")
    (tmp_path / "LICENSE").write_text("licence text", encoding="utf-8")
    monkeypatch.setattr(sys, "base_prefix", str(fake_home(tmp_path / "py")))
    monkeypatch.setattr(sys, "version_info", (3, 12, 13, "final", 0))


def test_a_missing_compiler_stops_the_build_before_flet_runs(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    runs = []

    def missing():
        raise build_windows.BuildError("ISCC.exe not found")

    with pytest.raises(build_windows.BuildError, match="ISCC.exe not found"):
        build_with(lambda *a, **k: runs.append(a), tmp_path, find_compiler=missing)
    assert runs == []


def test_installer_only_packs_the_build_already_there_without_flet(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    fake_build(tmp_path / "build" / "windows")
    runs = []

    def run(args, cwd, check, env=None):
        runs.append(args)
        fake_compile(args)

    built = build_with(run, tmp_path, flet=False, find_compiler=lambda: ISCC)
    assert len(runs) == 1 and is_compile(runs[0])
    assert [path.name for path in built] == [
        "bounty-board-1.2.3-windows.zip",
        "bounty-board-1.2.3-windows.zip.b3",
        "bounty-board-1.2.3-windows.zip.sig",
        "bounty-board-1.2.3-windows-setup.exe",
        "bounty-board-1.2.3-windows-setup.exe.b3",
        "bounty-board-1.2.3-windows-setup.exe.sig",
    ]


def test_the_compiler_gets_the_build_the_launcher_a_drawn_icon_and_the_version(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    fake_build(tmp_path / "build" / "windows")
    seen = []

    def run(args, cwd, check, env=None):
        seen.append((args, cwd, check))
        fake_compile(args)

    build_with(run, tmp_path, flet=False, find_compiler=lambda: ISCC)
    [(args, cwd, check)] = seen
    icon = tmp_path / "build" / "installer" / "bounty-board.ico"
    assert args == [
        str(ISCC),
        "/Q",
        "/DAppVersion=1.2.3",
        f"/DBuildDir={tmp_path / 'build' / 'windows'}",
        f"/DLauncher={tmp_path / 'py' / 'pythonw.exe'}",
        f"/DIconFile={icon}",
        f"/O{tmp_path / 'dist'}",
        str(tmp_path / "installer" / "bounty-board-0.x.iss"),
    ]
    assert cwd == tmp_path and check is True
    assert icon.read_bytes()[:4] == b"\x00\x00\x01\x00", "a real .ico, drawn by the app's own icon code"
    assert not list((tmp_path / "build" / "windows").glob("*.ico")), "nothing is added to the build folder"


def test_a_compile_that_writes_no_setup_is_a_failed_build_and_ships_no_old_one(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    fake_build(tmp_path / "build" / "windows")
    stale = tmp_path / "dist" / "bounty-board-1.2.3-windows-setup.exe"
    stale.parent.mkdir()
    stale.write_bytes(b"from an earlier build")
    with pytest.raises(build_windows.BuildError, match="Inno Setup did not write"):
        build_with(lambda *a, **k: None, tmp_path, flet=False, find_compiler=lambda: ISCC)
    assert not stale.exists()


def test_the_compiler_on_the_path_is_used(tmp_path):
    found = build_windows.inno_compiler({}, lambda name: str(tmp_path / name))
    assert found == tmp_path / "ISCC.exe"


@pytest.mark.parametrize(
    ("variable", "below"),
    [
        ("LOCALAPPDATA", "Programs/Inno Setup 6"),
        ("ProgramFiles(x86)", "Inno Setup 6"),
        ("ProgramFiles", "Inno Setup 6"),
    ],
)
def test_the_compiler_is_found_where_inno_setup_installs_itself(tmp_path, variable, below):
    folder = tmp_path / below
    folder.mkdir(parents=True)
    (folder / "ISCC.exe").write_bytes(b"MZ")
    env = {"LOCALAPPDATA": str(tmp_path / "nothing here"), variable: str(tmp_path)}
    assert build_windows.inno_compiler(env, lambda name: None) == folder / "ISCC.exe"


def test_no_compiler_anywhere_says_how_to_get_one(tmp_path):
    with pytest.raises(build_windows.BuildError, match="winget install JRSoftware.InnoSetup"):
        build_windows.inno_compiler({"LOCALAPPDATA": str(tmp_path)}, lambda name: None)


def test_the_real_environment_is_searched_by_default(monkeypatch, tmp_path):
    monkeypatch.setenv("PATH", str(tmp_path))
    for name in build_windows.INNO_HOMES:
        monkeypatch.setenv(name, str(tmp_path))
    with pytest.raises(build_windows.BuildError, match="ISCC.exe not found"):
        build_windows.inno_compiler()


def test_main_reports_a_failed_step(monkeypatch, caplog):
    def failing(*_args, **_kwargs):
        raise subprocess.CalledProcessError(1, build_windows.FLET_BUILD)

    monkeypatch.setattr(build_windows, "build", lambda flet: failing())
    with caplog.at_level("ERROR", logger="build_windows"):
        assert build_windows.main([]) == 1
    assert "build failed" in caplog.text


def test_main_names_what_it_built(tmp_path, monkeypatch, caplog):
    archive = tmp_path / "bounty-board-1.2.3-windows.zip"
    archive.write_bytes(b"zip")
    archive_sig = tmp_path / "bounty-board-1.2.3-windows.zip.sig"
    archive_sig.write_bytes(b"sig")
    setup = tmp_path / "bounty-board-1.2.3-windows-setup.exe"
    setup.write_bytes(b"setup")
    setup_sig = tmp_path / "bounty-board-1.2.3-windows-setup.exe.sig"
    setup_sig.write_bytes(b"sig")
    asked = []
    built = [archive, archive_sig, setup, setup_sig]
    monkeypatch.setattr(build_windows, "build", lambda flet: asked.append(flet) or built)
    with caplog.at_level("INFO", logger="build_windows"):
        assert build_windows.main([]) == 0
    assert "built bounty-board-1.2.3-windows.zip (3 bytes)" in caplog.text
    assert "built bounty-board-1.2.3-windows-setup.exe (5 bytes)" in caplog.text
    assert "built bounty-board-1.2.3-windows.zip.sig (3 bytes)" in caplog.text
    assert "4 files built, 2 signed" in caplog.text
    assert build_windows.main(["--installer-only"]) == 0 and asked == [True, False]


# --- signing -----------------------------------------------------------------------------------------------------


def test_a_build_without_the_signing_key_stops_before_flet_runs(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    runs = []
    for environ in ({}, {build_windows.SIGNING_ENV: "  "}):
        with pytest.raises(build_windows.BuildError, match="BOUNTY_BOARD_SIGNING_KEY is not set"):
            build_windows.build(
                lambda *a, **k: runs.append(a),
                tmp_path,
                find_compiler=lambda: ISCC,
                environ=environ,
                trusted_keys=TRUSTED,
            )
    assert runs == []


def test_the_key_is_read_from_the_real_environment_when_none_is_given(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    monkeypatch.delenv(build_windows.SIGNING_ENV, raising=False)
    runs = []
    with pytest.raises(build_windows.BuildError, match="is not set"):
        build_windows.build(lambda *a, **k: runs.append(a), tmp_path, find_compiler=lambda: ISCC)
    assert runs == []


@pytest.mark.parametrize("text", ["not a key", b64encode(bytes(31)), b64encode(bytes(33)) + "=="])
def test_an_unreadable_key_stops_before_flet_and_never_shows_the_key(tmp_path, monkeypatch, text):
    project(tmp_path, monkeypatch)
    runs = []
    with pytest.raises(build_windows.BuildError, match="is not an Ed25519 private key") as raised:
        build_windows.build(
            lambda *a, **k: runs.append(a),
            tmp_path,
            find_compiler=lambda: ISCC,
            environ={build_windows.SIGNING_ENV: text},
            trusted_keys=TRUSTED,
        )
    assert runs == [] and text not in str(raised.value)


def test_the_key_is_read_from_its_raw_bytes(tmp_path):
    raw = b64encode(TEST_KEY.private_bytes(Encoding.Raw, PrivateFormat.Raw, NoEncryption()))
    key = build_windows.signing_key({build_windows.SIGNING_ENV: f"  {raw}\n"}, TRUSTED)
    assert public_text(key.public_key()) == public_text(TEST_KEY.public_key())


def test_no_build_step_gets_the_signing_key_in_its_environment(tmp_path, monkeypatch):
    """Flet runs the app's own code, and Inno Setup and uv run beside it: none of them is given the key."""
    project(tmp_path, monkeypatch)
    text = SIGNED_ENV[build_windows.SIGNING_ENV]
    monkeypatch.setenv(build_windows.SIGNING_ENV, text)
    seen = []

    def run(args, cwd, check, env=None):
        seen.append(env)
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")
        if is_compile(args):
            fake_compile(args)

    build_with(run, tmp_path, find_compiler=lambda: ISCC)
    assert len(seen) == 3 and all(env is not None for env in seen)
    assert all(build_windows.SIGNING_ENV not in env for env in seen)
    assert all(text not in value for env in seen for value in env.values())


def test_a_signature_is_written_beside_its_checksum_and_verifies_with_the_pinned_keys(tmp_path):
    artifact = tmp_path / "bounty-board-1.2.3-windows.zip"
    artifact.write_bytes(b"zip")
    checksum = build_windows.checksum_of(artifact)
    signature = build_windows.signature_of(artifact, checksum, TEST_KEY, ReleaseVerifier(TRUSTED))
    assert signature == tmp_path / "bounty-board-1.2.3-windows.zip.sig"
    digest = checksum.read_text(encoding="utf-8").split()[0]
    assert signature.read_bytes().endswith(b"\n")
    ReleaseVerifier(TRUSTED).check(digest, signature.read_bytes())


def test_a_key_the_app_does_not_trust_writes_no_signature(tmp_path):
    artifact = tmp_path / "bounty-board-1.2.3-windows.zip"
    artifact.write_bytes(b"zip")
    checksum = build_windows.checksum_of(artifact)
    stranger = Ed25519PrivateKey.generate()
    with pytest.raises(build_windows.BuildError, match="pinned in the app") as raised:
        build_windows.signature_of(artifact, checksum, stranger, ReleaseVerifier(TRUSTED))
    assert isinstance(raised.value.__cause__, SignatureError)
    assert not (tmp_path / "bounty-board-1.2.3-windows.zip.sig").exists()


def test_a_build_with_a_key_the_app_doesnt_pin_stops_before_flet_runs(tmp_path, monkeypatch):
    """Found only at the first signature, after the Flet build had run for minutes and left an unsigned zip."""
    project(tmp_path, monkeypatch)
    runs = []
    with pytest.raises(build_windows.BuildError, match="is not the release key") as raised:
        build_windows.build(lambda *a, **k: runs.append(a), tmp_path, find_compiler=lambda: ISCC, environ=SIGNED_ENV)
    assert runs == [] and not (tmp_path / "dist").exists()
    assert SIGNED_ENV[build_windows.SIGNING_ENV] not in str(raised.value)


def test_a_project_without_its_licence_file_stops_before_flet_runs(tmp_path, monkeypatch):
    project(tmp_path, monkeypatch)
    (tmp_path / "LICENSE").unlink()
    runs = []
    with pytest.raises(build_windows.BuildError, match="LICENSE is missing"):
        build_with(lambda *a, **k: runs.append(a), tmp_path, find_compiler=lambda: ISCC)
    assert runs == []


def test_the_zip_ships_the_licence_beside_the_app(tmp_path, monkeypatch):
    """The zip held the app alone: whoever unpacked it got no licence text (the installer shows its own)."""
    project(tmp_path, monkeypatch)

    def run(args, cwd, check, env=None):
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")
        if is_compile(args):
            fake_compile(args)

    archive = build_with(run, tmp_path, find_compiler=lambda: ISCC)[0]
    with zipfile.ZipFile(archive) as bundle:
        assert bundle.read("LICENSE") == b"licence text"
