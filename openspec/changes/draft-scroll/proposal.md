# Proposal

## Why

Long live drafts grow past the height of the window and the newest words end up
below the visible area: the draft container scrolls, but nothing follows the
end of the text and no scrollbar is shown. While dictating, the user sees the
beginning of the draft and not the words currently being recognized.

## What Changes

- Follow the end of the live draft while the user is at the bottom: new
  partials, punctuation and Backspace keep the newest lines in view.
- Stop following when the user scrolls up with the wheel, and resume following
  once the draft is scrolled back to the end.
- Smoothly animate the follow scroll with the existing window ticker.
- Draw a thin scrollbar at the right edge of the draft when the text overflows.
- Add bottom padding to the draft so the last line and a partial line are not
  flush against the Backspace hint, and reset the scroll to the top when the
  draft becomes empty.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `window`: the record view draft gains follow-to-end scrolling, a manual
  scroll hold, a visible scrollbar when the draft overflows, and bottom
  padding above the Backspace hint.

## Impact

- `crates/murlyka/src/window.rs`: `SessionView` keeps a GPUI `ScrollHandle` and
  follow state, renders the draft with `track_scroll`, adds the scrollbar
  overlay and ticker-driven easing; a small pure scroll helper with unit
  tests.
- `crates/murlyka-core/src/draft.rs` and `crates/murlyka/src/session.rs`: cheap
  `is_empty()` checks so the 33 ms ticker skips rendering the draft text.
- No changes to session state machine, ASR, insertion or config.
- Updates the `window` spec.
