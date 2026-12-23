<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/09 15:08:55.992964
+ Revised: 	2026/12/23 15:26:10.956921
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **4** | **0** |

Next item number: 62

## Index

- [58. Update copies in folders this user can't write through the elevated helper](#58-update-copies-in-folders-this-user-cant-write-through-the-elevated-helper)
- [59. Catch up installed copies that 1.0.0's swap updated](#59-catch-up-installed-copies-that-100s-swap-updated)
- [60. Reach the map's pins and selectable texts with the keyboard](#60-reach-the-maps-pins-and-selectable-texts-with-the-keyboard)
- [61. Free the pictures no list shows any more](#61-free-the-pictures-no-list-shows-any-more)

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

## 58. Update copies in folders this user can't write through the elevated helper

**Why:** the in-app updater standard (every Breren app follows it) says every copy reaches the new version from the banner. Today a portable copy in a folder this user can't
write (for example `C:\Program Files\Bounty Board`) and an all-users install are refused at **Install** with *can't
update the app folder* (`UpdateProblem::NotWritable`, `crates/model/update/src/install.rs`, `prepare`). Installed
per-user copies already update through their setup (`crates/platform/windows/src/update/setup.rs`, docs/design-decisions.md,
"Installed copies update through their own setup").
**Goal:** such a copy updates through one administrator prompt.

### Behaviour
- Only "access denied" on the write probe (`update::can_write`, `PROBE`) means the folder needs administrator
  rights; any other failure is reported as it is, so a test never raises a prompt.
- Restart to update then runs this exe again elevated (`ShellExecuteExW`, verb `runas`, waits for it and reads its
  exit code; the user saying no is "no permission") with `--replace-installed <download>`, handled in
  `crates/app/bounty-board/src/start.rs` before any window, log file or lock (its log goes to the terminal only).
- The helper trusts nothing it is given: its own exe is the program; the download is a plain file (no link or
  reparse point) named as a download, directly in a folder that isn't a link; the `.minisig` kept beside it is signed
  by a built-in release key and its trusted comment names this build's file for a version newer than the running one.
  Only then does it copy the download into a folder only administrators can write, check the copy (BLAKE3 against the
  signed hash, plus the signature), and swap it in (portable) or run it with the setup's switches (all-users setup).
- Exit codes: 0 done, 1 refused or failed, 3 swapped but the record wasn't updated (never 2). For 1 and 3 it writes
  `<download>.reason` (code and detail), which the app reads, caps in size, translates and deletes.
- The old exe it moved aside is scheduled for deletion at the next Windows restart (`MoveFileExW` with
  `MOVEFILE_DELAY_UNTIL_REBOOT`); at start, a deletion refused with "access denied" is logged at info.

### Out of scope
- Offering an all-users mode in the setup itself (it installs per user only).

### Implementation
1. `crates/platform/windows/src/update/`: an `elevated.rs` with the helper's checks and swap, behind `UpdateWorld`
   (the `runas` call too), so tests run it unelevated on scratch files.
2. `crates/model/update/src/install.rs`: `prepare` offers the update when the probe says "access denied", and
   `restart` hands it to the elevated path.
3. `crates/app/bounty-board/src/start.rs`: handle `--replace-installed` first.
4. New words for "no permission" and each reason, in all 7 locales (`crates/model/i18n/locales`).

### Tests
- `crates/platform/windows/src/tests/`: the helper, unelevated on scratch files, swaps a correctly signed newer
  download and refuses an unsigned, wrongly named, not-newer or changed one and a linked path (nothing replaced, the
  staged copy removed), and refuses wrong arguments, each with its exit code and reason note.
- `crates/model/update`: the probe's "access denied" offers the update; any other failure is told as it is.

### Docs
- `docs/user-guide.md` "Updating", `docs/design-decisions.md` (the installed copies entry's "Left for later").
  Changelog: "Added updates for copies in folders only an administrator can write, through one Windows prompt".

### Done when
- [ ] A portable copy in a protected folder updates through one prompt, proven by the helper's tests.
- [ ] `bash scripts/ci.sh rust` passes.

## 59. Catch up installed copies that 1.0.0's swap updated

**Why:** 1.0.0's updater swaps only `bounty-board.exe`, even in an installed copy, so the first version with the
setup route reaches installed copies by that swap. The in-app updater standard asks that version to run its own setup once at its first start, so the copy ends
as a fresh install leaves it. It matters only once a release changes what the setup writes: 1.0.0 and later install
the same shortcut name, icon and uninstaller, so nothing is wrong yet.
**Goal:** an installed copy that a binary swap updated runs its own version's setup once, and ends as a fresh install.

### Behaviour
- At start, an installed copy (`Reach::install_location`) whose record's `DisplayVersion` names another version than
  the running one fetches this version's setup (from the latest release, when that is this version), proves it like
  any download, and runs it with the switches of `update/setup.rs`. The setup closes the running copy as any
  reinstall does and opens it again.
- A file in the updates folder records the version tried, so a failing setup isn't run again at every start.
- Never under the UI test driver, and never for a build from source.
- Today the record can't tell: 1.0.0's swap and every start rewrite `DisplayVersion` to the running version
  (`installed::record_version`, `refresh_record`). Change that first: only the setup writes the record for an
  installed copy, and the catch-up keys on the record naming another version.
- The setup also renames a shortcut whose name differs from the current one only in case (Windows keeps the old
  spelling when a file is written over).

### Out of scope
- Portable copies, which have no record.

### Implementation
1. `crates/platform/windows/src/installed.rs`: stop `refresh_record` and `record_version` for installed copies once
   the setup route is the only one that writes them; keep them for the bridge's 0.x path.
2. `crates/model/update`: the catch-up decision (record behind, not tried yet), and the tried-version file.
3. `crates/app/bounty-board/src/start/`: run it after the window opens, on the update thread.
4. `installer/bounty-board.iss`: the case-only shortcut rename in `[Code]` (`ssPostInstall`).

### Tests
- `crates/model/update`: the decision for a record behind, equal or ahead, and a version already tried.
- `crates/tools/release/tests/installer`: a test install swapped to a newer stand-in, then the catch-up setup: one
  record at the new version, the shortcut's spelling renewed.

### Docs
- `docs/design-decisions.md` (the installed copies entry). Changelog: "Fixed installed copies that an older updater
  swapped, by running their own version's setup once".

### Done when
- [ ] The installer test shows a swapped copy caught up by its setup, once.
- [ ] `bash scripts/ci.sh rust` passes.

## 60. Reach the map's pins and selectable texts with the keyboard

**Why:** two things in the app answer only the mouse. A pin of the Map tab has no focus handle, so opening its panel
takes a click (the **Map** button on a card is a way round for one venue only). A selectable text
(`controls/selectable.rs`) understands Shift+arrows, Ctrl+A and Ctrl+C, but nothing gives it the keyboard except a
click.
**Goal:** Tab reaches both, with the ring every other control has, and Enter or Space opens a pin.

### Behaviour
- The map is one tab stop, not one per pin: a region can show hundreds. With the map focused, the arrow keys move the
  ring to the nearest pin in that direction, Enter or Space opens it, and Escape gives the ring back to the map.
- Only pins in sight take part. Moving to a pin near the edge doesn't pan the map; the arrow past the last pin pans it by
  a quarter of its width or height.
- A shared pin (several venues in one place) opens as a click on it does.
- A selectable text is a tab stop with the ring. Focusing it selects nothing.
- The ring shows only while the keyboard is in use (`controls/keyboard.rs`, `ring_shows`), as everywhere.

### Out of scope
- Names for screen readers: gpui 0.2.2 has no UI Automation support. The user guide says so.

### Implementation
1. `crates/model/map`: a pure function from the pins' places, the current one and a direction to the next one (nearest
   within 45 degrees either side of the direction; none: `None`).
2. `crates/ui/map/src/draw/pins.rs` and `camera.rs`: the focused pin in the tab's state, its ring, and the keys.
3. `crates/ui/shared/src/controls/selectable.rs`: `focus_of` and `ring` from `keyboard.rs` in place of its own handle.
4. `docs/user-guide.md`: the Map tab's keys, and the line in Known limitations.

### Tests
- `crates/model/map`: the next pin in each direction, a tie, and none.
- `crates/ui/map/src/tests`: Tab, arrows and Enter open the right panel; Escape gives the map the ring.
- `crates/ui/shared/src/tests`: Tab reaches a selectable text and Ctrl+A, Ctrl+C copy it.

### Docs
- Changelog: "Added the keyboard to the map's pins and to the texts that can be copied".

### Done when
- [ ] The tests above pass and the ring is seen on a pin in light and dark.
- [ ] `bash scripts/ci.sh rust` passes.

## 61. Free the pictures no list shows any more

**Why:** `Picture` (`crates/ui/shared/src/pictures.rs`) reads through gpui's `use_asset`, which keeps every decoded
picture until the app quits. Scrolling a long product list only ever adds memory, and a picture is kept at its full
size: 4 bytes a pixel, so 4000 x 3000 takes 48 MB for a thumbnail.
**Goal:** the memory pictures take stays under a bound however long the lists are.

### Behaviour
- A picture is decoded at most twice as large as the largest place it is drawn in (160 % display scale included), so
  it stays sharp.
- At most 256 MB of decoded pictures are kept. The one drawn longest ago goes first, never one drawn in this frame.
- A picture that was let go is decoded again from its saved copy when it is next drawn, with the quiet mark meanwhile.
- The map does the same for its tiles already (`crates/ui/map/src/tiles.rs`, `KEPT` and `drop_image`).

### Out of scope
- The pictures saved on disk (`docs/design-decisions.md`, "Product pictures nothing shows are deleted").

### Implementation
1. `crates/ui/shared/src/pictures.rs`: a cache of its own, a gpui global keyed by source and size, in place of
   `use_asset::<ImgResourceLoader>`: decode on the background executor, note the frame each was last drawn in, and let
   the oldest go with `cx.drop_image`.
2. Decode with the `image` crate, shrink with `thumbnail`, then gpui's byte order (`decoded` in `tiles.rs` does it).
3. Keep `is_read` working for the test driver, and the baselines' pixels ("Pictures land on the same pixels in every
   run").

### Tests
- `crates/ui/shared/src/tests`: the bound holds after drawing more than fits; one in sight is never let go; one let go
  is drawn again; a large picture is kept at the size it is drawn in.

### Docs
- `docs/design-decisions.md`: the bound and the size. Changelog: "Fixed the memory pictures took, which only grew while
  scrolling".

### Done when
- [ ] The tests above pass and no baseline changed unless looked at.
- [ ] Scrolling the demo's whole product list twice leaves the memory as after once (Task Manager).
- [ ] `bash scripts/ci.sh rust` passes.
