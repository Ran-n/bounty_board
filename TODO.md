[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/09 15:08:55.992964 )
[//]: # (+ Revised: 	2026/10/27 15:09:49.589814 )
[//]: # ( ---------------------------------------------------------------------- )

# TODO

The backlog. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise.

Next item number: 16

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

## 15. Answer TCG+ entry questionnaires in the app

**Why:** Clicking a player's chip ("Register on TCG+:" row on a store event
card, Stores tab and Map tab store panel,
`src/bounty_board/ui/views/store_entry.py`) on an event whose TCG+ entry
asks a questionnaire doesn't register. The app shows `entry.outcome.needs_site`
("This event needs a step only the TCG+ site can do…") and opens the
event's TCG+ page, so the user has to sign in on the website and register
there. The path is: the adapter sets `EntryConditions.questionnaire=True`,
`domain/store_entries.py` `entry_blocker` returns `NEEDS_SITE`, and
`store_entry.py` `FINISH_ON_SITE` opens the page. The app can already do
everything else in that registration. It isn't rare: a read-only scan on
2026-10-27 found 71 of 778 upcoming English store events with a
questionnaire, all the same two required radio questions ("Have you played
One Piece Card Game before?" Yes/No, and "How did you notice this event?"
with 5 options).

**What TCG+ sends and expects** (found 2026-10-27):
- `tests/fixtures/tcg_plus_questionnaire.json`: a real
  `before_application_questionnaire` answer (event 6739627).
  `success.items[]` each have `id` (int), `type` (int), `title`, `answer_list`
  (list of option strings), `required` (bool) and `order` (int). Optional
  `sub_questions` (follow-up questions shown depending on an answer) can
  also appear. Beside `items` are `questionnaire_summary` (an intro text to
  show above the questions) and `is_individual`.
- `type` comes from master data `input_type_en`: 2 checkbox, 3 textarea,
  4 radio, 5 number, 6 pulldown. The real questionnaires seen so far are
  all radio.
- `tests/fixtures/tcg_plus_apply_answers.json`: the `POST
  /api/user/event/apply/{id}` body. This one is **not a recorded request**.
  It was built from the TCG+ website's own code (`/dist/js/bundle.js`,
  `sendAnswer` and the questionnaire form template), the same way the
  adapter's other calls were found. Each `questionnaire_items` entry is
  `{"id": "<question id as a string>", "answer": <...>, "title": <question
  title>}`, sorted by id. For radio and pulldown, `answer` is the chosen
  option's **text**. For checkbox it is the chosen texts joined with ","
  (in the order they were ticked). For textarea and number it is the
  typed text. Sub-question answers also carry `"sub_question": true`.
  Because the body wasn't recorded, verify it once with a real register
  (Done when).
**Goal:** clicking the chip on such an event shows the event's questions in
place, under the chip row, as form fields. The user answers them and
presses Register, and the player is entered with those answers, without
leaving the app.

### Behaviour
- Event without a questionnaire: unchanged (a click registers straight away).
- Event with a questionnaire, all question types supported: the chip row is
  replaced in place (the same way `_confirm` replaces it for a withdraw) by
  `questionnaire_summary`, then the questions in `order`. Free text becomes
  a multiline `TextField`, number a numeric `TextField`, single choice
  (radio or pulldown) a `RadioGroup`, multiple choice `Checkbox`es. Under them come a filled
  "Register" button and a "Keep" text button that brings back the chip row.
  There is no dialog (inline editing preference).
- Required questions are marked with "*". Register stays disabled (and
  visibly dimmed) until every required question is answered.
- Register sends the answers. The outcome is reported like today
  (`_report`): registered, waiting list, refused with TCG+'s reason, or
  needs address.
- Any question type the app doesn't recognise means the whole
  questionnaire stays on the website: `NEEDS_SITE` and the TCG+ page opens,
  as today. Log a WARNING naming the event and the unknown type, so that
  type can be added later. Never send a partial answer set.
- If TCG+ refuses the answers (a validation error naming
  `questionnaire_items`), report it as `REFUSED` with TCG+'s words. The
  existing `_Refused.reason()` does this. Keep the answers on screen so the
  user can fix them.
- Team, ID check and new terms still give `NEEDS_SITE`, unchanged.
- Answers are not saved between runs: they belong to one event's entry. A
  half-filled form is dropped on "Keep" or app restart. This is a
  deliberate exception to "persist all settings", because answers are
  entry data, not settings.

### Out of scope
- Team entries, My Number / face checks, accepting new terms.
- Questionnaires TCG+ asks after an event (`user_post_questionnaire_due_date`).
- Editing answers after registering.

### Implementation
1. `src/bounty_board/domain/store_entries.py`: add a `QuestionKind`
   StrEnum (`TEXT`, `NUMBER`, `SINGLE`, `MULTIPLE`), a frozen
   `Question(id: int, kind, title, required, options: tuple[str, ...])`
   and a frozen `Answer(question_id: int, values: tuple[str, ...])` (one
   value for text, number and single choice, the ticked option texts for
   multiple). Replace `EntryConditions.questionnaire: bool`
   with `questions: tuple[Question, ...] = ()` and `unsupported_questions:
   bool = False`. In `entry_blocker`, `NEEDS_SITE` covers
   `unsupported_questions` (not `questions`). Add
   `missing_answers(questions, answers) -> list[Question]` for the
   required ones left blank. Update the module docstring.
