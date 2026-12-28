# Proposal

## Why

The live draft only accepts punctuation signs and word deletion, so anything the recognizer gets wrong — English terms, names, abbreviations that are awkward to pronounce — can only be fixed after insertion. Murlyka should let the user type any text and erase it right in the draft while dictation keeps listening, so hard-to-say fragments can be typed without stopping the microphone.

## What Changes

- **BREAKING**: Space no longer finishes dictation; it types a space. Enter is the only finish key, and it still blocks an empty draft with the existing hint. Esc keeps cancelling.
- Any printable character (letters, digits, punctuation, Russian and English layouts, Shift) appends to the end of the live draft. There is no blinking cursor or in-middle editing; text is entered and erased at the draft tail.
- Backspace erases the last user-typed character (with trailing typed spaces); once the tail is recognized speech it deletes the last word as before. Typed text and recognized speech join with a single space; punctuation signs keep their attached look and model dedupe.
- While the user is actively typing, the window keeps capturing audio and recognizing speech, but does not merge incoming partials into the visible draft until a short pause in typing. Then the latest cumulative partial merges after the typed text; finishing with Enter applies the final text and includes everything spoken while typing.
- UI copy: the draft hint becomes «Backspace — стереть · печатай, что не выговорить», the welcome text mentions typing and lists only Enter/Esc, and the footer keeps Enter/Esc hints. README, interactive mockup and `AGENTS.md` key notes are updated.
- Capabilities: `editing`, `window` and `streaming-draft` delta specs.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `editing`: arbitrary typed characters, backspace over typed text vs speech words, space joining and typed-text survival through partial revisions and final text.
- `window`: Enter-only finish, Space as a typed space, printable-key mapping in RU/EN layouts, no cursor, updated record hint and welcome copy.
- `streaming-draft`: recognition and capture keep running during typing while visible partial updates are deferred until a short typing pause; final text still covers the complete session.

## Impact

- `crates/murlyka-core/src/draft.rs`: generalized insertions (typed text vs punctuation signs), contextual backspace, whitespace joining, reconciliation tests.
- `crates/murlyka/src/session.rs` and `crates/murlyka/src/window.rs`: key model, deferred partials with a typing-pause deadline, updated copy and rendering.
- `README.md`, `docs/mockup.html`, `AGENTS.md`; no new dependencies, no changes to audio capture or the recognition engine.
