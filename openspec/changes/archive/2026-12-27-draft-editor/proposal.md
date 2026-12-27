# Proposal

## Why

The recognizer produces a cumulative partial text, but the user needs to correct it live: Backspace must remove the last word, typing `.,!?;:` must append signs, and those edits must survive the recognizer rewriting its partial — otherwise deleted words reappear and inserted signs get lost. The reference behavior exists in `murmur` (`draft.py` and its tests); this change brings it into `murlyka` as pure, tested Rust logic before the window connects it.

## What Changes

- Add `murlyka-core::draft::DraftEditor`: a pure live-draft editor over the raw partial text with user deletions (word spans), inserted punctuation signs, visible-draft rendering, and reconciliation of edits when a new partial or the final text arrives.
- API: `new`, `reset`, `raw`, `draft`, `delete_last_word`, `add_sign`, `apply_partial`, `apply_final`.
- Unit tests next to the code reproducing every behavior of the reference test suite (rewritten with fresh text) plus character-index safety for Cyrillic.
- No UI wiring, no clipboard or window code yet (`record-window` uses the editor).

## Capabilities

### New Capabilities
- `editing`: user edits over the live streaming draft — Backspace removes the last word, punctuation keys append signs, edits survive partial revisions and are applied to the final text.

### Modified Capabilities
None.

## Impact

- `crates/murlyka-core`: new `draft` module; no new dependencies.
- Behavior is reimplemented in Rust from the reference contract and tests; no Python code is copied (the internal-reference licensing question stays open).