2. `src/bounty_board/adapters/tcg_plus/account.py`: `_has_questionnaire`
   becomes `_questions(token, event_id) -> tuple[tuple[Question, ...],
   bool]`. Map `type` with `INPUT_TYPES = {2: MULTIPLE, 3: TEXT, 4:
   SINGLE, 5: NUMBER, 6: SINGLE}` (pulldown is shown as single choice
   too). Sort by `order`. An unknown `type` or any non-empty
   `sub_questions` sets the flag and logs a WARNING: sub-questions depend
   on earlier answers and haven't been seen live yet. A missing `id`,
   `type` or `title` raises `SiteLayoutError` (no silent failure). Keep
   the INFO line "TCG+ event %d has a questionnaire (%d questions)". `register(token, event_id, answers:
   Sequence[Answer] = ())` builds `questionnaire_items` exactly as
   described above (string id, option text, "," join, title, sorted by
   id). Update the module docstring's call list.
3. `src/bounty_board/application/ports/store_entries.py`
   `TcgPlusAccountApi.register`: add the `answers` parameter. Grep every
   caller and implementation (`account.py`, `tests/fakes.py` `register`)
   and update all of them.
4. `src/bounty_board/application/store_entries.py`: split `register` into
   `questions(player_id, event_id) -> EntryResult | tuple[Question, ...]`
   (reads conditions, returns the blocker, else the questions, possibly
   empty) and `register(player_id, event_id, answers=())`. `register`
   re-reads the conditions, refuses with `REFUSED` when
   `missing_answers` is non-empty, then calls the API. Re-reading means a
   questionnaire that changed in between is never answered with stale
   IDs. Log at INFO the number of answers sent, never their text.
5. `tests/fakes.py`: `conditions_for` keeps working. Record the answers
   passed to `register` (`self.answers_for[event_id]`).
6. `src/bounty_board/ui/views/store_entry.py`: a click calls `questions`
   first. Empty → register as today. A blocker → `_report`. Otherwise
   store the slot in `self._answering: dict[Slot, tuple[Question, ...]]`,
   and `row()` builds `_questionnaire(v, player)` in place of the chips
   (like `_confirming`). Include the answering state in `key()` so the
   card cache rebuilds. Register is disabled until `missing_answers` is
   empty. Use `tk` helpers and theme roles (no hard-coded colours). Don't
   put an `expand` child in a `Row(wrap=True)`: it renders a grey box
   (memory note).
7. Every locale in `src/bounty_board/i18n/locales/` (de, en, es, fr, gl,
   it, ja): add `entry.questionnaire_title` ("TCG+ asks before entering
   {name}:"), `entry.questionnaire_submit` ("Register"),
   `entry.questionnaire_required_tip` ("Answer the questions marked *
   first"), `entry.outcome.missing_answers`. Reword `entry.outcome.needs_site`
   to say "a questionnaire the app can't show". No key may be missing in
   any language.
8. Lint and headers: `ruff format` then `ruff check` (fix manually, no
   `--fix`) on every edited `.py`, and `metadata -m` on every edited file.

### Tests
- `tests/domain/test_store_entries.py`: `entry_blocker` lets questions
  through and blocks `unsupported_questions`. `missing_answers` for blank
  text, no choice and an optional question left blank (not missing). Plus
  a hypothesis property test: any answer set that covers every required
  question yields no missing answers.
- `tests/adapters/tcg_plus/test_account.py` (respx, built from the
  fixtures): questions parsed with kinds, labels, choices and required
  flags. An unknown type sets the flag and logs a WARNING. A missing key →
  `SiteLayoutError`. 404 → no questions. Register sends
  `questionnaire_items` exactly equal to the recorded
  `tcg_plus_apply_answers.json` shape (golden comparison). A refusal on
  `questionnaire_items` → `REFUSED` with TCG+'s words.
- `tests/application/test_store_entries.py`: `questions` returns the
  blocker, empty, or questions. `register` with missing answers is refused
  without calling the API. The answers reach the fake. A token renewal
  mid-flow still sends the answers.
- `tests/ui/test_store_entry.py`: a click on a questionnaire event shows
  the fields in place of the chips. Register is disabled and dimmed until
  the required ones are answered. Keep restores the chips. A successful
  register shows the green chip. Unsupported → message and TCG+ page
  opened (the existing test at line ~141 is rewritten for this). The
  answering state is not persisted.
- Rendered real-app UI (`-m desktop`): baseline screenshots of the
  questionnaire row, in light and dark themes and in the locale with the
  longest `entry.questionnaire_*` strings (measure by character count over
  the 7 locale files). Review them by eye before accepting them as
  baselines.

### Docs
- `docs/user-guide.md` line ~116 (the "needs a step only the TCG+ website
  can do" bullet) and line ~179 (Register limitations): questionnaires are
  answered in the app, and only unrecognised question types, teams, ID
  checks and new terms still go to the website.
- `docs/architecture.md` `StoreEntries` row (line ~66):
  "questionnaire/team/ID check" → questions answered in place,
  unsupported questionnaire/team/ID check send the user to the site.
- `src/bounty_board/adapters/tcg_plus/account.py` and
  `domain/store_entries.py` module docstrings.
- Changelog: "answer TCG+ entry questionnaires in the app instead of
  finishing on the TCG+ website".

### Done when
- [ ] A real questionnaire event registers from the app, and
      TCG+'s entry list shows the player entered with the given answers.
      This is the one live check of the apply body, which was read from the
      site's code rather than recorded. If TCG+ refuses it, record the
      website's real request (DevTools > Network) and fix the fixture.
- [ ] Unknown question types still open the TCG+ page, with a WARNING logged.
- [ ] All listed tests pass, the full suite and `-m desktop` included, with
      coverage not lower than before.
- [ ] Every locale has the new keys. ruff and `metadata -m` are clean.
- [ ] user-guide, architecture and docstrings updated.
