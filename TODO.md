<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/09 15:08:55.992964
+ Revised: 	2026/12/23 04:48:22.137284
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **4** | **0** |

Next item number: 58

## Index

- [53. Fix the changelog's heading dashes and trailing periods](#53-fix-the-changelogs-heading-dashes-and-trailing-periods)
- [55. Update installed copies through their own installer](#55-update-installed-copies-through-their-own-installer)
- [56. Retake the Map screenshot from the Rust app with real tiles](#56-retake-the-map-screenshot-from-the-rust-app-with-real-tiles)
- [57. Make the icon font script rebuild the committed font byte for byte](#57-make-the-icon-font-script-rebuild-the-committed-font-byte-for-byte)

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
- Keep the Index in file order: one `- [<n>. title](#anchor)` line per item;
  update it whenever an item is added, retitled, moved or deleted.
- Keep the count table above the Index equal to the items here and in
  `BACKLOG.md`, in both files; update it whenever an item is added, deleted,
  promoted or parked.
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
   new items (here if it's planned, in `BACKLOG.md` if not).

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

## 53. Fix the changelog's heading dashes and trailing periods

**Why:** `~/.claude/memory/feedback_changelog.md`: version headings are `## [x.y.z] — YYYY-MM-DD` (em dash) and
bullets have no trailing period. `CHANGELOG.md` uses a hyphen in every version heading (for example `## [0.18.0] -
2026-11-13`, line 28), and the Unreleased "Changed" bullet "Heroines Battle is a store event type of its own …; its
alerts stay on if "Other" was ticked." ends with a period and isn't phrased like the others ("Changed …").
**Goal:** every heading uses the em dash and no bullet ends with a period.

### Behaviour
- Text otherwise unchanged; links to anchors elsewhere (none expected) still work.

### Out of scope
- Rewriting old entries' content.

### Implementation
1. Replace ` - 20` with ` — 20` in `## [` heading lines only.
2. Fix the Heroines Battle bullet: "Changed Heroines Battle to a store event type of its own (it counted as "Other");
   its alerts stay on if "Other" was ticked".
3. `tests/test_changelog.py` (new): headings match `^## \[(Unreleased|\d+\.\d+\.\d+)\]( — \d{4}-\d{2}-\d{2})?$`, no
   bullet ends with `.`.

### Tests
- The new changelog test.

### Docs
- This is docs. Changelog: none.

### Done when
- [ ] The changelog test passes.

---

## 55. Update installed copies through their own installer

**Why:** the in-app updater standard (`~/.claude/memory/feedback_in_app_updater.md`, rule of 2026-12-21, for every
app) says a copy installed by the setup updates by running the new signed `-setup.exe` silently, so its shortcuts,
uninstaller, installed-app record (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AppId}_is1`) and
AppUserModelID end exactly as a fresh install leaves them. Today (1.0.0) every copy, installed or portable, updates by
swapping `bounty-board.exe` in place (`crates/platform/windows/src/update/installer.rs`, `update/finish.rs` `swap`),
as 0.x did with its folder. The 1.0 full sweep found it and recorded the gap in `docs/design-decisions.md`; it was
left for 1.0.1 because it needs installer, restart-path and banner work. A portable exe copied into a folder it can't
write (for example `C:\Program Files\Bounty Board`) is refused with *can't update the app folder*
(`UpdateProblem::NotWritable`, `crates/model/update/src/install.rs`) and never offered the elevated helper the
standard describes.
**Goal:** an installed copy's **Install** downloads the setup, checks it like every download, and **Restart to update**
runs it silently; the app comes back as it was (window or tray) on the new version, with the installer's own record
and shortcuts. A portable copy in a protected folder updates through a one-time elevation prompt.

### Behaviour
- Installed copy: `InstallLocation` of the uninstall key, plus `\app`, equals the running exe's folder (the
  installer's layout, `installer/bounty-board.iss`). Such a copy is offered `installer_name(version)`
  (`bounty-board-asset-name`), with the same `.b3` + `.minisig` proof before download and again just before it runs.
- Restart to update on an installed copy: the app quits through its normal shutdown, and the setup runs with
  `/VERYSILENT /SUPPRESSMSGBOXES /DIR="<InstallLocation>" /LOG="<data>\updates\setup.log"`. A note file
  `<data>\updates\setup-note.json` (version, started at) is written first. The setup waits for the app's mutex
  `BountyBoard.Running` to go (`AppMutex`), installs, reopens the app with `--minimized` when it was in the tray and
  plain otherwise, and deletes the note.
- A note still there at the next start means the setup didn't finish: the header shows the update failed, with the
  log's last error line and a link to the log.
- Portable copy whose folder can't be written: instead of `NotWritable`, offer the update and on restart start this
  exe elevated (`runas`) with `--replace-installed <download>`; that helper re-checks the download's proof itself
  (it trusts nothing it is given), swaps, and starts the new version unelevated.
- Portable copy in a writable folder: unchanged (the in-place swap).

### Out of scope
- All-users (per-machine) installs: the setup offers only per-user installs today.
- The 0.x bridge zip path, which keeps working as it does.

### Implementation
1. `crates/model/update`: an `InstallMode` (Portable, Installed{location}, ProtectedPortable) decided once at start
   from `platform/windows` `installed.rs` (the uninstall key) and a write probe of the exe's folder.
2. `crates/model/update/src/target.rs` / checker: pick the asset by mode (`installer_name` for Installed).
3. `crates/model/update/src/install.rs`: `restart` for Installed writes the note and asks the platform to run the
   setup after quit; `pending()` and `restart()` re-check the kept proof (`UpdateDownloader::recheck`, already there).
4. `crates/platform/windows/src/update/`: run the setup detached after the app's shutdown, with the arguments above;
   the elevated `--replace-installed` path (ShellExecuteW `runas`), handled in `crates/app/bounty-board/src/start.rs`
   before the instance lock.
5. `installer/bounty-board.iss`: on a silent run, wait for `{#AppMutex}`, reopen the app as the note says, delete the
   note (Inno `[Run]` with `Check:` on `WizardSilent`, and `[Code]`); confirm every directive against the Inno Setup
   documentation (https://jrsoftware.org/ishelp/).
6. `crates/ui/workspace` / `crates/ui/settings`: the leftover-note failure in the header and in Settings > Updates,
   new keys in all 7 locales (`crates/model/i18n/locales`, LF).

### Tests
- `crates/model/update`: mode detection (installed, portable, protected), asset choice per mode, the note written
  before the setup runs, a tampered or unsigned kept setup refused at restart.
- `crates/tools/release/tests/installer`: under test names, an installed 1.0.0 updated to a test 1.0.1 through
  the silent setup: one install record at the new version, shortcuts present, the app reopened, the note gone;
  a setup that fails leaves the note and the next start reports it.
- Rendered: the leftover-note failure in the header, five looks.

### Docs
- `docs/user-guide.md` "Updating", `docs/development.md` "Packaging", `docs/design-decisions.md` (replace the gap
  entry with the decision). Changelog: "Changed installed copies to update through their own installer, so
  shortcuts and the Installed apps entry stay as a fresh install leaves them".

### Done when
- [ ] An installed copy updates through its silent setup and comes back as it was, proven by the installer test.
- [ ] A portable copy in a protected folder updates through one elevation prompt.
- [ ] A failed setup is reported at the next start.
- [ ] `bash scripts/ci.sh rust` passes.

## 56. Retake the Map screenshot from the Rust app with real tiles

**Why:** `docs/screenshots/map.png` (shown in the README) is still the Python app's picture. The other screenshots are
taken by `docs_screenshots_of_the_demo` (`crates/app/bounty-board/tests/desktop/screenshots.rs`) on the demo world, but
the demo's map tiles are made up (a test never reaches Esri, design-decisions.md line ~1043), so a Map picture of the
demo would show a checkerboard. Phase 5's checklist in `docs/rust-rewrite.md` still has this open.
**Goal:** the README's Map picture is the Rust app's Map tab, with real tiles, demo stores and pins.

### Behaviour
- A run made only for this picture shows the demo world's data with the real tile source; every tile request goes
  through Tor (`socks5h://127.0.0.1:9050`), never the real IP; nothing else of the demo reaches the network.
- The picture is the same size and framing as the other screenshots, light theme like `map.png` today, at 96 dpi.

### Out of scope
- The other screenshots, and the demo's made-up tiles in every test.

### Implementation
1. `crates/app/bounty-board/src/demo.rs` (and `demo/` modules): add a `Twist` (for example `RealTiles`) that swaps the
   fake tile source for the real one (`platform/map-tiles`), built with the proxy the environment names; refuse to
   start the twist when no proxy variable is set, with a clear error.
2. `tests/desktop/screenshots.rs`: an ignored test `docs_screenshot_of_the_map_with_real_tiles` that starts the demo
   with that twist, opens the Map tab, waits until every tile in view is drawn (not the checkerboard) and writes
   `docs/screenshots/map.png` only with `BOUNTY_BOARD_WRITE_SCREENSHOTS=1`.
3. Run it once with Tor running and look at the picture before committing it.

### Tests
- `demo/tests/twists.rs`: the twist refuses to start without a proxy; with one, it builds the real tile source.

### Docs
- `docs/development.md` (screenshots): how to retake the Map picture. `docs/rust-rewrite.md`: tick the item.
  `docs/design-decisions.md` (~line 1043): the Map picture now comes from this twist. Changelog: none (docs only).

### Done when
- [ ] `docs/screenshots/map.png` is the Rust app's, looked at, with real tiles and no checkerboard.
- [ ] The twist can't run without a proxy, by test.

## 57. Make the icon font script rebuild the committed font byte for byte

**Why:** `scripts/rust_icon_font.py` (run with `uv run scripts/rust_icon_font.py`, its dependencies in the file) now
writes a font of 12688 bytes where the committed one is 12628. Its renaming step changed in commit d5e8546 (the name
records are set with `name.setName(...)` instead of assigning `record.string`), which most likely adds name records
for another platform. A maintenance script that can't reproduce what it made can't be trusted to rebuild the font.
**Goal:** running the script on an unchanged icon set gives the committed font's tables (only `head`'s save time may
differ).

### Implementation
1. Compare the two fonts' tables with fontTools (`ttx -l`, then `ttx -t name` on both) and find what differs.
2. Fix the renaming step so it writes exactly the records the committed font has (same platform, encoding and
   language ids), keeping the type check clean.

### Tests
- None in the Rust suite; check by hand: build to a scratch path, compare every table but `head` with the committed font.

### Docs
- The script's docstring says how to check it reproduces the font. Changelog: none.

### Done when
- [ ] The rebuilt font's tables, but `head`, equal the committed font's.
