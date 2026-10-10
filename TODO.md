[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/09 15:08:55.992964 )
[//]: # (+ Revised: 	2026/10/10 14:32:58.230988 )
[//]: # ( ---------------------------------------------------------------------- )

# TODO

The backlog. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise.

Next item number: 13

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

## 3. Lay out the player card as a tidy grid with a header

**Why:** On the Players tab ([screenshot](docs/todo/3-player-card-layout.png)) each
card is a bare bold name, then eight 240 px fields in a wrapping `ft.Row`
(First name, Last name, Player ID / Username, Email, Phone / Country, Date of
birth), each followed by its own full-size copy `IconButton`. At the usual
~1040 px window the rows stop ~150 px short of the card's right edge, the third
row has an empty slot, and the eight free-standing copy icons read as clutter.
Nothing on the card says who the player is at a glance.
Do this before items 4 and 5: both put controls into the header built here.

**Goal:** Each card opens with a header (initials avatar, full name, and a
muted line with username and player ID), then two even rows of four fields that
fill the card width (the player's tournament identity on the first row, contact
and personal details on the second), with each copy button inside its field.

### Behaviour
- Header, left to right: a 36 px `ft.CircleAvatar` with the player's initials,
  then a column with `display_name` (size 16, W600) and under it a size 12
  `tk.MUTED` line "`<username> · ID <bandai_id>`".
- Initials: the first letter (first character where `str.isalpha()` is true)
  of `first_name` plus that of `last_name`, upper-cased; only one if the other
  has none; else the first letter of `username`; else no text, and the avatar
  shows `ft.Icons.PERSON`. So "Alba" + "Lago Abad" → "AL" and username
  "·Estrela·" alone → "E". Avatar colours: `ft.Colors.PRIMARY_CONTAINER`
  background, `ft.Colors.ON_PRIMARY_CONTAINER` text/icon (theme roles, never
  literal colours, so every theme in `ui/themes.py` stays readable).
- The subline shows only the parts that are filled; with neither username nor
  player ID it is left out (no empty line, no lone "·").
- Saving First name, Last name, Username or Player ID (Enter or leaving the
  field) updates the title, initials and subline at once, as the title already
  does today.
- Fields sit in two `ft.ResponsiveRow`s:
  row 1 = First name, Last name, Username, Player ID;
  row 2 = Email, Phone, Country, Date of birth.
  Username moves before Player ID: names, then the two handles, then contact.
  Each field's cell has `col={"xs": 12, "sm": 6, "md": 3}`: four per row on a
  normal window, two on a narrow one, one on a very narrow one. Fields have no
  fixed width and fill their cell.
- How to confirm the breakpoint: check at window widths 800, 1043 and 1400 px.
  If at 1043 px the Email field shows fewer than 20 characters of
  "someone@example.com", use `{"xs": 12, "md": 6, "lg": 3}` instead and
  re-check; keep the first setting that shows the full address at 1043 px.
- The copy button becomes a small icon (size 16, `tk.MUTED`) at the end of
  each field (`suffix_icon`). Date of birth already has the calendar there; its
  `suffix_icon` becomes a tight `ft.Row` of calendar then copy. Tooltips, click
  behaviour and messages stay as now ("Copy email", "Email copied", "Phone is
  empty").
- Phone keeps its flag picker and "+34" prefix; Country keeps its flag picker.
- The TCG+ row and the Delete button stay where they are in this item (Delete
  at the right end of the new header row).

### Out of scope
- Moving the TCG+ sign-in (item 4) and the Delete button (item 5).
- Field validation, saving, and the country/date pickers' behaviour.

### Implementation
1. `src/bounty_board/ui/views/players.py`: grep `EDITED_FIELDS` in `src` and
   `tests`, then replace it with
   `FIELD_ROWS = (("first_name", "last_name", "username", "bandai_id"), ("email", "phone", "country", "birth_date"))`
   with a docstring saying why (identity row, contact row; the dialling code
   comes from the phone picker, so it has no field). Update every user found.
2. Same file: add `FIELD_COLUMNS = {"xs": 12, "sm": 6, "md": 3}` beside it,
   documented like `SWITCH_COLUMNS` in `ui/views/settings/fields.py`.
3. Same file: add a pure module function `initials(player: Player) -> str`
   implementing the rule above; it returns `""` when there is nothing.
4. Same file: add `_header(player)` that builds avatar + title + subline. One
   helper `_show_identity(saved_player, header_refs)` sets all three; `_save`
   calls it after every successful save (one place, not three copies: DRY).
5. Same file: `_card` builds `ft.Row([header, *self._delete_controls(player)])`
   with the header `expand=True`, then one
   `ft.ResponsiveRow(spacing=12, run_spacing=8)` per entry in `FIELD_ROWS`
   with each field wrapped in `ft.Container(field, col=FIELD_COLUMNS)`, then the
   account row. Card padding 16, column spacing 12.
6. Same file: `_field` passes `width=None` to `text_setting` and returns the
   `ft.TextField` itself; `_copy_button` returns a size 16 muted `IconButton`
   that `_field` puts in `field.suffix_icon`. Build the copy button before the
   pickers/calendar, and have `_add_calendar` set `suffix_icon` to
   `ft.Row([calendar, copy], spacing=0, tight=True)` so it wraps the existing
   copy button instead of replacing it.
7. Same file: update the module docstring (header, two rows, copy inside each
   field).
8. `src/bounty_board/i18n/locales/{de,en,es,fr,gl,it,ja}.json`: add
   `players.player_id_short` = "ID {id}" in all seven (the same text in each;
   "ID" is understood in all of them). No locale may miss the key.
9. `uv run ruff format` then `uv run ruff check` on `players.py` (fix by hand,
   never `--fix`); `metadata -m` on every edited file.

### Tests
- `tests/ui/test_types_players_prizes.py`:
  - `test_initials` (parametrised): first + last → "AL"; first only → "A";
    last only → "L"; username "·Estrela·" only → "E" (non-letters skipped);
    nothing → "". Proves every branch.
  - `test_player_card_header_shows_name_username_and_id`: a player with
    username "·Estrela·" and ID "0000123456" shows "·Estrela· · ID 0000123456";
    with neither, the card holds no subline text.
  - `test_header_follows_edits`: blur First name and Username with new values;
    title, initials and subline all change.
  - `test_fields_sit_in_two_rows_of_four`: the card holds two `ResponsiveRow`s
    whose field labels are, in order, the two `FIELD_ROWS`, every cell with
    `col == FIELD_COLUMNS`.
  - `test_copy_button_is_inside_each_field`: every field's `suffix_icon` holds
    a copy `IconButton`; date of birth's holds calendar then copy.
  - `test_players_tab_add_edit_validate_copy_and_delete` keeps passing
    unchanged (same copy tooltips and messages): proves no regression.
- `tests/desktop/test_country_picker.py`: run it; the pickers now live in
  resized fields and must still open, search and save.

### Docs
- `docs/user-guide.md`, Players row of the tabs table: the card shows the
  player's name, username and ID at the top, the fields in two rows, and a copy
  button at the end of each field.
- `docs/architecture.md`: update it if it describes the Players card layout.
- Changelog: "style: lay out player cards as a header and two rows of fields, with the copy button inside each field".

### Done when
- [ ] Screenshots at 800, 1043 and 1400 px, dark and light themes, show the
      header and two even rows, with no empty slot at 1043 px.
- [ ] Saving names, username or ID updates the header at once.
- [ ] Copy works from every field, date of birth included, next to the
      calendar.
- [ ] The new key is in all seven locale files; the catalog consistency test
      passes.
- [ ] `ruff format` and `ruff check` clean; `metadata -m` run; `uv run pytest`
      green, desktop picker tests included.
- [ ] Item and `docs/todo/3-player-card-layout.png` deleted.

## 4. Move the TCG+ sign-in into the player card header

**Why:** The TCG+ account controls are a loose line at the bottom of each
player card ([screenshot](docs/todo/4-tcg-plus-in-card-header.png)): a shield
icon, "TCG+", "Signed in as ·Estrela·" and a **Sign out** text button; or, signed
out, "Not signed in", **Sign in** and **Use a token**. It looks like a leftover
under the fields, yet whether a player can be registered for store events is
the most important thing about them. After item 3, which builds the header.

**Goal:** The account state sits at the top right of the card header as a
compact pill, so a glance down the list shows who is signed in.

### Behaviour
- Signed in: a pill (`ft.Container`, `border_radius=16`,
  `bgcolor=ft.Colors.SECONDARY_CONTAINER`, padding 10 × 4) holding
  `ft.Icons.VERIFIED_USER` (size 16, `ft.Colors.PRIMARY`) and
  "TCG+ · Signed in as ·Estrela·" (size 13, `ft.Colors.ON_SECONDARY_CONTAINER`),
  then a **Sign out** `TextButton` (icon `LOGOUT`) to its right.
- Signed out: a `FilledTonalButton` "Sign in to TCG+" (icon `LOGIN`, tooltip
  `players.tcg_plus.sign_in_tip` as today) and a small **Use a token**
  `TextButton` (text size 12). Sign in is disabled, and greyed, while another
  player's sign-in window is open, as today.
- Waiting for the sign-in window: the same pill with a 14 px `ProgressRing` and
  "TCG+ · Sign in in the TCG+ window…", then a **Cancel** `TextButton`.
- "Use a token" open: the token field appears as a full-width row right under
  the header (above the field rows), never inside the header, so the header
  never grows tall. Signing in removes it, as today.
- The header row has the identity block `expand=True` and the account controls
  then the delete control on the right, with `wrap=True`: under ~700 px the
  account controls drop under the name instead of squeezing it.
- The old bottom TCG+ row is gone.

### Out of scope
- Sign-in mechanics (`application/store_entries.py`, the window thread, the
  vault): only placement and styling change.
- The Delete control (item 5).

### Implementation
1. `src/bounty_board/ui/views/player_account.py`: split `control()` into
   `header_controls(player, account) -> list[ft.Control]` (pill and buttons per
   state above) and `token_row(player, account) -> ft.Control | None` (the
   token field when open and signed out, else `None`). Leave the handlers
   (`_open_window`, `_cancel_window`, `_toggle_token`, `_sign_out`) as they are.
   Update the module docstring.
2. Same file: one helper `_pill(leading: ft.Control, text: str)` used by the
   signed-in and waiting states (DRY).
3. `src/bounty_board/ui/views/players.py`: in `_card`, put
   `*self._accounts.header_controls(...)` in the header row before the delete
   controls, and insert `token_row(...)` under the header when it isn't
   `None`; remove the `self._accounts.control(...)` line. `AccountRows.key`
   stays the card-cache key, unchanged.
4. `src/bounty_board/i18n/locales/*.json`, all seven: add
   `players.tcg_plus.sign_in_header` (en "Sign in to TCG+", de "Bei TCG+
   anmelden", es "Iniciar sesión en TCG+", fr "Se connecter à TCG+", gl
   "Iniciar sesión en TCG+", it "Accedi a TCG+", ja "TCG+にサインイン") and
   `players.tcg_plus.pill` = "TCG+ · {state}" (same in all). Grep
   `players.tcg_plus.signed_out` and `players.tcg_plus.sign_in`; remove a key
   from every locale only if nothing uses it any more.
5. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on edited files.

### Tests
- `tests/ui/test_store_entry.py`:
  - Align `test_each_player_card_has_its_own_tcg_plus_row` and `_open_token`
    with the new labels ("Sign in to TCG+", "Use a token"). They already
    expect a "Sign in with a token" `FilledTonalButton` that the current
    `player_account.py` doesn't have; fix them to the real controls.
  - `test_account_state_sits_in_the_card_header`: signed-in, signed-out and
    waiting states each put their controls in the card's first row.
  - `test_token_field_opens_under_the_header`: "Use a token" adds the field as
    the card's second row; signing in removes it.
  - `test_sign_in_is_disabled_while_a_window_is_open`: with `_waiting` set to
    one player, the other card's "Sign in to TCG+" is `disabled`.
  - `test_sign_out_one_player` and `test_pasted_token*` keep passing.

### Docs
- `docs/user-guide.md`: Players row and the TCG+ sign-in section say the
  sign-in is at the top right of each player's card.
- Changelog: "style: show each player's TCG+ sign-in at the top of their card".

### Done when
- [ ] Screenshots of the signed-in, signed-out, waiting and token-open states,
      dark and light, show the controls in the header.
- [ ] At 700 px the header wraps cleanly.
- [ ] New keys in all seven locales; catalog test passes.
- [ ] Lint, `metadata -m` and the full `uv run pytest` clean.
- [ ] Item and `docs/todo/4-tcg-plus-in-card-header.png` deleted.

## 5. Put Delete behind a ⋮ menu on the player card

**Why:** Every player card has an accent-coloured **Delete** button with a
trash icon at its top right, always on
([screenshot](docs/todo/5-delete-in-overflow-menu.png)). It is the most
eye-catching control on the card for the least wanted action. After item 3
(header); independent of item 4.

**Goal:** The card header ends with a muted ⋮ button; Delete is an entry in
its menu, followed by the same in-card confirmation as today.

### Behaviour
- Header right end: `ft.PopupMenuButton` with `icon=ft.Icons.MORE_VERT`,
  `icon_color=tk.MUTED`, tooltip "More actions" (`players.more_actions`).
- Its one item: `ft.PopupMenuItem` with icon `DELETE_OUTLINE` and
  "Delete player…" (`players.delete_menu`). Picking it shows the existing
  confirm row in the header: "Delete Alba Lago Abad?", a **Delete**
  `FilledTonalButton` and **Keep**; the ⋮ button is hidden while confirming.
- **Keep** brings the ⋮ button back. **Delete** signs the player out of TCG+
  and deletes them, as `_delete` does today; a vault error still shows the
  error and keeps the player.
- Only one card confirms at a time (`_confirm_delete`, as today).

### Out of scope
- Other menu entries (duplicate, reorder…); the menu items are a list so they
  can be added later.
- Undo after delete.

### Implementation
1. `src/bounty_board/ui/views/players.py`: in `_delete_controls`, replace the
   non-confirming `TextButton` with the `PopupMenuButton` above; its item's
   `on_click` calls `self._ask(player.id)`. Keep the confirming branch.
2. `src/bounty_board/i18n/locales/*.json`, all seven: add
   `players.more_actions` (en "More actions", de "Weitere Aktionen", es "Más
   acciones", fr "Plus d’actions", gl "Máis accións", it "Altre azioni", ja
   "その他の操作") and `players.delete_menu` (en "Delete player…", de "Spieler
   löschen…", es "Eliminar jugador…", fr "Supprimer le joueur…", gl "Eliminar
   xogador…", it "Elimina giocatore…", ja "プレイヤーを削除…").
3. Same `players.py`: mention the ⋮ menu in the module docstring.
4. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on edited files.

### Tests
- `tests/ui/test_types_players_prizes.py`:
  - Update `test_players_tab_add_edit_validate_copy_and_delete` to open the
    confirm through the `PopupMenuButton`'s item (`on_click`) instead of the
    "Delete" `TextButton`; the Keep and Delete paths stay.
  - `test_delete_is_hidden_until_asked_for`: a fresh card has no button with
    content "Delete", only the ⋮ menu with tooltip "More actions".
  - `test_only_one_card_confirms_at_a_time`: ask on player A, then B; only B
    shows "Delete …?".
- `tests/ui/test_store_entry.py`: `test_deleting_a_player_signs_them_out`
  keeps passing; add `test_delete_keeps_the_player_when_the_vault_fails`
  (sign-out raises `SecretVaultError`: the error shows and the player stays).

### Docs
- `docs/user-guide.md`, Players row: "Delete a player from the ⋮ menu on their
  card."
- Changelog: "style: move a player's Delete into a ⋮ menu on their card".

### Done when
- [ ] Screenshots of a card at rest (no Delete visible), with the menu open,
      and confirming, in dark and light themes.
- [ ] Keep and Delete both work; deleting signs the player out.
- [ ] New keys in all seven locales; catalog test passes.
- [ ] Lint, `metadata -m` and the full `uv run pytest` clean.
- [ ] Item and `docs/todo/5-delete-in-overflow-menu.png` deleted.

## 6. Make registering players for store events obvious

**Why:** On the Stores tab ([screenshot](docs/todo/6-store-entry-chips.png))
each store-event card has, between its badges and its **Open in TCG+ / Map /
Website** buttons, a line with a small muted `HOW_TO_REG` icon and one small
outlined chip per player signed in to TCG+, reading "+ ·Estrela·". Nothing says
what the chip does (only a tooltip), a registered player looks almost the same
(✓ instead of +, a faint selected tint), and while a request runs the chip just
greys out. People don't see that this is where they register. The same row is
built for the Map tab's store panel (`map_stores.py`), so it's fixed in both.

**Goal:** The row reads as an action: a "Register on TCG+:" label, then per
player a clear button-like chip ("+ ·Estrela·" to register, a green "✓ ·Estrela·
registered" once in), so you can see at a glance who is in.

### Behaviour
- Row: a text label "Register on TCG+:" (`entry.row_label`, size 12,
  `tk.MUTED`) replaces the bare `HOW_TO_REG` icon; the icon's tooltip
  (`entry.row_tip`) moves onto the label.
- Not registered: `ft.Chip` with leading `ft.Icons.PERSON_ADD_ALT_1` (size 16,
  `ft.Colors.PRIMARY`), label the player's handle (size 13, W600), border
  1 px `ft.Colors.PRIMARY`, so it reads as a button in the accent colour. Tooltip
  unchanged (`entry.register_player`).
- Registered: chip with `bgcolor=themes.active().tint("new")`, leading
  `ft.Icons.CHECK_CIRCLE` in `themes.active().ink("new")`, label
  "·Estrela· registered" (`entry.registered_chip`, "{name} registered") in the
  same ink colour, no border. `new` is the theme's green status role, already
  used for the NEW badge, so it stays readable in every theme; no literal
  colours. Tooltip unchanged (`entry.cancel_tip`).
- Not known yet (`entries.entered(...)` is `None`: signed in but TCG+ not read
  yet): same look as not registered; nothing changes in behaviour.
- Working: the chip keeps its look, shows a 12 px `ft.ProgressRing` as its
  leading control instead of the icon and the label "·Estrela·…"
  (`entry.working`, unchanged), and is disabled.
- Cancel confirmation (red **Cancel entry** + **Keep entry**) is unchanged.
- Nobody signed in: the **Register** button is unchanged.
- Events past, cancelled or removed: no row, as today.

### Out of scope
- Registration logic and messages (`application/store_entries.py`,
  `EntryActions._run`, `_report`).
- Filtering by registered player (item 7).
- The Tournaments tab's **Going** chips (`event_bits.py`), which mark tickets
  by hand and are a different action.

### Implementation
1. `src/bounty_board/ui/views/store_entry.py`, `EntryActions.row`: replace the
   leading `ft.Icon(ft.Icons.HOW_TO_REG, ...)` with
   `ft.Text(t("entry.row_label"), size=12, color=tk.MUTED, tooltip=t("entry.row_tip"))`.
2. Same file, `_chip`: build the three looks above (not registered / registered
   / working). Keep one `_chip` method with a small private helper
   `_chip_style(entered, busy) -> tuple[leading, label_text, label_colour, bgcolor, border]`
   so the states don't repeat the `ft.Chip(...)` call (DRY). Keep `selected`,
   `show_checkmark=False`, `disabled`, `tooltip` and `on_select` as today.
3. Same file: update the module docstring (label, registered chip look).
4. `src/bounty_board/i18n/locales/*.json`, all seven, under `entry`:
   `row_label` (en "Register on TCG+:", de "Bei TCG+ anmelden:", es
   "Inscribir en TCG+:", fr "Inscrire sur TCG+ :", gl "Inscribir en TCG+:",
   it "Iscrivi su TCG+:", ja "TCG+で登録:") and `registered_chip` (en "{name}
   registered", de "{name} angemeldet", es "{name} inscrito", fr "{name}
   inscrit", gl "{name} inscrito", it "{name} iscritto", ja "{name} 登録済み").
5. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on every edited
   file.

### Tests
- `tests/ui/test_store_entry.py`:
  - `test_entry_row_is_labelled`: the row's first control is the "Register on
    TCG+:" text with the row tooltip.
  - `test_registered_chip_reads_registered`: after registering "ran", the chip
    label is "ran registered" with a `CHECK_CIRCLE` leading icon and the
    `new` tint background; "ana"'s chip still reads "ana" with
    `PERSON_ADD_ALT_1`.
  - `test_working_chip_shows_progress`: with the slot in `_busy`, the chip is
    disabled, leading a `ProgressRing`, label "ran…".
  - `test_unknown_entry_looks_unregistered`: `entered` returning `None` gives
    the not-registered look.
  - Existing `test_one_chip_per_signed_in_player`,
    `test_register_and_cancel_one_player`, `test_the_map_panel_registers_too`
    keep passing (update label lookups through `_chips` if needed): no
    regression on the map panel.
- The catalog consistency test proves the new keys exist in every locale.

### Docs
- `docs/user-guide.md`: Stores tab row and the TCG+ registration section —
  "Under each event, **Register on TCG+:** lists your signed-in players; click
  one to register them (it turns green, *registered*), click again to cancel."
- Changelog: "style: label the store event register row and show registered players in green".

### Done when
- [ ] Screenshots of a Stores card with one player registered and one not,
      plus one mid-request, in dark and light themes; same on the Map panel.
- [ ] New keys in all seven locales; catalog test passes.
- [ ] Lint, `metadata -m` and the full `uv run pytest` clean.
- [ ] Item and `docs/todo/6-store-entry-chips.png` deleted.

## 7. Filter the Stores tab by registered player

**Why:** The Stores tab lists every store event near home, and there is no way
to see only the ones a player is registered for
([screenshot](docs/todo/7-registered-filter.png): a long list of cards each with
a "+ ·Estrela·" chip; finding the ones Estrela is in means scrolling the whole
list). The Tournaments tab already has this for tickets: the **who's going**
dropdown (`RegionalsView._going`, "All tournaments" / "Someone's going" / one
player). Independent of item 6; either order.

**Goal:** A dropdown on the Stores tab's filter bar, "All events" / "Anyone
registered" / one entry per signed-in player, shows only the events those
players are entered in on TCG+, and is remembered between runs.

### Behaviour
- Placed in the first filter row, between the search field and the type menu:
  `ft.Dropdown`, `dense=True`, `width=240`,
  `leading_icon=ft.Icons.HOW_TO_REG`.
- Options: "All events" (key `""`), "Anyone registered" (key `GOING_ANYONE`,
  `"*"`), then one option per player signed in to TCG+, by handle, key = player
  ID as text, in the Players tab's order. Players not signed in aren't listed:
  their entries can't be known.
- "All events": no filtering (today's behaviour).
- One player: only events where `services.entries.entered(player_id,
  event_id)` is `True`. "Anyone registered": events where it's `True` for any
  signed-in player. `None` (entries not read yet) counts as not registered.
- It combines with search, type menu, Favourites only and Show past (AND), and
  the type menu's counts reflect it (it's applied in `_unfiltered_by_type`).
  Registered events in the past show only with **Show past** on.
- Nobody signed in: the dropdown is disabled (greyed) with tooltip "Sign a
  player in to TCG+ on the Players tab to filter by entries"
  (`entry.filter.needs_players`); value forced to "All events".
- Saved player gets signed out or deleted: the saved value no longer matches
  an option, so it falls back to "All events" (as `_render_going` does for
  tournaments) and that is saved.
- Registering or cancelling from a card while filtered re-renders the list,
  so a cancelled event leaves a one-player filter at once.
- Empty result: the existing empty state shows with the text "No events with
  these players registered." (`entry.filter.empty`) when this filter is the
  reason (the list without it isn't empty), else the usual text.
- Remembered in `settings.json` under `view.stores.registered` (string, like
  `RegionalFilters.going`); default `""`.
- The store page (click a store's name) ignores the filter, as it ignores the
  other filters today (`store_events`).

### Out of scope
- The Map tab's store pins (`map_stores.py`); no filter there.
- The Tournaments tab's who's going filter: unchanged apart from sharing the
  option builder (step 2).

### Implementation
1. `src/bounty_board/domain/preferences.py`, `StoreFilters`: add
   `registered: str = ""` with a docstring like `RegionalFilters.going`. Check
   the settings adapter loads files without the field (defaults apply) by
   grepping how `going` was added; add a settings test if none covers missing
   keys.
2. `src/bounty_board/ui/views/` new module `player_filter.py`: move the option
   building and fallback out of `RegionalsView._render_going` into one class
   `PlayerFilter(dropdown, all_text, anyone_text, tip, needs_players)` with
   `set_players(players)` and `picked() -> frozenset[int] | None` (the
   current `_going_players` logic). Grep `_render_going` / `_going_players`
   callers and switch `regionals.py` to it — DRY, the user's hard rule; the
   who's going tests in `tests/ui/test_going.py` must pass unchanged.
3. `src/bounty_board/ui/views/store_entry.py`: add
   `EntryActions.players -> list[Player]` (read-only property over
   `_players`) and `EntryActions.entered_by(event_id, player_ids) -> bool`
   (`True` when any listed player's `entered` is `True`), so the view doesn't
   reach into `services.entries` itself.
4. `src/bounty_board/ui/views/stores.py`: create the dropdown with
   `PlayerFilter`, add it to the first filter row, feed it
   `self._entry.players` after `self._entry.refresh()` in `refresh`, apply
   `picked()` in `_unfiltered_by_type` through `entered_by`, save it in
   `save_into` (`f.registered`), and call `self._changed()` on select so it is
   saved and re-rendered. Pick the empty-state text as in Behaviour.
5. Same file: update the module docstring (filters list).
6. `src/bounty_board/i18n/locales/*.json`, all seven, new `entry.filter`
   block: `all` (en "All events", de "Alle Events", es "Todos los eventos",
   fr "Tous les événements", gl "Todos os eventos", it "Tutti gli eventi", ja
   "すべてのイベント"), `anyone` (en "Anyone registered", de "Jemand
   angemeldet", es "Alguien inscrito", fr "Quelqu’un inscrit", gl "Alguén
   inscrito", it "Qualcuno iscritto", ja "誰かが登録済み"), `tip` (en "Only
   events these players are registered for on TCG+", translated likewise),
   `needs_players` (en "Sign a player in to TCG+ on the Players tab to filter
   by entries"), `empty` (en "No events with these players registered.").
   Write real translations for every key in every locale; no missing keys.
7. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on every edited
   file, `metadata -c` on `player_filter.py`.

### Tests
- `tests/ui/test_player_filter.py` (new): options for 0, 1 and 2 players;
  disabled with tooltip when none; `picked()` for "", "*" and an ID; a saved
  ID of a missing player falls back to "".
- `tests/ui/test_store_entry.py` (or `test_stores.py`):
  - `test_registered_filter_keeps_one_players_events`: ran in event A, ana in
    B; picking ran shows only A.
  - `test_registered_filter_anyone`: "Anyone registered" shows A and B, not C.
  - `test_registered_filter_counts_unknown_as_not_registered`.
  - `test_registered_filter_combines_with_search_and_types`: the type menu
    counts drop with the filter.
  - `test_cancelling_while_filtered_removes_the_card`.
  - `test_registered_filter_is_remembered_and_falls_back_when_signed_out`:
    `save_into` writes `registered`; after signing ran out it reads "".
  - `test_registered_filter_empty_state_text`.
- `tests/ui/test_going.py`: passes unchanged after step 2 (proves the
  extraction didn't change the Tournaments tab).
- Settings round-trip test: an old `settings.json` without `registered`
  loads with `""`.

### Docs
- `docs/user-guide.md`, Stores row: "Filter by entries: **Anyone registered**
  or one player shows only the events they're registered for on TCG+."
- `docs/architecture.md`: mention `player_filter.py` if it lists the view
  modules.
- Changelog: "feat: filter the stores tab by the player registered on TCG+".

### Done when
- [ ] Screenshots: the dropdown open, filtered to one player, and disabled with
      nobody signed in; dark and light themes.
- [ ] The choice survives a restart; a signed-out player's filter falls back
      to "All events".
- [ ] Tournaments who's going filter still works (tests and a manual check).
- [ ] New keys in all seven locales; catalog test passes.
- [ ] Lint, `metadata -m`/`-c` and the full `uv run pytest` clean.
- [ ] Item and `docs/todo/7-registered-filter.png` deleted.

## 8. Add a "Hide to tray" button to the window header

**Why:** The only way to send Bounty Board to the tray today is to close the
window with **Settings → System → Keep running in the tray when I close the
window** turned on (`close_to_tray`, default off; `DesktopApp._on_window_event`
in `ui/app.py`). With it off, closing quits, so there's no way to tuck the
window away and keep alerts coming without changing a setting first. Minimising
leaves it on the taskbar. The tray icon itself (`adapters/windows/tray.py`,
Open / Check now / Quit) always runs, so hiding is always safe.

**Goal:** A small "Hide to tray" icon button at the top right of every tab,
right of **Check now**, hides the window at once; the app keeps running and
alerting in the tray, and **Open Bounty Board** in the tray menu (or starting
the app again) brings it back.

### Behaviour
- Header, right of **Check now**: `ft.IconButton(ft.Icons.SOUTH_EAST,
  icon_color=tk.MUTED, tooltip="Hide to tray — keeps running and alerting;
  open it again from the tray icon")` (`shell.hide_to_tray_tip`). Icon-only and
  muted: it's a secondary action next to the primary **Check now** (CTA
  hierarchy). `SOUTH_EAST` points to the tray corner of the Windows taskbar;
  check it renders in the app's Material icon font, and if not use
  `ft.Icons.MINIMIZE`.
- Click: the window's state is saved (placement, tab, filters, as on close),
  then the window is hidden (`window.visible = False`). Logged at INFO:
  "window hidden to the tray".
- Works whatever `close_to_tray` is set to; the setting still only decides
  what the window's close button does.
- Coming back: tray **Open Bounty Board**, a double-click on the tray icon
  (its default item), or launching the app again (single-instance listener)
  shows the window as now (`DesktopApp.show`), on the same tab with the same
  filters.
- A check running when you hide keeps running; its alerts still arrive.
- Saving the state fails (`OSError`): logged as ERROR as `_persist` does
  today, and the window still hides (losing the placement isn't a reason to
  refuse).

### Out of scope
- Changing the tray menu or the close button's behaviour.
- A keyboard shortcut for hiding.
- Showing a "still running in the tray" balloon after hiding.

### Implementation
1. `src/bounty_board/ui/app.py`: add a public `hide()` that posts a new
   `async _hide()` through `_post` (thread-safe, same as `show`/`quit`).
   `_hide` calls `self._persist()`, logs "window hidden to the tray", sets
   `self._page.window.visible = False` and `self._page.update()`.
2. Same file: in `_on_window_event`'s `CLOSE` branch, replace the persist /
   log / hide lines with `await self._hide()`, so closing to the tray and the
   button share one path (DRY). Keep a distinct log line for the close case
   ("window closed: still running in the tray") inside the branch before the
   call so logs still tell the two apart.
3. Same file: pass `on_hide=self.hide` to both `Shell(...)` calls (`main` and
   `_relabel`); grep `Shell(` first — the tests build `Shell(fake_page,
   services)` without it.
4. `src/bounty_board/ui/shell.py`: `Shell.__init__` takes
   `on_hide: Callable[[], None] | None = None`; when given, add the
   `IconButton` from Behaviour after `self._check` in `header`; when `None`
   (tests, previews) there's no button. Update the module docstring
   ("header with check status, Check now and Hide to tray").
5. `src/bounty_board/i18n/locales/*.json`, all seven, under `shell`:
   `hide_to_tray_tip` — en "Hide to tray — keeps running and alerting; open
   it again from the tray icon", de "In den Infobereich ausblenden – läuft
   weiter und meldet sich; über das Symbol im Infobereich wieder öffnen", es
   "Ocultar en la bandeja: sigue funcionando y avisando; vuelve a abrirla
   desde el icono de la bandeja", fr "Masquer dans la zone de notification :
   l’app continue et vous alerte ; rouvrez-la depuis son icône", gl "Agochar
   na bandexa: segue funcionando e avisando; ábrea de novo desde a icona da
   bandexa", it "Nascondi nell'area di notifica: continua a funzionare e ad
   avvisarti; riaprila dall'icona", ja "タスクトレイに隠す — 動作と通知は続きます。トレイの
   アイコンから再び開けます". No locale may miss it.
6. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on every edited
   file.

### Tests
- `tests/ui/test_app.py` (uses the existing `app` / `window` fixtures):
  - `test_hide_saves_state_and_hides_the_window`: `asyncio.run(app._hide())`
    → `window.visible is False` and the settings hold the placement/tab.
  - `test_hide_works_with_close_to_tray_off`: setting off, `_hide` still
    hides and doesn't destroy the window.
  - `test_hide_still_hides_when_saving_fails`: make `settings.update` raise
    `OSError`; the window is hidden and an ERROR is logged (`caplog`).
  - `test_show_after_hide_brings_the_window_back`: `_hide` then `_show` →
    visible, not minimised.
  - `test_close_hides_to_the_tray_when_asked` and
    `test_close_quits_by_default_and_saves_state` keep passing (the refactor
    of step 2 changes nothing for them).
  - `test_hide_after_quit_is_skipped`: after `_quit`, `app.hide()` doesn't
    post anything (the `_post` guard).
- `tests/ui/test_views.py` (or a new `tests/ui/test_shell.py`):
  - `test_header_has_hide_button_when_given`: `Shell(fake_page, services,
    on_hide=spy)` has an `IconButton` with the tooltip; clicking calls `spy`.
  - `test_header_has_no_hide_button_without_callback`.
- `tests/desktop/` (real window, if the harness supports it): click the
  button and assert the window is no longer visible.

### Docs
- `docs/user-guide.md`, the "Closing the window" line: add "Or press the
  ↘ button at the top right to hide the window to the tray right away,
  whatever this setting says."
- `README.md`: if it lists tray behaviour, mention the button.
- Changelog: "feat: add a hide to tray button to the window header".

### Done when
- [ ] Screenshot of the header with the button and its tooltip, dark and
      light themes.
- [ ] In the real app, with `close_to_tray` both off and on: the button hides
      the window, the tray icon stays, alerts still arrive, and tray **Open**
      brings it back on the same tab.
- [ ] The log shows "window hidden to the tray".
- [ ] New key in all seven locales; catalog test passes.
- [ ] Lint, `metadata -m` and the full `uv run pytest` clean.
- [ ] Item deleted from `TODO.md`.

## 9. Move "pick home on the map" from the Map tab into Settings → Home location

**Why:** The Map tab's corner button stack (`MapView._camera_buttons` in
`src/bounty_board/ui/views/map.py`) has four buttons: zoom in, zoom out, show
every pin, and a house-with-plus icon (`self._pick_button`,
`ft.Icons.ADD_HOME_OUTLINED`) that turns on "click the map to set home". Setting
home is a one-time setup step, but the button sits on the map every time it is
opened, next to controls used all the time, where it is clutter and easy to hit
by accident. Settings already has a **Home location** section (`home_section`
in `src/bounty_board/ui/views/settings/place_system.py`) with a place field,
**Set** and **Clear**, so the map pick belongs there.

**Goal:** The map's corner stack has three buttons (zoom in, zoom out, show
every pin). Settings → Home location gets a **Pick on map** button next to
**Set** and **Clear**; clicking it switches to the Map tab in picking mode,
where the next click on the map sets home, exactly as the old button did.

### Behaviour
- Map tab, normal use: no house button; the corner stack is zoom in, zoom out,
  show every pin.
- Settings → Home location: the row is `[field] [Set] [Clear] [Pick on map]`.
  **Pick on map** is an `ft.TextButton` with `ft.Icons.ADD_LOCATION_ALT_OUTLINED`:
  a secondary action with the same weight as Clear, while Set stays the tonal
  primary (CTA hierarchy rule).
- Clicking **Pick on map**: the rail selects Map, the Map tab shows, the saved
  open tab becomes `"map"`, and the map is in picking mode: the status line
  shows the `map.picking` text in the info colour and a **Cancel** text button
  (`common.cancel`, `ft.Icons.CLOSE`) shows right after it. Cancel replaces the
  old way out (clicking the house button again, which showed ✕).
- In picking mode, a click on the map saves that point as home
  (`services.geocoding.set_home_at`), triggers a check
  (`scheduler.trigger_check()`, so store events are searched around the new
  home), shows the `map.home_set` message, leaves picking mode and hides Cancel.
  Same as today's `_on_tap`.
- **Cancel** leaves picking mode without saving; the status line goes back to
  the pin counts.
- Clicking pins, chips or zoom buttons while picking keeps picking mode on;
  only a map tap or Cancel ends it, as today.
- Leaving the Map tab while picking and coming back: still picking (the state
  lives on `MapView`, which stays mounted), so Cancel is still there.
- Picking mode is not saved between runs: it is a one-shot action, not a
  setting.
- After home is picked on the map, Settings shows the new label and coordinates
  the next time it is opened (`SettingsView.refresh` rebuilds on open), with
  **Clear** enabled.
- `SettingsView` built without a shell (`SettingsView(page, services)`, as the
  tests do): **Pick on map** is not shown, because there is no map tab to open.

### Out of scope
- The place field, **Set** and **Clear** behaviour.
- The home pin on the map and how it is drawn.
- Other ways to pick home (no right-click menu on the map).

### Implementation
1. `src/bounty_board/ui/views/map.py`: delete `self._pick_button` and its entry
   in `_camera_buttons`. Replace `_toggle_picking` with a public
   `start_picking()` (sets `self._picking_home = True`, logs
   `"home pick on the map started"`) and a private `_stop_picking()` (sets it
   False, logs `"home pick on the map ended"`, then `self._refresh_and_update()`).
   `start_picking` only sets state, like `focus()`: `Shell._show_tab` refreshes
   the tab right after, so it must not update a control that may not be on the
   page yet. Use a module logger `logging.getLogger("bounty_board.ui.views.map")`
   (add it if the module has none; no `print`).
2. Same file: add `self._cancel_pick = ft.TextButton(t("common.cancel"),
   icon=ft.Icons.CLOSE, visible=False, on_click=lambda _: self._stop_picking())`
   and put `ft.Row([self._status, self._cancel_pick], spacing=8)` where
   `self._status` sits in `self.control`. In `refresh()`, set
   `self._cancel_pick.visible = self._picking_home`. In `_on_tap`, call
   `self._stop_picking()` where it calls `_toggle_picking()` today.
3. Same file, module docstring: replace "The home button under the zoom buttons
   picks the home location by clicking the map: the base for distances and
   store events." with "Settings → Home location's Pick on map opens this tab
   in picking mode: the next click on the map sets home, the base for distances
   and store events."
4. `src/bounty_board/ui/shell.py`: add `def pick_home_on_map(self) -> None`
   that calls `self._map.start_picking()` then `self._open_map()`, and build
   `SettingsView(page, services, pick_home_on_map=self.pick_home_on_map)`.
5. `src/bounty_board/ui/views/settings/__init__.py`: `SettingsView.__init__`
   takes `pick_home_on_map: Callable[[], None] | None = None`, keeps it, and
   passes it on as `home_section(page, s, self._pick_home_on_map)`. Callers of
   `SettingsView(` (grep): `shell.py`, plus tests in `tests/ui/test_browser.py`,
   `test_stores.py`, `test_types_players_prizes.py`, `test_views.py`,
   `test_views_state_and_map.py`; the keyword default keeps them all working.
6. `src/bounty_board/ui/views/settings/place_system.py`: `home_section` takes
   `pick_on_map: Callable[[], None] | None`. When given, append
   `ft.TextButton(t("settings.home.pick_on_map"),
   icon=ft.Icons.ADD_LOCATION_ALT_OUTLINED, on_click=lambda _: pick_on_map())`
   to the row after **Clear**.
7. Every locale in `src/bounty_board/i18n/locales/` (de, en, es, fr, gl, it,
   ja), so each keeps exactly the English keys:
   - delete `map.pick_home` (no longer used);
   - add `settings.home.pick_on_map`, en "Pick on map";
   - change `map.picking`, en "Click the map where your home base is, or
     Cancel." (the old text says "click ✕", which no longer exists);
   - change `settings.home.note`, en "Used for distance badges, the distance
     filter, the map and the store event search. Looked up once via
     OpenStreetMap, or use Pick on map to click the exact point."
   Translate the three into the other six languages in the style of their
   neighbouring keys.
8. `uv run ruff format` then `uv run ruff check` on every edited `.py` (fix by
   hand, never `--fix`); `metadata -m` on every edited `.py` and `.md`.

### Tests
- `tests/ui/test_views_state_and_map.py`:
  - rewrite `test_map_pick_home_by_clicking`: a tap before picking saves
    nothing; after `view.start_picking(); view.refresh()` the status starts
    with "Click the map" and `view._cancel_pick.visible`; a tap saves the point
    (label starts "Map point"), hides Cancel, restores the counts, triggers a
    check (`wired.scheduler._force_check`) and shows a message
    (`fake_page.show_dialog` called).
  - rewrite `test_map_pick_home_can_be_cancelled`: start picking,
    `view._cancel_pick.on_click(None)`, then a tap saves nothing and Cancel is
    hidden.
  - new `test_map_corner_has_no_home_button`: `view._camera_buttons()` holds
    three `IconButton`s and none uses `ft.Icons.ADD_HOME_OUTLINED`.
  - new `test_settings_pick_on_map_opens_the_map_in_picking_mode`: build
    `Shell`, open Settings, click the button with the "Pick on map" text (find
    it with the file's `first(...)` helper); assert the rail index is
    `MAP_TAB`, `services.settings.current.view.tab == "map"` and the map status
    shows the picking text.
  - new `test_settings_without_a_shell_has_no_pick_on_map`:
    `SettingsView(fake_page, services).refresh()` has no "Pick on map" button.
- `tests/i18n/test_i18n.py`: the catalog tests pass unchanged (same keys in
  every language, no stray placeholders).
- `tests/desktop/test_settings.py` (desktop marker): new
  `test_pick_on_map_opens_the_map_and_a_click_sets_home`: click **Pick on map**
  (add `Settings.HOME_PICK_TOP` to `tests/desktop/board.py`, measured from a
  screenshot of the tab scrolled to the top, next to `HOME_CLEAR_TOP`), click
  an empty spot on the map, then `wait_until`
  `data.settings()["home"]["label"]` starts with "Map point". Drive the window
  with posted messages only, never the real mouse or keyboard.
- `tests/desktop/test_map.py`: run it to confirm `Map.ZOOM_IN` still hits; the
  stack is anchored top-right and loses its last button, so the first three
  positions should not move.

### Docs
- `docs/user-guide.md`, Map row (line 28): delete "the house button lets you
  click anywhere on the map to make that point your home (the base for
  distances and store events);", so the sentence reads "The buttons in the
  corner zoom and show every pin again; ⓘ shows the map credits."
- `docs/user-guide.md`, Home location row (line 54): "A town or city, for
  distances, the map and the store event search. Or click **Pick on map** to
  open the Map tab and click the exact point."
- Changelog under [Unreleased]: "refactor: move picking home on the map from
  the map's corner buttons to a pick on map button in settings → home
  location".

### Done when
- [ ] The Map tab's corner stack shows three buttons, no house icon
      (screenshot, light and dark).
- [ ] Settings → Home location shows **Pick on map** after **Clear**
      (screenshot).
- [ ] Clicking it opens the Map tab with the picking status and **Cancel**; a
      map click sets home, shows the message and the home pin; Cancel leaves
      without saving.
- [ ] The log shows "home pick on the map started" and "home location picked
      on the map".
- [ ] `map.pick_home` gone and `settings.home.pick_on_map` present in all
      seven locales; `map.picking` and `settings.home.note` updated in all
      seven; catalog tests pass.
- [ ] Lint, `metadata -m` and the full `uv run pytest` (plus `-m desktop`)
      clean.
- [ ] Item deleted from `TODO.md`.

## 10. Get every error and crash into the log file, with a header saying which build wrote it

**Why:** `src/bounty_board/bootstrap/logging_setup.py` already writes
`%LOCALAPPDATA%\bounty_board\logs\bounty_board.log` (everything, 5 MB × 3
backups) and `bounty_board-errors.log` (WARNING and up), but only for the
`bounty_board.*` logger tree (`propagate = False`, nothing on the root logger).
So the problems most worth diagnosing never reach the files:
- Flet logs a crashing click/change handler as `Unhandled error in 'on_<event>' handler`
  on the `flet` logger (`.venv/Lib/site-packages/flet/messaging/session.py:418`);
  `asyncio` logs failed tasks on `asyncio`. With no root handler these go to
  Python's last-resort stderr handler, which is nowhere when the app runs
  windowless (`pythonw`, the packaged `.exe`, start at logon).
- An exception that escapes a thread (`bounty-board-tray` in
  `adapters/windows/tray.py`, `bounty-board-lookups` in
  `application/scheduler.py:205`, the listener in
  `adapters/windows/single_instance.py:50`) goes to `threading.excepthook`,
  which also prints to stderr only. Same for `sys.excepthook` and
  `sys.unraisablehook`.
- A log someone sends you doesn't say which version, Python, Flet or Windows
  wrote it, where its data folder is, or where one run ends and the next
  starts; and lines from the UI, scheduler and tray threads can't be told apart.

Do this before items 11 and 12: both build on the logger set up here.

**Goal:** whatever goes wrong, in any thread or library, ends up in
`bounty_board.log` (and `bounty_board-errors.log` from WARNING up) with its
traceback, under a header that identifies the run.

### Behaviour
- Each start writes one block at INFO before anything else:
  `==== Bounty Board 0.6.0 started ====`, then one line each for
  `python 3.14.x (CPython, 64-bit)`, `flet 0.85.3`, `windows 10.0.19045`,
  `run from source` or `run from the packaged executable` (`sys.frozen`),
  `data folder <path>`, `log level INFO` (plus `(from LOG_LEVEL)` when the
  environment set it), `pid <n>`. The block is what makes a log readable by
  someone who didn't produce it.
- Every line carries the thread name and milliseconds:
  `2026-10-10 14:25:33.585 [ERROR   ] bounty-board-scheduler bounty_board.application.scheduler: …`.
  Milliseconds because scheduler and UI lines often share a second.
- A Flet handler that raises leaves `Unhandled error in 'on_click' handler` plus
  the traceback in both files (logger name `flet`).
- An exception escaping any thread is logged at ERROR on `bounty_board.crash`
  as `uncaught exception in thread <name>` with the traceback; the thread still
  ends as it does today (no behaviour change, just visibility).
  `sys.excepthook` logs `uncaught exception` the same way, then calls the
  original hook so a console, when there is one, still shows it.
- `sys.unraisablehook` (exceptions in `__del__`, finalisers) logs at WARNING on
  `bounty_board.crash`, then calls the original.
- `KeyboardInterrupt` / `SystemExit` reaching `sys.excepthook` are not logged
  as crashes (`__main__.run` already logs `interrupted`).
- Third-party loggers reach the files at WARNING and up only; `bounty_board.*`
  keeps its level (INFO, or `LOG_LEVEL`). `httpx` stays at WARNING as today.
- Shown Python warnings (`DeprecationWarning` etc.) go to the log via
  `logging.captureWarnings(True)` instead of stderr.
- Calling `setup_logging` twice (tests, the desktop harness) replaces only the
  handlers it added itself; pytest's `caplog` handler on the root logger must
  survive, or every `caplog` test that runs after it breaks.
- The last line on a clean exit stays `Bounty Board stopped`, with the uptime
  added: `Bounty Board stopped after 2 h 14 min` (`after 38 s` under a minute).
  Desktop tests that read the log (`tests/desktop/test_tray.py`,
  `test_persistence.py`, `test_products.py`) match substrings that don't change.

### Out of scope
- Changing the level from the UI and opening the logs folder (item 11).
- Exporting a diagnostics bundle (item 12).
- The sign-in window process (`adapters/tcg_plus/sign_in_window.py:273`): it
  writes `logs/sign-in-window.log` through its own `basicConfig` to the stderr
  the parent redirects; leave it.
- JSON-structured lines: the files are read by people; the text format with a
  thread column is enough.

### Implementation
1. `src/bounty_board/bootstrap/logging_setup.py`: change `LOG_FORMAT` to
   `"%(asctime)s.%(msecs)03d [%(levelname)-8s] %(threadName)s %(name)s: %(message)s"`
   (keep `DATE_FORMAT`). Grep shows `LOG_FORMAT`/`DATE_FORMAT`/`ROOT_LOGGER`
   are used only in this file.
2. Same file: attach the console + two rotating handlers to the **root** logger
   instead of `bounty_board`; set root to `WARNING`, `bounty_board` to the
   chosen level, and drop `propagate = False` so `bounty_board.*` flows to the
   root handlers. Name each handler it creates (module constant
   `_OWN_HANDLER = "bounty_board"` set as `handler.name`) and on a repeat call
   remove and close only handlers with that name, so `caplog`'s survives.
   Keep returning the `bounty_board` logger (callers ignore the value:
   `__main__.py:44`, `tests/desktop/harness.py:46`).
3. Same file: call `logging.captureWarnings(True)`.
4. New `src/bounty_board/bootstrap/crash_hooks.py` with `install()`: set
   `threading.excepthook`, `sys.excepthook`, `sys.unraisablehook` to functions
   that log on `logging.getLogger("bounty_board.crash")` with
   `exc_info=(type, value, tb)` and then call the saved originals (nothing is
   swallowed); skip `KeyboardInterrupt`/`SystemExit` in `sys.excepthook`
   without logging. Add `uninstall()` restoring the originals, for tests.
   Bootstrap is the composition root and may touch `sys`/`threading`
   (`tests/test_architecture.py`: "bootstrap ← anything").
5. Same file: `install_asyncio(loop)` setting `loop.set_exception_handler` to
   log `context["message"]` with `context.get("exception")` at ERROR on
   `bounty_board.crash`, then call `loop.default_exception_handler(context)`.
   `ui/app.py` may not import bootstrap (layer rule), so pass it in:
   `DesktopApp(..., on_loop=crash_hooks.install_asyncio)` and call
   `self._on_loop(asyncio.get_running_loop())` at the top of `DesktopApp.main`.
   Default `on_loop=None` keeps `tests/ui` callers working; pass it in
   `tests/desktop/harness.py` too so desktop tests cover it.
6. New `src/bounty_board/bootstrap/run_header.py` with
   `header_lines(data_dir, level_source) -> list[str]` and
   `log_run_header(logger, data_dir, level_source)` (one `logger.info` per
   line; item 12 reuses `header_lines`). Sources:
   `importlib.metadata.version("bounty-board")` (on `PackageNotFoundError`
   write `unknown` and log a WARNING; never fail start-up over it),
   `platform.python_version()`, `platform.python_implementation()`,
   `"64-bit" if sys.maxsize > 2**32 else "32-bit"`,
   `importlib.metadata.version("flet")`, `platform.version()`,
   `getattr(sys, "frozen", False)` (same test as
   `adapters/windows/self_launch.py:18`), `os.getpid()`.
7. `src/bounty_board/__main__.py`: right after `setup_logging(...)` call
   `crash_hooks.install()` then `log_run_header(...)`, both **before** the
   single-instance check, so a second start that only shows the first window
   is visible in the log. Record `time.monotonic()` at start and write the
   uptime on the `Bounty Board stopped` line. Update the module docstring.
8. `tests/desktop/harness.py`: the same two calls after its `setup_logging`.
9. Run the app from source (`uv run bounty-board`), open every tab, leave it
   idle 5 minutes, quit from the tray, read `bounty_board.log`. If any
   third-party logger writes WARNING lines on a normal idle run, set it to
   ERROR in `setup_logging` with a one-line comment saying why (as the existing
   `httpx` line does).
10. `ruff format` then `ruff check` on every edited `.py` (fix by hand, no
    `--fix`); `metadata -c` on the new files, `metadata -m` on edited ones.

### Tests
- New `tests/bootstrap/test_logging_setup.py` (plus `__init__.py` if the other
  test packages have one); a fixture removes and closes the own-named handlers
  after each test so Windows can delete `tmp_path`:
  - `test_app_lines_reach_the_main_file_with_thread_name`: INFO on
    `bounty_board.x` is in the main file with `MainThread`, not in the errors file.
  - `test_third_party_warnings_reach_the_files_and_info_does_not`: `flet`
    WARNING written, `flet` INFO not.
  - `test_errors_file_holds_warning_and_up_only`.
  - `test_log_level_env_overrides` (`monkeypatch.setenv("LOG_LEVEL", "DEBUG")`).
  - `test_a_second_setup_keeps_foreign_root_handlers`: a dummy root handler
    survives two calls, and only one set of own handlers exists.
  - `test_shown_warnings_are_logged`: `warnings.warn("x", UserWarning)` lands
    in the file under `py.warnings`.
- New `tests/bootstrap/test_crash_hooks.py` (fixture calls `uninstall()`):
  - `test_a_thread_crash_is_logged_with_its_traceback`: a thread raising
    `RuntimeError("boom")`; `caplog` has `uncaught exception in thread`, the
    thread name and `boom`.
  - `test_sys_excepthook_logs_and_calls_the_original`.
  - `test_keyboard_interrupt_is_not_logged_as_a_crash`.
  - `test_unraisable_is_logged_as_warning` (call `sys.unraisablehook` with a
    `types.SimpleNamespace(exc_type=…, exc_value=…, exc_traceback=None, err_msg="x", object=None)`).
  - `test_asyncio_handler_logs_a_failed_task` (call the installed handler with
    a context holding an exception; also one with only a message).
  - `test_uninstall_restores_the_originals`.
- New `tests/bootstrap/test_run_header.py`:
  - `test_header_names_version_python_flet_windows_and_data_folder`.
  - `test_missing_package_metadata_gives_unknown_and_a_warning`.
  - `test_env_level_is_marked_from_log_level`.
- `tests/ui/test_app.py`: `test_main_hands_the_running_loop_to_on_loop` and
  `test_main_without_on_loop_still_runs`.
- `tests/desktop/test_shell.py`: `test_the_log_starts_with_the_run_header`
  (`data.log()` has the `====` line and a `flet ` line).
- Full suite `uv run pytest`, plus `uv run pytest -m desktop`.

### Docs
- `docs/user-guide.md` line 130 (`logs\` row): each run starts with a header
  naming the version; crashes anywhere in the app are written there with
  their details.
- `docs/architecture.md`: in the bootstrap part, one paragraph: handlers live
  on the root logger (third parties at WARNING, the app at its level),
  `bootstrap/crash_hooks.py` routes thread, interpreter, unraisable and asyncio
  errors into it, `bootstrap/run_header.py` writes the start block.
- `docs/development.md`: a short "Diagnosing a report" paragraph: ask for
  `bounty_board.log`; its first block names the build.
- Changelog: "Fixed: errors in window handlers, background threads and async
  tasks are written to the log file instead of being lost; each run's log
  starts with the version, Python, Flet and Windows it ran on."

### Done when
- [ ] Raising inside a button handler (temporary edit, reverted) leaves
      `Unhandled error in 'on_click' handler` + traceback in both files.
- [ ] Raising inside the tray's Check now callback (temporary edit, reverted)
      leaves `uncaught exception in thread bounty-board-tray` in both files.
- [ ] A real run's `bounty_board.log` starts with the header block and ends
      with `Bounty Board stopped after …`.
- [ ] Every line has milliseconds and a thread name.
- [ ] An idle 5-minute run writes no third-party WARNING lines (or each noisy
      logger is quieted with a comment).
- [ ] New tests pass; full suite and `-m desktop` pass; ruff clean; headers
      updated; docs and changelog written.

## 11. Add a "Detailed log" switch and an "Open logs folder" button to Settings → System

**Why:** The only way to get DEBUG lines is the `LOG_LEVEL` environment
variable (`bootstrap/logging_setup.py`), which a user of the packaged app or
of start at logon can't set. To find the logs they press **Open data folder**
in Settings → System (`ui/views/settings/place_system.py`, `system_section`)
and must know to open `logs\`. After item 10.

**Goal:** In Settings → System, under the data folder row, a switch
**Detailed log (for troubleshooting)** and a button **Open logs folder**. The
switch takes effect at once and is remembered across restarts.

### Behaviour
- Off (default): `bounty_board.*` logs at INFO, as today.
- On: `bounty_board.*` logs at DEBUG immediately (no restart); an INFO line
  `detailed log on` / `detailed log off` marks each change so a reader knows
  where the detail starts.
- Saved in `settings.json` as `debug_log` and applied at the next start
  (every setting persists between runs).
- `LOG_LEVEL` in the environment still wins (developers rely on it); the
  switch is then shown disabled, visibly greyed, with the note
  `Set by LOG_LEVEL=<value>`.
- Third-party loggers stay at WARNING either way; their DEBUG output is huge
  and not ours to read.
- **Open logs folder** opens `logs\` in Explorer; on failure a red message
  `Could not open the folder: <error>` like the data-folder button, and the
  error is logged (no silent failure).
- All new texts in all 7 locales.

### Out of scope
- The diagnostics bundle (item 12 adds its button to this row).
- Showing the log inside the app.

### Implementation
1. `src/bounty_board/domain/preferences.py`, `Settings`: add
   `debug_log: bool = False` with a one-line docstring after `browser`.
   `from_dict` gives missing keys their default, so old `settings.json` loads.
2. `src/bounty_board/bootstrap/logging_setup.py`: add `level_from_env() -> str | None`
   and `apply_level(debug: bool) -> None`, which sets `bounty_board` to
   DEBUG/INFO unless `LOG_LEVEL` is set and logs the marker line only when the
   level actually changes.
3. `src/bounty_board/application/services.py`, `AppServices`: add
   `log_dir: Path` and `log_level_env: str | None` (ui may not import
   bootstrap). Fill them in `src/bounty_board/bootstrap/container.py` from
   `paths.log_dir()` and `logging_setup.level_from_env()`; grep `AppServices(`
   and update every construction site (`tests/desktop/world.py`, the UI test
   fixtures in `tests/ui/conftest.py` / `tests/fakes.py`).
4. `src/bounty_board/bootstrap/container.py`, next to the language listener
   (line 148): `settings.subscribe(lambda s: logging_setup.apply_level(s.debug_log))`,
   plus one immediate `apply_level(settings.current.debug_log)` so a saved
   "on" holds from start. Same pair in `tests/desktop/harness.py`, which wires
   its own listeners.
5. `src/bounty_board/ui/views/settings/place_system.py`, `system_section`:
   after the data-folder row add
   `switch_setting(t("settings.system.debug_log"), …, saver(services.settings, "debug_log"))`,
   disabled with note `t("settings.system.debug_log_env", value=…)` when
   `services.log_level_env` is set; then
   `ft.TextButton(t("settings.system.open_logs"), icon=ft.Icons.DESCRIPTION, …)`.
   Extract one `_open_in_explorer(page, path)` helper used by both folder
   buttons (DRY), which also `logger.error(...)`s the `OSError`.
6. `src/bounty_board/i18n/locales/{en,es,gl,de,fr,it,ja}.json`, under
   `settings.system`: `debug_log` ("Detailed log (for troubleshooting)"),
   `debug_log_env` ("Set by LOG_LEVEL={value}"), `open_logs` ("Open logs
   folder"), translated properly in each.
7. `ruff format`, `ruff check` (no `--fix`), `metadata -m` on edited files.

### Tests
- The preferences tests in `tests/domain/`: `debug_log` defaults to False,
  round-trips through `to_dict`/`from_dict`, and an old dict without it loads.
- `tests/bootstrap/test_logging_setup.py`:
  `test_apply_level_switches_to_debug_and_back` (level and marker lines),
  `test_apply_level_logs_nothing_when_unchanged`,
  `test_env_level_wins_over_the_switch`,
  `test_third_parties_stay_at_warning_in_debug`.
- `tests/ui/test_views.py`: `test_debug_log_switch_saves`,
  `test_debug_log_switch_disabled_under_log_level_env`,
  `test_open_logs_folder_opens_the_logs_dir` (monkeypatch `os.startfile`),
  `test_open_logs_folder_failure_shows_and_logs`.
- `tests/desktop/test_settings.py`: `test_the_detailed_log_switch_is_saved`
  (`settings.json` has `"debug_log": true`, the log has `detailed log on`);
  name its position in `tests/desktop/board.py`.
- `tests/desktop/test_persistence.py`: the switch is still on after a restart.
- `uv run pytest tests/i18n`, full suite and `-m desktop`.

### Docs
- `docs/user-guide.md`: the two controls in the Settings → System description;
  in the `logs\` row (line 130) replace "The `LOG_LEVEL` environment variable
  sets the detail" with "**Detailed log** in Settings → System adds more
  detail; `LOG_LEVEL` overrides it."
- `docs/architecture.md`: mention `debug_log` where settings are described.
- Changelog: "Added **Detailed log** and **Open logs folder** to Settings → System."

### Done when
- [ ] Toggling the switch changes the following lines from INFO to DEBUG
      without a restart, with `detailed log on` in the file.
- [ ] After quit and restart the switch is still on and DEBUG lines continue.
- [ ] With `LOG_LEVEL=WARNING` set, the switch is greyed with the note.
- [ ] **Open logs folder** opens `…\bounty_board\logs` in Explorer.
- [ ] Screenshots of Settings → System in light and dark themes look tidy.
- [ ] Texts in all 7 locales; full suite and `-m desktop` pass; ruff clean;
      headers updated; docs and changelog written.

## 12. Add "Save diagnostics…" to Settings → System

**Why:** To report a problem a user has to find and attach several log files
and their rotated backups, and still nobody knows their settings or how much
data the app holds. After items 10 and 11 (it reuses the run header and sits
in the row item 11 adds).

**Goal:** A **Save diagnostics…** button next to **Open logs folder** saves one
`bounty_board-diagnostics-2026-10-10_1425.zip` wherever the user picks, ready
to attach to a report, with no personal data beyond what the logs hold.

### Behaviour
- Clicking opens the Windows save dialog (`ft.FilePicker().save_file`, as
  `ui/calendar_export.py` does), file type `.zip`, default name
  `bounty_board-diagnostics-<YYYY-MM-DD_HHMM>.zip` in local time.
- The zip holds exactly:
  - `logs/`: every file in the logs folder (`bounty_board.log*`,
    `bounty_board-errors.log*`, `sign-in-window.log`), as they are.
  - `about.txt`: the run header lines from item 10, plus theme, language,
    `debug_log`, and counts (tournaments, store events, products, players,
    unread alerts). Counts only, no rows.
  - `settings.json`: the current settings with `email.sender`,
    `email.recipient`, `telegram.chat_id`, `home.label`, `home.latitude`,
    `home.longitude` replaced by `"<set>"` or `"<empty>"`. A report gets
    shared; the shape of the settings helps, the addresses and home don't.
- The database (`bounty_board.db`) is not included: it holds saved players'
  names, emails, phones and dates of birth.
- Secrets are never included: they live in the keyring
  (`adapters/keyring_vault.py`), not in any file the zip reads.
- Cancelled dialog: nothing happens.
- Success: message `Diagnostics saved to <path>` and an INFO line
  `diagnostics saved to <path> (<n> files, <size> KB)`.
- Failure (unwritable target): red message
  `Could not save the diagnostics: <error>`, logged at ERROR with traceback.
  A single unreadable log file is skipped with a WARNING line and a note
  `<file>: could not be read (<error>)` in `about.txt`, so one locked file
  doesn't lose the rest.
- Active log files are read whole at click time (a few MB at most); a torn
  last line is acceptable.
- New texts in all 7 locales.

### Out of scope
- Uploading or emailing the bundle.
- Including the database, even anonymised.

### Implementation
1. New `src/bounty_board/application/diagnostics.py`: `Diagnostics` with
   `build(target: Path) -> DiagnosticsResult` (files, size, skipped). It takes
   the settings repository, the unit of work (for counts), the log folder path
   and a `Callable[[], list[str]]` for the header lines, and writes with
   `zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED)`. Masking lives in one
   `masked_settings(settings) -> dict` with the masked dotted paths as a module
   constant, so a new personal field is one line.
2. If the unit of work has no cheap counts, add one `counts()` method to the
   repository port and its SQLite adapter (`SELECT COUNT(*)` per table in one
   session) instead of loading rows.
3. `src/bounty_board/bootstrap/container.py`: build `Diagnostics` with
   `run_header.header_lines` (item 10) and add it to `AppServices`
   (`src/bounty_board/application/services.py`); update every `AppServices(`
   construction site (`tests/desktop/world.py`, test fixtures).
4. `src/bounty_board/ui/views/settings/place_system.py`: a
   `ft.TextButton(t("settings.system.save_diagnostics"), icon=ft.Icons.SUMMARIZE, …)`
   in the logs row; the handler runs the picker via `page.run_task`, calls
   `services.diagnostics.build(path)` and reports with `tk.show_message`.
5. Locales `src/bounty_board/i18n/locales/{en,es,gl,de,fr,it,ja}.json`, under
   `settings.system`: `save_diagnostics` ("Save diagnostics…"),
   `diagnostics_dialog` ("Save diagnostics"), `diagnostics_saved`
   ("Diagnostics saved to {path}"), `diagnostics_failed` ("Could not save the
   diagnostics: {error}").
6. `ruff format`, `ruff check`, `metadata -c` on new files, `-m` on edited.

### Tests
- New `tests/application/test_diagnostics.py` (real SQLite, as the other
  application tests):
  - `test_zip_holds_logs_about_and_masked_settings_only`.
  - `test_personal_settings_are_masked` (each path, set and empty).
  - `test_database_is_not_included`.
  - `test_about_has_counts_and_no_rows` (a saved player's name and email are
    in no file of the zip).
  - `test_an_unreadable_log_is_skipped_and_noted` (one file raises
    `PermissionError`).
  - `test_unwritable_target_raises_oserror`.
- `tests/ui/test_views.py`: `test_save_diagnostics_success_message`,
  `test_save_diagnostics_failure_shows_and_logs`,
  `test_cancelled_dialog_does_nothing` (fake service).
- `tests/desktop/test_settings.py`: the button is present in the System row
  (the native save dialog is outside the app window and isn't driven).
- `uv run pytest tests/i18n`, full suite and `-m desktop`.

### Docs
- `docs/user-guide.md`: the button in Settings → System, exactly what the zip
  holds and leaves out, and a "Reporting a problem" line: Settings → System →
  **Save diagnostics…**, attach the zip.
- `README.md`: if it has a support/issues line, point it at this button.
- `docs/architecture.md`: list `Diagnostics` among the application services.
- Changelog: "Added **Save diagnostics…** in Settings → System: one zip with
  the logs, the app and system versions and your settings with personal values
  masked."

### Done when
- [ ] The saved zip holds `logs/`, `about.txt`, `settings.json` and nothing else.
- [ ] Its `settings.json` shows `<set>`/`<empty>` for every masked field.
- [ ] A saved player's name and email appear nowhere in it outside log lines.
- [ ] Cancel does nothing; an unwritable target shows the red message.
- [ ] Texts in all 7 locales; full suite and `-m desktop` pass; ruff clean;
      headers updated; docs and changelog written.
