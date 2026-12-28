# Design

## Context

See `proposal.md` — Why. Current pieces that shape the change:

- `murlyka_core::draft::DraftEditor` already keeps the recognizer's cumulative `raw` text, deleted character spans and inserted punctuation signs `(offset, char)` in character indices, renders the visible draft and reconciles edits on partial/final revisions.
- `Session` is pure and maps keys to `Key::{Enter, Space, Escape, Backspace, Sign(char), Other}`; `window.rs` translates GPUI keystrokes via `key_char` (so Russian layout already arrives as the typed Cyrillic character) and renders the draft as plain text.
- Audio capture runs on the CPAL callback thread and feeds the engine thread through an unbounded `mpsc` channel; recognition is independent of the window thread. Typing therefore cannot pause capture or recognition — the only thing that can pause is merging incoming partials into the visible draft.

## Goals / Non-Goals

**Goals:**

- Type any printable character at the draft end, erase it with Backspace, and keep dictation running.
- Preserve typed text across partial revisions and the final text, joining it cleanly with recognized speech.
- Freeze visible partial merges during active typing and apply the latest cumulative partial after a short pause.
- Switch finish semantics to Enter only, with Space as a typed space, and update all user-facing copy.

**Non-Goals:**

- Cursor, caret, selection, arrow-key movement, in-middle editing, undo/redo or clipboard shortcuts.
- IME composition, dead-key sequences or multi-character text input (only single-character `key_char` keystrokes).
- Changes to audio capture, the recognition engine, model download or session lifecycle.
- Changing punctuation sign behavior (repeat-ignore and model dedupe).

## Decisions

### Key mapping and session keys

- `Key` becomes `Enter | Escape | Backspace | Char(char) | Other`; `Space` and `Sign` variants are removed.
- `map_keystroke`: reject `control`, `alt`, `platform`; allow `shift`; map named `enter`, `escape`, `backspace`; map `space` to `Char(' ')`; otherwise take a single-character `key_char` (or the single-char ASCII key fallback), reject control characters, and return `Char(ch)` for any printable character. Russian and English letters come from `key_char`; F-keys, Tab and multi-character composition fall through to `Other`.
- In `Session::press`, `Char(ch)` calls `editor.type_char(ch)` in recording states, `Backspace` calls `editor.backspace()`, and only `Enter` reaches `press_finish`. Space on an empty draft is ignored rather than triggering the empty-draft hint.
- No caret is introduced: the existing draft text widget stays a plain text element, so there is nothing blinking. Typed text simply appears at the end.

### Draft editor

- Extend each insertion with a kind: `Insertion { offset: usize, ch: char, kind: InsertKind }`, `InsertKind::{Sign, Text}`. A character in `.,!?;:` is a `Sign`; any other printable character, including space, is `Text`. All offsets stay character (Unicode scalar) indices.
- API: replace `add_sign`/`delete_last_word` with `type_char(&mut self, ch: char) -> bool` and `backspace(&mut self) -> bool`; keep `apply_partial`, `apply_final`, `draft`, `raw`, `reset`.
  - `type_char` ignores control characters; rejects signs on an empty draft or repeated as the last character (existing sign rules); ignores Space on an empty draft; otherwise anchors the character after the last visible item like `add_sign` does today.
  - `backspace` first drops trailing typed whitespace, then removes the last visible typed character and its hidden trailing whitespace when the last visible source is an insertion; when the last visible source is recognized raw text it deletes the last visible word including its punctuation as today. Erasing removes insertion entries and reindexes references, so erased text cannot return.
- `shift_end_insertions` keeps working for all insertions at `old.len()` when the unfinished word completes with glued alphanumeric text: typed text moves after the completed word; the renderer below adds the separating space.
- `raw_has_sign_at` dedupe applies only to `InsertKind::Sign`; typed letters are never dropped because the model has the same character.
- Rendering normalizes joins: consecutive whitespace collapses to one space, leading/trailing whitespace stays hidden, and a synthetic separator space is inserted across a `Raw`↔`Text` boundary when a typed word meets recognized text without whitespace (typed word after recognized text, or recognized word after typed text). `Sign` insertions stay attached with no separator. Separator spaces are marked with a `Sep` source in the mapping so deletion and word mapping ignore them.
- Existing deletion/revision reconciliation (`apply_partial` prefix fast path, `rebase_edits`, deleted-span relocation) stays and is extended to carry insertion kinds.

### Deferred partials while typing

- `Session` gains `deferred: bool` and `pending_partial: Option<String>`. A `Char` or `Backspace` key in a recording state sets `deferred = true`.
- While `deferred`, `SessionEvent::Partial` only stores the latest cumulative text in `pending_partial`; the editor and visible draft are not touched. Capture and the engine keep running unchanged, so audio is never lost.
- `SessionEvent::TypingPaused` clears `deferred` and applies the latest pending partial through `editor.apply_partial`; later partials apply immediately until the next typing edit. `Enter` flushes the pending partial before the empty-draft check so speech recognized during typing still leads to completion, and the final text reconciles the complete captured session. Leaving recording clears the deferral state.
- `window.rs` owns the wall-clock deadline like the existing empty-hint deadline: `TYPING_PAUSE = 800 ms`, reset on every typing edit while `session.partials_paused()` is true; the 33 ms ticker dispatches `TypingPaused` when it expires and clears it on state change. The timer only gates visual merging, never audio.

### Copy

- Draft hint line: `[Backspace] стереть · печатай, что не выговорить`.
- Welcome lead: «Привет! Это Мурлыка — я слушаю тебя и бережно записываю каждое слово, а что не выговорить — можно напечатать: я не перестану слушать.»
- Welcome key line: «Enter — вставить · Esc — отмена» (no Space); record footer already lists Enter/Esc only and stays as is.
- README key table, `docs/mockup.html` and the `AGENTS.md` v1 keys line are updated to match (Enter finishes, Space types a space, any printable character appends, Backspace erases typed characters then words).

## Risks / Trade-offs

- Breaking Space habit → Enter is the only finish key; welcome, footer, README and mockup state it explicitly.
- IME/dead keys/multi-character input unsupported → single `key_char` only; unsupported input is ignored, not corrupted; can be added later with a real text-input entity.
- Frozen draft for a long typing burst delays visible speech → audio is queued in the engine as usual and the latest cumulative partial plus the final text include everything; 800 ms idle pause keeps the draft calm under fingers.
- Typed text anchored to a mid-revision partial could land oddly → reconciliation keeps typed insertions, moves them past a word that completes, and joins with one space; covered by editor and session tests.
- Auto-separator on `Raw`↔`Text` boundaries may surprise around non-sign punctuation (e.g. `%`) → separator only triggers for typed word characters meeting recognized text; signs stay attached; user can still type a space explicitly.
