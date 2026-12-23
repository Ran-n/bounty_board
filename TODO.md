<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/09 15:08:55.992964
+ Revised: 	2026/12/23 17:52:36.001826
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **1** | **0** |

Next item number: 62

## Index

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
