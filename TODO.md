[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/09 15:08:55.992964 )
[//]: # (+ Revised: 	2026/10/10 15:43:36.094603 )
[//]: # ( ---------------------------------------------------------------------- )

# TODO

The backlog. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise.

Next item number: 14

## Adding an item

- Write for someone who has never seen the conversation: what happens today,
  what should happen instead, and why each non-obvious decision was made.
- Be concrete: real file paths, names, sizes, colours, keys. No open "maybe";
  if the implementer must choose, say how to choose and how to check.
- Use the template below. Implementation is a numbered list of steps in the
  order to do them; Done when is a checklist.
- Number it with "Next item number" above, then increase that number. Numbers
  are IDs: never reused or renumbered.
- File order is priority: the first item is the next one to do.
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
9. Delete the item and its screenshots; add follow-up work as new items.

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

## 13. Stop the desktop test world racing itself for picture files

**Why:** On the first start of the desktop test harness (`tests/desktop/harness.py`,
`_first_start` → `tests/desktop/world.py`, `fill`), `bounty_board-errors.log`
gets two ERROR lines such as `saving prize picture https://img.test/card1.webp
to …\prize_pictures\<hash>.webp failed: [WinError 32] The process cannot
access the file because it is being used by another process: '….webp.part'`.
`fill` calls `s.scheduler.run_once()`, whose check ends by starting the
`bounty-board-lookups` thread (`Scheduler._start_lookups`), and then runs the
same lookups (`geocoding`, `pictures`, `product_pictures`) itself on the main
thread, so both threads write the same `.part` file at once. Only the test
world does this (the app never runs lookups outside that thread), but the
errors file of every desktop run starts with these false alarms, and a test
that reads the errors file would trip on them.

**Goal:** A first start of the harness leaves `bounty_board-errors.log`
empty, with every picture still saved before the window opens.

### Behaviour
- `fill` runs the check, waits for the lookup thread the check started, and
  only then fills whatever is still missing on the main thread (normally
  nothing).
- If the lookup thread doesn't finish within 30 s, `fill` logs a WARNING
  (`lookups still running after 30 s; filling the rest here`) and carries on,
  so a hung fake never blocks the harness.
- The app's own behaviour doesn't change.

### Out of scope
- `HttpPictureFiles` (`src/bounty_board/adapters/picture_files.py`) staying
  safe under two writers: the app has one writer, so it isn't needed.

### Implementation
1. `src/bounty_board/application/scheduler.py`: add a public
   `wait_for_lookups(timeout: float) -> bool` that joins `_lookup_thread`
   (when there is one) with the timeout and returns whether it is no longer
   alive. Grep `_lookup_thread` first; `stop()` already joins it the same way,
   so reuse one private helper for both joins (DRY).
2. `tests/desktop/world.py`, `fill`: after `s.scheduler.run_once()`, call
   `s.scheduler.wait_for_lookups(30)`; on `False`, log the WARNING above on
   the module logger.
3. `uv run ruff format` then `uv run ruff check` on both files (fix by hand,
   never `--fix`); `metadata -m` on both.

### Tests
- `tests/application/test_scheduler.py` (or the file that tests `Scheduler`
  today; grep `Scheduler(` in `tests/application`):
  - `test_wait_for_lookups_returns_true_once_they_finish`.
  - `test_wait_for_lookups_without_a_thread_is_true`.
  - `test_wait_for_lookups_times_out_on_a_hung_lookup` (a lookup blocking on
    an `Event`; returns `False`; release it afterwards).
- `tests/desktop/test_shell.py`: `test_a_first_start_logs_no_errors` reads
  `logs/bounty_board-errors.log` right after launch and finds it empty or
  missing.
- Full `uv run pytest` and `uv run pytest -m desktop`.

### Docs
- `docs/development.md`, Tests section: one line saying the desktop world
  waits for the scheduler's lookups before filling the rest.
- Changelog: "test: stop the desktop test world saving the same pictures from two threads".

### Done when
- [ ] A fresh harness start leaves `bounty_board-errors.log` empty.
- [ ] Every tab still shows its pictures on the first start.
- [ ] New tests pass; full suite and `-m desktop` pass; ruff clean; headers
      updated.
