[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/09 15:08:55.992964 )
[//]: # (+ Revised: 	2026/11/23 09:48:13.686905 )
[//]: # ( ---------------------------------------------------------------------- )

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **1** | **0** |

Next item number: 55

## Index

- [53. Fix the changelog's heading dashes and trailing periods](#53-fix-the-changelogs-heading-dashes-and-trailing-periods)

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

