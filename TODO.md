[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/09 15:08:55.992964 )
[//]: # (+ Revised: 	2026/11/09 13:56:28.183893 )
[//]: # ( ---------------------------------------------------------------------- )

# TODO

The backlog. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise.

Next item number: 22

## Index

20. [Tell the user when a new version is out](#20-tell-the-user-when-a-new-version-is-out)
21. [Download and install an update from inside the app](#21-download-and-install-an-update-from-inside-the-app)

## Adding an item

- Write for someone who has never seen the conversation: what happens today,
  what should happen instead, and why each non-obvious decision was made.
- Be concrete: real file paths, names, sizes, colours, keys. No open "maybe";
  if the implementer must choose, say how to choose and how to check.
- Use the template below. Implementation is a numbered list of steps in the
  order to do them; Done when is a checklist.
- Number it with "Next item number" above, then increase that number.
- File order is priority: the first item is the next one to do.
- Numbers ascend in file order. Deleting leaves a gap; when adding at the top
  or moving an item breaks the order, renumber every item in file order (from
  the lowest number in use) and update every reference to them.
- Keep the Index in file order: one `<n>. [title](#anchor)` line per item;
  update it whenever an item is added, retitled, moved or deleted.
- Screenshots go in `docs/todo/<n>-<slug>.png`, linked from the item.
- Split anything bigger than one sitting into items that ship alone.

## Implementing an item

1. Read the whole item and every file it names; check `git status` first.
2. If the code has drifted from the item, adapt and note it; if the item
   contradicts a newer decision, ask before building.
3. Do the Implementation steps in order.
4. Write the listed tests, plus any others the change needs.
5. Lint, format, update file headers and run the full test suite until clean.
6. For visible changes, run the app and check it in the states the item names.
7. Update the listed docs; write the changelog line when committing.
8. Tick every Done when line, with evidence.
9. Delete the item, its Index line and its screenshots; add follow-up work as
   new items.

## Template

```markdown
## <n>. <short imperative title>

**Why:** what happens today and what is wrong with it.
**Goal:** the result, as the user will see it.

### Behaviour
- One bullet per case, edge cases included.

### Out of scope
- What this item deliberately doesn't change.

### Implementation
1. `<path>`: what changes and why.

### Tests
- `<test file>`: each case and what it proves.

### Docs
- `<doc file>`: what to change. Changelog: "<line>".

### Done when
- [ ] Checkable result.
```

---

## 20. Tell the user when a new version is out

**Why:** Bounty Board now ships as a Windows zip on GitHub, GitLab and Codeberg (first tagged release: 0.15.0, 2026-11-09), but nothing inside the app says when a newer one exists. Someone who unzipped 0.15.0 keeps running it until they think to visit a forge. The README also still says "There is no installer yet: Bounty Board runs from its source with uv", which has been wrong since that release. This is the first half of an in-app updater; item 21 (download and install) builds on it.
**Goal:** about once a day, and at every start, the app asks GitHub for the latest release. When it's newer than the running version, the header shows **Version 0.16.0 is out** and Settings → System → **Updates** shows the version, **Release notes** and **Skip this version**. Everything happens inline: no dialogs.

### Behaviour
- **At start-up:** the check runs on the scheduler thread right after the first scheduler iteration, so the event check isn't delayed. While the app keeps running, it repeats every 24 hours (`UPDATE_CHECK_EVERY = dt.timedelta(hours=24)`). This interval is independent of the site check interval, because the release cadence has nothing to do with how often events change. The last check time is kept in memory only: every start checks once anyway, so nothing needs saving.
- **Newer release found:** the release is the latest non-draft, non-prerelease one, and its version is higher than the running one, compared numerically (`0.10.0 > 0.9.0`). The header shows a `ft.TextButton` with the `ft.Icons.SYSTEM_UPDATE` icon, labelled **Version {version} is out**, in the accent colour (`tk.color("accent")`), left of the check status. Clicking it opens Settings → System scrolled to **Updates**.
- **Same or older version:** the release equals the running version, or is older (for example a dev build ahead of the last tag). The header shows nothing, and Settings shows **Bounty Board {version} is up to date** with the time it was checked.
- **Skip this version:** saves that version in `settings.updates.skipped`. The header notice goes away and stays away until a release newer than the skipped one comes out. Settings still shows "{version} is out (skipped)", and under it a **Don't skip** button clears the setting.
- **Check switch off:** with **Check for new versions** off (`settings.updates.check = False`), no automatic check runs. **Check now** still works, because the user asked for that one explicitly.
- **Check now:** the button is dimmed while the check runs (thread `bounty-board-update-check` via `ui.background.run_off_ui`), and the result line updates when it answers.
- **Errors:** an offline machine, a timeout, an HTTP error, or GitHub's 403/429 rate limit (60 unauthenticated calls an hour per IP) are logged at WARNING. Settings shows "Couldn't check for updates: {error}" in the danger colour, using `application.failures.failure_text`. Errors never appear in the header: a daily background check that failed isn't worth interrupting the user, but the Settings line makes it visible, so the failure isn't silent. Reads go through `http_retry.send`, which retries 502/503/504/429 and timeouts.
- **A release without a `bounty-board-{version}-windows.zip` asset:** the notice still shows; only item 21's install needs the zip.
- **A malformed answer** (missing `tag_name`, a tag that isn't `vX.Y.Z`, or JSON that won't parse) is an error like the others: logged with the URL and shown in Settings, never a crash.
- **Running from source** (`sys.frozen` unset): the same notice. **Release notes** is the only action, because installing a zip over a source checkout makes no sense.
- **`BOUNTY_BOARD_RELEASES_URL`:** when this environment variable is set, it replaces the GitHub API URL, as `BOUNTY_BOARD_HOME` replaces the data folder. The desktop tests and item 21's packaged-build check serve their own release from it.

### Out of scope
- Downloading or installing (item 21).
- Toast, email or Telegram messages about updates. Those channels carry event alerts, and email and Telegram reach the players too, who don't run the app.
- Pre-releases or a beta channel.
- Asking GitLab or Codeberg when GitHub fails. All three carry the same releases, so one source is enough, and its failures show in Settings.

### Implementation
1. `src/bounty_board/adapters/app_version.py` (new; run `metadata -c`): move the duplicated `_version()` from `adapters/http_identity.py` and `bootstrap/run_header.py` into `app_version(package: str = "bounty-board") -> str` here. It keeps the WARNING and the "unknown" fallback. Update both callers to use it (DRY), and grep for any other `importlib.metadata.version` callers.
2. `src/bounty_board/domain/updates.py` (new): a `Version` frozen dataclass of three ints with ordering, and `parse_version(text) -> Version`, which accepts `v0.15.0` and `0.15.0` and raises `ValueError` on anything else (including `unknown`). Also a frozen dataclass `Release(version: Version, page_url: str, zip_url: str | None, checksum_url: str | None)`, and `update_to_offer(current: Version | None, latest: Release, skipped: str) -> Release | None`. That function returns `latest` only when it is newer than `current` and newer than the skipped version; when `current` is None (unknown), it always offers.
3. `src/bounty_board/application/ports/updates.py` (new): `ReleaseFeedError(Exception)`, and a `ReleaseFeed` Protocol with `latest() -> Release`.
4. `src/bounty_board/adapters/github_releases.py` (new): `GitHubReleases(client: httpx.Client, url: str)`, where `url` defaults to `https://api.github.com/repos/Ran-n/bounty_board/releases/latest`. It sends `GET` with headers `Accept: application/vnd.github+json` and `User-Agent: bounty_board/{app_version()}` (GitHub refuses requests with no User-Agent) through `http_retry.send`. From the response it reads `tag_name` and `html_url`, and picks the assets named exactly `bounty-board-{version}-windows.zip` and the same name plus `.b3`, taking their `browser_download_url`. Every `httpx.HTTPError`, non-200 answer, `ValueError` or `KeyError` is raised as `ReleaseFeedError` with a one-line text from `http_errors.one_line`. Logger: `bounty_board.adapters.github_releases`.
5. `src/bounty_board/domain/preferences.py`: add `UpdateSettings(check: bool = True, skipped: str = "")` and `Settings.updates`. `from_dict` already fills missing keys with defaults; confirm that an old `settings.json` without `updates` loads.
6. `src/bounty_board/application/updates.py` (new): `UpdateChecker(feed, settings, current_version: str, clock)` with `check() -> UpdateStatus`. `UpdateStatus` is a frozen dataclass: `offered: Release | None`, `latest: Release | None`, `checked_at: dt.datetime | None`, `error: str`. It also has `status` (the last result, read by the UI) and `due(now) -> bool`, which is true when the switch is on and the last check is 24 hours or more old, or there hasn't been one. It logs INFO "version {v} is out (running {current})" once per newly seen version, and WARNING on errors. It reads the skipped version live from `settings.current.updates.skipped`, so Skip takes effect without a new check.
7. `src/bounty_board/application/scheduler.py`: take an `updates: UpdateChecker | None`. In `run_once`, after the existing work, call `updates.check()` when it is `due(...)`, then `_notify()` so the shell refreshes. Catch only `ReleaseFeedError`; the checker turns it into `status.error`, and any other exception falls through to `_loop`'s existing handler.
8. `src/bounty_board/application/services.py` and `src/bounty_board/bootstrap/container.py`: add `updates: UpdateChecker` to `AppServices`, and build `GitHubReleases(built.http, os.environ.get("BOUNTY_BOARD_RELEASES_URL") or DEFAULT_URL)` with `app_version()`.
9. `src/bounty_board/ui/views/settings/updates.py` (new): `updates_section(page, services)` uses `fields.section` and `switch_setting(..., saver(services.settings, "updates.check"))`. Check that `saver` takes dotted paths; if not, use the same nested-save pattern the other sections use. The section has the "Version {current}" line, the result line, **Check now**, **Release notes** (via `tk.open_link`, so the chosen browser is used), and **Skip this version** / **Don't skip**. Add it to the Settings view right after the System section, and give it a `key` so the header button can scroll to it.
10. `src/bounty_board/ui/shell.py`: add the header button from Behaviour, left of `self._status`, visible only when `services.updates.status.offered` is set. Update it in `refresh_status()`, which already runs on every scheduler notify. Clicking it calls `_show_tab(TAB_IDS.index("settings"))` and then scrolls to the Updates section's key.
11. `src/bounty_board/i18n/locales/{en,es,gl,fr,de,it,ja}.json`: add `shell.update_out`, plus `settings.updates.title`, `.check`, `.check_now`, `.version`, `.up_to_date`, `.out`, `.out_skipped`, `.skip`, `.unskip`, `.notes`, `.failed` and `.note` in every locale (real translations, not English copies), so `tests/i18n` stays green.
12. Run `ruff format` then `ruff check` on every edited `.py` file and fix by hand (never `--fix`). Run `metadata -m` on every edited file and `metadata -c` on each new one.

### Tests
- `tests/domain/test_updates.py`:
  - `parse_version` accepts `v1.2.3` and `1.2.3`, and rejects `1.2`, `v1.2.3-rc1`, `unknown` and an empty string.
  - Ordering: `0.10.0 > 0.9.0`.
  - Hypothesis property: for any three ints, `parse_version(str(v)) == v`, and the order matches tuple order.
  - `update_to_offer`: newer offered; equal not offered; older not offered; equal to skipped not offered; newer than skipped offered; current unknown offered.
- `tests/adapters/test_github_releases.py` (respx):
  - A real-shaped answer gives the version, page and both asset URLs.
  - A release without the zip gives `zip_url=None`.
  - 404 (no releases yet), 403 rate limit, malformed JSON, a missing `tag_name` and a tag `v1.2` each raise `ReleaseFeedError` with a readable text.
  - A 503 then 200 succeeds (retry path).
  - The User-Agent and Accept headers are sent.
- `tests/application/test_updates.py`: with a fake feed and a fixed clock:
  - `due` is true at start, false right after a check, and true again at +24 h.
  - The switch off means `due` is false.
  - Changing `skipped` after a check hides `offered` without a new check.
  - A feed error sets `error` and keeps the previous `latest`.
  - The INFO line is logged once per new version (caplog).
- `tests/application/test_scheduler_robustness.py`:
  - `run_once` runs the update check when due and notifies listeners.
  - A `ReleaseFeedError` doesn't stop the event check, and doesn't set the scheduler's `last_error`.
- `tests/adapters/test_settings_json.py` and `test_settings_golden.py`:
  - Settings without `updates` load with defaults.
  - Update the golden file, and review the diff.
- `tests/ui/test_settings_sections.py`: each Updates section state builds correctly: up to date, out, out (skipped), error, checking (Check now disabled); and the Skip and Don't skip clicks save.
- `tests/ui/test_views.py` (or the shell's test file):
  - The header button is hidden with no offer, and shown with one.
  - Clicking it opens the Settings tab.
- `tests/test_architecture.py`: passes unchanged, which proves domain and application don't import the adapter.
- `tests/desktop/` (`world.py` gets a fake `ReleaseFeed` offering `99.0.0`, switched on by a new `UPDATE_ENV`; new `test_updates.py`):
  - The header shows the notice.
  - A real posted click opens Settings at Updates.
  - Skip hides the header notice, and it stays hidden after a restart.
  - A `PrintWindow` screenshot of the header with the notice is compared against a reviewed baseline, in light and dark.
- `tests/i18n`: every new key exists in all 7 locales.

### Docs
- `README.md`, **Get started**: replace "There is no installer yet…" with downloading `bounty-board-X.Y.Z-windows.zip` from the latest release, unzipping it anywhere and running `bounty-board.exe`, and say the app tells you when a new version is out. Keep **Run from source** for developers.
- `docs/user-guide.md`, Settings table: add an **Updates** row: the version, **Check for new versions**, **Check now**, **Release notes**, **Skip this version**.
- `docs/architecture.md`: in **Use cases**, add `UpdateChecker`. In **Threads and shutdown**, add `bounty-board-update-check` to the `run_off_ui` row, and note that the automatic check runs on `bounty-board-scheduler`.
- `docs/development.md`: document `BOUNTY_BOARD_RELEASES_URL` next to `BOUNTY_BOARD_HOME`.
- Changelog: "Added a notice in the header and in Settings → System → Updates when a newer version of Bounty Board is out, checked at start and once a day, with Release notes and Skip this version".

### Done when
- [ ] With `BOUNTY_BOARD_RELEASES_URL` pointing at a local JSON file served with a newer version, the running app shows the header notice; screenshot taken in light and dark.
- [ ] Skip this version hides the notice, and it stays hidden after a restart (`settings.json` shows `updates.skipped`).
- [ ] Unplugging the network and pressing **Check now** shows the error line, and the log has the WARNING.
- [ ] `app_version()` is the only place the package version is read (grep `importlib.metadata.version`).
- [ ] The default suite, `-m desktop` and `tests/i18n` pass; coverage stays at 99% or above.
- [ ] README, user guide, architecture and development docs are updated.

## 21. Download and install an update from inside the app

**Why:** after item 20, the app says a new version is out, but updating still means downloading a zip by hand, closing the app, unzipping over the old folder (which fails while it runs, because Windows locks the running `.exe` and DLLs) and starting it again. Do this after item 20, which provides `Release`, `UpdateChecker`, the Updates section and `BOUNTY_BOARD_RELEASES_URL`.
**Goal:** in the packaged app, the header and Settings button reads **Install {version}**. One click downloads the release zip with a progress line and checks it against its BLAKE3 file. Then **Restart to update** closes the app cleanly, replaces the app folder, and starts the new version, which says "Updated to {version}" once.

### Behaviour
- **When install is offered:** only when the app is packaged (`sys.frozen`) and the release has both the zip and the `.b3` asset. Otherwise item 20's notice stays as it is (the header click opens Settings, which offers Release notes).
- **Before downloading, check the app folder can be written:** create and delete `<app dir>/.update-test` (`app dir` = `Path(sys.executable).parent`). If that fails (for example the user unzipped into `C:\Program Files`), show "Can't update the app folder {dir}: move Bounty Board to a folder you can write to, or update by hand" and offer Release notes, without downloading anything.
- **Download:** saves to `<data dir>/updates/{version}/bounty-board-{version}-windows.zip` on thread `bounty-board-update-download`. The header and Settings show "Downloading {version}… {percent}%" (from `Content-Length`; without it, the size so far in MB). The buttons are dimmed meanwhile. Quitting the app stops the download, and the partial file is deleted. Reads go through `http_retry.send`, streaming with `client.stream`, 64 KiB chunks.
- **Verify:** compute the BLAKE3 hash of the zip (the `blake3` package, already a dependency) and compare it with the first 64 hex characters of the `.b3` file. If they differ, delete the zip and show "The download is damaged (checksum mismatch): try again". Log both hashes at WARNING.
- **Extract:** unpack into `<data dir>/updates/{version}/app/`. Reject any entry whose resolved path leaves that folder (zip slip) or is absolute, deleting the folder and showing an error. Require `bounty-board.exe` at the top, or show "The download doesn't contain bounty-board.exe". Delete the zip afterwards.
- **Ready:** the buttons change to **Restart to update**. There is no automatic restart: a restart in the middle of a registration or a store event entry would lose it, so the user picks the moment. If the app is quit instead, the next start finds `updates/{version}/app/bounty-board.exe` already prepared and offers **Restart to update** straight away, without downloading again.
- **Restart to update:** starts `updates/{version}/app/bounty-board.exe --finish-update --target "<app dir>" --wait-pid <this pid>` (detached, `CREATE_NO_WINDOW`), then quits through `DesktopApp.quit()`, the same clean shutdown as the tray's Quit (scheduler, tray, database, instance lock).
- **The `--finish-update` helper** runs from the data folder, so the app folder is free once the old process exits. It takes no instance lock and logs to the normal log folder under logger `bounty_board.update`.
  - It waits up to 60 s for the PID to exit (`OpenProcess` + `WaitForSingleObject` via ctypes).
  - It renames `<app dir>` to `<app dir>.previous` with `os.replace`, copies `updates/{version}/app` to `<app dir>` with `shutil.copytree`, and starts `<app dir>/bounty-board.exe --updated {old version}`.
  - Every failure (the PID didn't exit, the rename was refused because Explorer is open inside the folder, the copy failed) is logged. The helper then puts `.previous` back if it moved it, writes `updates/result.json` (`{"ok": false, "error": "…"}`), and starts the old exe. So the user is never left without a working app.
- **First start of the new version** (`--updated`): shows "Updated to {version}" once (`tk.show_message`), deletes `<app dir>.previous` and `<data dir>/updates/` in a background thread (`bounty-board-update-cleanup`), and logs INFO. A failure to delete is logged at WARNING and retried at the next start.
- **First start after a failed update:** reads `updates/result.json`, shows "The update to {version} failed: {error}" in the danger colour, deletes the file, and offers **Restart to update** again.
- **Start at logon:** the Run key points at the same `<app dir>/bounty-board.exe`, so it keeps working without changes.
- **Save diagnostics:** `updates/` holds no personal data and isn't added to the zip. Confirm that `application/diagnostics.py` only picks the files it names.

### Out of scope
- Updating a source checkout (`git pull` stays manual).
- Installers (MSI or MSIX), code signing, and delta updates.
- Updating without the user clicking.

### Implementation
1. `src/bounty_board/application/ports/updates.py`: add `UpdateDownloader.download(release, target_dir, progress: Callable[[int, int | None], None], stop: threading.Event) -> Path` (returns the extracted app folder), `UpdateInstaller.start(app_folder: Path) -> None`, and `UpdateError(Exception)`.
2. `src/bounty_board/adapters/update_download.py` (new): `ZipDownloader(client)`. It handles streaming with the stop event, verifies BLAKE3 against the `.b3`, and extracts with the zip-slip guard and the `bounty-board.exe` check, in that order. Every failure is raised as `UpdateError` with a user-facing text, and partial files are removed in `finally`.
3. `src/bounty_board/adapters/windows/update_install.py` (new):
   - `can_write(folder) -> bool`.
   - `start_helper(app_folder, target, pid)`, which uses `subprocess.Popen` with `creationflags=CREATE_NO_WINDOW | DETACHED_PROCESS`.
   - `wait_for_exit(pid, timeout_s) -> bool`.
   - `finish(target: Path, new: Path, old_version: str) -> int`: the swap with rollback, returning an exit code.
   - Reuse `self_launch.app_argv` where it fits.
4. `src/bounty_board/__main__.py`: parse `--finish-update`, `--target`, `--wait-pid` and `--updated`. Dispatch `--finish-update` before the instance lock, like `--tcg-plus-sign-in` (set up logging first). Pass `--updated` on to `DesktopApp` so it shows the message.
5. `src/bounty_board/application/updates.py`:
   - Add `UpdateInstall` with the states `idle | checking-folder | downloading(percent) | ready(folder) | failed(error)`.
   - Add `prepare(release)` (runs on its own thread) and `restart()` (starts the helper, then calls the injected `quit_app`).
   - Add `pending()`, which finds an already-extracted `updates/{version}/app` at start-up.
   - Add `last_result()`, which reads and deletes `updates/result.json`.
   - Log every state change at INFO.
6. `src/bounty_board/bootstrap/container.py`: wire `ZipDownloader`, `WindowsUpdateInstaller` and `UpdateInstall` into `AppServices`. Add the download's stop event to the shutdown list next to `("read retries", http_retry.stop_retries)`.
7. `src/bounty_board/ui/views/settings/updates.py` and `src/bounty_board/ui/shell.py`: the button label and action follow `UpdateInstall`'s state (Install, Downloading %, Restart to update, the error line). Buttons are dimmed while busy. The Updated and failed messages appear on first start.
8. `src/bounty_board/i18n/locales/*.json`: add `settings.updates.install`, `.downloading`, `.downloading_mb`, `.restart`, `.not_writable`, `.damaged`, `.no_exe`, `.updated`, `.failed_install` and `shell.update_install`, `shell.update_downloading`, `shell.update_restart`, in all 7 locales.
9. Run `ruff format` and `ruff check` (fix by hand), and `metadata -m` / `-c` on every file.

### Tests
- `tests/adapters/test_update_download.py` (respx, with a real zip built in `tmp_path`):
  - Happy path: returns the folder containing `bounty-board.exe`.
  - Progress callback values are reported.
  - A checksum mismatch deletes the zip and raises.
  - A truncated download raises.
  - Zip slip (`../evil.txt`) and an absolute entry are rejected, with nothing written outside.
  - A missing exe raises.
  - Setting the stop event mid-stream leaves no partial file.
  - `regression`: the `.b3` file's `"<hash>  <name>"` format parses.
- `tests/adapters/windows/test_update_install.py` (`tmp_path` folders, `process_fakes.py` for the PID wait):
  - Swap success: the new files are in place, `.previous` exists, and the new exe is started (fake Popen).
  - The PID never exits: rollback, `result.json` written, old exe started.
  - Copy failure halfway (monkeypatched `copytree` raising `OSError`): the old folder is restored byte for byte.
  - The rename is refused (`PermissionError`): the old folder is untouched and the error is recorded.
  - `can_write` returns false on a read-only folder.
- `tests/application/test_updates.py`:
  - The `UpdateInstall` state sequence.
  - `pending()` finds a prepared folder.
  - `last_result()` reads and deletes the file.
  - `restart()` starts the helper before quitting (order checked).
  - Install isn't offered when not frozen or without `.b3`.
- `tests/test_main.py`:
  - `--finish-update` calls `update_install.finish` and never takes the instance lock.
  - `--updated` reaches `DesktopApp`.
- `tests/ui/test_settings_sections.py` and the shell's tests: each button state builds and dims correctly; the Updated and failed messages appear.
- `tests/desktop/test_updates.py` (fake downloader and installer in `world.py`, real window):
  - Install → progress → Restart to update, with real posted clicks.
  - The window quits cleanly, with "Bounty Board stopped" in the log.
  - Screenshots of the downloading and ready states are compared against baselines.
- `tests/i18n`: the new keys exist in all 7 locales.

### Docs
- `docs/user-guide.md`: a new **Updating** section (Install, the checksum, Restart to update, what happens on failure, the writable-folder requirement), and the Settings row from item 20 extended.
- `README.md`, **Get started** / **Questions**: say updates install from inside the app.
- `docs/architecture.md`, **Threads and shutdown**: add `bounty-board-update-download`, `bounty-board-update-cleanup` and the helper process (like the sign-in window's self-launch paragraph).
- `docs/development.md`, **Packaging**: after packaging, check a real update. Build version N and version N+1 as zips, serve a release JSON for N+1 through `BOUNTY_BOARD_RELEASES_URL`, install from N, and confirm N+1 starts and `.previous` is gone.
- Changelog: "Added installing a new version from inside the app: Install downloads and checks it, Restart to update swaps the app folder and starts the new version, going back to the old one if anything fails".

### Done when
- [ ] On a real packaged build, updating from version N to N+1 through `BOUNTY_BOARD_RELEASES_URL` works end to end. N+1 shows "Updated to …", and the app folder holds only N+1's files.
- [ ] With an Explorer window open inside the app folder, the update fails: the old version starts again and shows the failure message, and the log has the reason.
- [ ] Changing one byte of the served zip gives the checksum error, and nothing is extracted.
- [ ] Unzipped under `C:\Program Files`, the app shows the not-writable message without downloading.
- [ ] The default suite, `-m desktop` and `tests/i18n` pass; coverage stays at 99% or above.
- [ ] User guide, README, architecture and development docs are updated.
