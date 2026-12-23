<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/09 15:08:55.992964
+ Revised: 	2026/12/23 08:43:47.540807
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **2** | **0** |

Next item number: 60

## Index

- [58. Update copies in folders this user can't write through the elevated helper](#58-update-copies-in-folders-this-user-cant-write-through-the-elevated-helper)
- [59. Catch up installed copies that 1.0.0's swap updated](#59-catch-up-installed-copies-that-100s-swap-updated)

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

**Why:** the in-app updater standard (`~/.claude/memory/feedback_in_app_updater.md`, section 5, "Every install mode
updates") says every copy reaches the new version from the banner. Today a portable copy in a folder this user can't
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
setup route reaches installed copies by that swap. The standard (`feedback_in_app_updater.md`, section 5, "Catching
up copies an older updater swapped") asks that version to run its own setup once at its first start, so the copy ends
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
