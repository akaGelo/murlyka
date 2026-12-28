# Tasks

## 1. DraftEditor

- [ ] 1.1 Generalize insertions in `crates/murlyka-core/src/draft.rs` with `Sign`/`Text` kinds, implement `type_char(ch)` (sign rules, spaces, control rejection, arbitrary printable chars) and contextual `backspace()` (typed character/whitespace first, then recognized word); verify with unit tests for typing, erasing, signs and Cyrillic (`cargo test -p murlyka-core draft`).
- [ ] 1.2 Normalize joins in rendering (single space at `Raw`↔`Text` word boundaries, collapsed/repeated whitespace hidden at edges, signs kept attached and model-deduped only for signs) and keep typed insertions through `shift_end_insertions`, `rebase_edits` and `apply_final`; verify with unit tests for extension, rewritten tail, completed word, spaces and final text (`cargo test -p murlyka-core draft`).

## 2. Session model

- [ ] 2.1 Replace session keys with `Char(char)` and update `Session::press`: Enter finishes, Space types a space, Backspace calls `editor.backspace()`, empty-draft hint triggers only on Enter; verify with updated/new tests in `crates/murlyka/src/session.rs` (`cargo test -p murlyka session`).
- [ ] 2.2 Add deferred partial handling to `Session` (`deferred`, `pending_partial`, `partials_paused()`, `SessionEvent::TypingPaused`): hold partials during active typing, merge only the latest after the pause, flush pending partial on Enter before the empty-draft check, clear deferral when leaving recording; verify with tests that recognition continues, latest partial wins and final includes speech spoken while typing (`cargo test -p murlyka session`).

## 3. Window wiring and copy

- [ ] 3.1 Update `map_keystroke` in `crates/murlyka/src/window.rs` for printable RU/EN characters, Shift, Space as `Char(' ')`, and ignored Control/Alt/platform/non-printable keys; verify with unit tests covering letters in both layouts, digits, symbols, Space and modifiers (`cargo test -p murlyka window`).
- [ ] 3.2 Wire the 800 ms typing-pause deadline in `SessionView` (reset on typing edits while `session.partials_paused()`, dispatch `SessionEvent::TypingPaused` from the ticker, clear on state change) and keep the draft rendered as plain text without any caret; verify with `cargo test -p murlyka` and a live run showing speech merges after the typing pause without stopping the microphone.
- [ ] 3.3 Update the record hint «Backspace — стереть · печатай, что не выговорить», the welcome lead and key line «Enter — вставить · Esc — отмена» (no Space); verify the strings in `window.rs` tests or by reading the rendered copy and running `cargo test -p murlyka`.

## 4. Documentation

- [ ] 4.1 Update `README.md` key table and description, `docs/mockup.html` keys/draft hint/welcome screen and the `AGENTS.md` v1 keys line for Enter-only finish, Space as space and arbitrary typing; verify no stale «Enter / Space» or old Backspace wording remains in those files and `openspec validate --strict` passes.

## 5. Integration gates

- [ ] 5.1 Run the full gate set — `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict` — and verify every command passes.

## Workflow follow-up

- Run an independent Rust review of the implementation and fix findings.
- Commit, push a PR, wait for green CI, merge and archive the change.
