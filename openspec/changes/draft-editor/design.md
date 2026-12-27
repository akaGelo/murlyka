# Design

## Context

See `proposal.md` — Why. Reference behavior: `~/ai/ai-sandbox/murmur/murmur/draft.py` and `tests/test_draft.py` (commit `470971f`). The algorithm keeps edit coordinates in the model's raw partial: deleted spans `(start, end)` and inserted signs `(offset, sign)` in code-point indices; the visible draft is rendered from the raw text minus deletions plus insertions. When the recognizer revises the partial, edits are rebased onto the new raw text: unchanged prefix/suffix stay, changed middle relocates deleted spans (search deleted text in the revised middle, nearest to its relative position; otherwise delete the word covering it so it cannot reappear), insertions near the changed suffix shift. The existing window/lifecycle code is untouched; `record-window` will own a `DraftEditor` per session.

## Goals / Non-Goals

**Goals:**
- `murlyka-core::draft::DraftEditor` in pure Rust with the same observable behavior as the reference (Backspace, punctuation signs, partial reconciliation, final text).
- Character-indexed coordinates (Unicode scalar values) matching Python string indexing for Cyrillic and other multi-byte text.
- Unit tests covering every reference scenario with fresh, neutral text plus sign validation and no-op cases.

**Non-Goals:**
- Window/key wiring, rendering, `save_atomic` of any draft state — `record-window`.
- Undo/redo, cursor movement, deleting earlier words, copying text, changing model words by hand.
- Copying Python source or tests verbatim: the internal reference's licensing question is still open, so the implementation and tests are written anew from the documented behavior.

## Decisions

- **Module and API:** `murlyka-core::draft::DraftEditor` with `new()`, `Default`, `reset()`, `raw() -> &str`, `draft() -> String`, `delete_last_word() -> bool`, `add_sign(char) -> bool`, `apply_partial(&str) -> bool`, `apply_final(&str) -> String`. `add_sign` accepts only `.,!?;:`; `apply_partial` returns `false` for empty or unchanged text.
- **State:** `raw: String`, `deleted: Vec<(usize, usize)>` (sorted, merged, clamped char ranges), `inserted: Vec<(usize, char)>` (offset in raw chars). All indices are char indices; strings are converted to `Vec<char>` for slicing so Cyrillic never slices mid-byte. `deleted` merging keeps spans sorted and coalesced; insertions keep their order.
- **Rendering (`render` → `(String, Vec<Source>)`):** mark deleted raw chars; walk raw chars, emitting insertions registered at each offset before the char; skip an insertion when the raw text already has the same sign at that offset and it is not deleted; skip deleted chars; collapse a whitespace char when the previous visible char was whitespace from an earlier non-adjacent raw index (deleted span between them); append insertions at `len(raw)`; trim trailing whitespace from items. `Source` is `Raw(usize) | Ins(usize)` so `delete_last_word` can map the trailing non-whitespace run back to raw indices and insertion indices; `end_offset` for `add_sign` is `idx + 1` for a raw char or the insertion's raw offset for a sign.
- **`delete_last_word`:** find the last non-whitespace run of the rendered draft; collect its sources; drop insertion entries for `Ins` sources (descending index removal); add a deleted span `[min_raw, max_raw + 1)` and merge. Returns `false` when the draft has no non-whitespace char.
- **`add_sign`:** reject chars outside the sign set, empty draft, and a draft already ending with the same sign; otherwise push `(end_offset, sign)`.
- **`apply_partial`:** `false` for empty or identical text. If the new text starts with `raw`: extend any deleted span ending at the old raw length by the leading non-whitespace run of the tail (so punctuation/letters glued to a deleted word stay hidden), clamp ends to the new length, shift insertions placed at the old end to the end of the word when both sides continue an alphanumeric run. Otherwise compute longest common prefix `p` and longest common suffix `q` bounded by `p`; deleted spans fully before `p` stay; spans at/after `old_mid_end = old_len - q` shift by the length delta; spans intersecting the changed middle relocate: search the deleted substring in `new[p..new_mid_end]`, pick the occurrence nearest the old relative start, else take the word bounds around the mapped span in the changed middle (`keep_from = start if start < p else p + token_start`, `end = p + token_end`); then merge and clamp. Insertions: `offset <= p` stay; `offset >= old_mid_end` with `q > 0` shift by delta; otherwise clamp to `new_len`.
- **`apply_final`:** `apply_partial(text)` then `draft()`; an empty final falls back to the last known draft through the same rules.
- **Tests:** port all reference cases (delete single/multiple/empty/punctuation; append after delete; revision over deleted tail, rewriting deleted word, touching deleted word; sign add/repeat/after delete/empty/continuation/trailing space/move with unfinished word/dedupe; backspace over inserted sign; final with deletions/sign/empty; reset) using fresh neutral Russian sentences, plus `add_sign` accepts each of `.,!?;:` and rejects others, and `apply_partial` no-op cases. Expected strings mirror the reference outcomes.

## Risks / Trade-offs

- [Subtle relocation/whitespace rules are easy to get slightly wrong] → Tests replicate every reference scenario with exact expected drafts; review compares behavior against `murmur/draft.py` cases.
- [Character indices vs byte indices] → All logic works on `Vec<char>`; no byte slicing of user or model text.
- [No integration with the window yet] → `record-window` wires the editor to keys and streaming partials; the pure API is stable for that.

## Open Questions

None. Deferred: undo/redo and cursor editing are out of v1.
