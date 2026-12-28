# Design

## Context

See `proposal.md` for motivation and `specs/window/spec.md` for the contract.

The record screen in `crates/murlyka/src/window.rs` puts the draft in an
absolutely positioned div (`#draft-text`) inside the `flex_1` draft area; the
div already sets `overflow_y_scroll()`, so the mouse wheel can scroll it, but
no `ScrollHandle` is tracked. GPUI exposes the scroll offset and maximum
offset only through a tracked `ScrollHandle`, and divs do not paint their own
scrollbars. The window already has a 33 ms ticker that re-renders while
recording, and the mockup in `obsidian/img/technologies/murlyka-mockup.html`
follows the draft end (`draft.scrollTop = draft.scrollHeight`).

## Goals / Non-Goals

**Goals:**

- Keep the end of a long live draft visible while the user is at the bottom.
- Let the user scroll up to read earlier text without new partials yanking the
  view back; resume following when the view returns to the end.
- Make the scroll smooth and visible (thin scrollbar), with the last line
  clear of the Backspace hint.

**Non-Goals:**

- No changes to draft text, `DraftEditor`, session state, ASR or insertion.
- No draggable scrollbar, text selection, keyboard scrolling or new window
  chrome; wheel scrolling already works.
- No new dependencies or config options.

## Decisions

### Track scrolling with a `ScrollHandle` and own the follow state

`SessionView` stores a `ScrollHandle`, the draft div calls
`.track_scroll(&handle)`, and the ticker drives programmatic scrolling.
`ScrollHandle` is the only GPUI-supported way to read offset/max offset and
set a new offset; it also provides clamping when the draft shrinks.

Follow state is sticky: `follow = true` initially and while the view is at the
end (`offset.y` within 1 px of `-max_offset.y`). A wheel event with upward
delta sets `follow = false`; scrolling back to the end sets it `true` again.
The draft container gets an `on_scroll_wheel` listener only to observe the
gesture; GPUI itself still applies the wheel offset.

Alternatives considered:

- `scroll_to_bottom()` on every draft render: simplest, matches the mockup,
  but it jumps instead of gliding and makes reading earlier text during speech
  impossible because every 640 ms partial would snap back to the end.
- Always pinning to the bottom: same problem; rejected for the same reason.

### Smooth easing in the existing ticker

Each tick, when `follow` is true, the target is the current bottom
(`-max_offset.y`); the displayed offset moves exponentially toward it with a
short time constant (about 70 ms, snap under 0.5 px) and is applied with
`set_offset(point(px(0.), y))`. Using elapsed time from `Instant` keeps the
motion stable at the 33 ms tick rate. Because `max_offset` updates during
layout, a fresh partial becomes the new target on the next tick - a one-frame
delay that is invisible, and it lets the move start from the previous position
instead of jumping. An empty draft resets the offset to `0` and restores
`follow = true`.

The ticker must notify when the animated offset changes, including while the
window is `finalizing`, where the current ticker loop still runs but does not
notify for wave animation.

Alternatives considered:

- Instant `scroll_to_bottom()`: simpler, but jerky on each partial and on
  Backspace. Rejected.
- GPUI element animations (`with_animation`): animate element properties, not
  scroll offsets; would require a custom element. Rejected.

### Thin scrollbar overlay

When `max_offset.y > 0`, render a 3 px rounded bar in the right edge of the
draft area, above the scrolling text. Its height is
`viewport * viewport / content`, clamped to a minimum (about 24 px), and its
top is proportional to `offset / max_offset`; it is positioned from the
`ScrollHandle` bounds and offsets read each tick, and a wheel event triggers a
notify so the thumb tracks manual scrolling immediately. It uses
`theme.border` and has no event handlers, so wheel events still reach the
draft. The draft's right inset grows so wrapped text does not sit under the
bar. Pure geometry (thumb top/height, at-end test, easing step) lives in small
helpers with unit tests.

Alternative considered: rely on the browser-like scrollbar of the mockup -
GPUI divs do not draw one, so a custom overlay is required.

### Bottom padding for the last line

The draft text gets bottom padding inside the scroll viewport so the final
line (with descenders) is fully visible and separated from the Backspace
hint. `ScrollHandle::max_offset` already includes padding, so the scrollbar
ratio and follow target stay correct.

## Risks / Trade-offs

- [Wheel-up during an in-flight follow animation] -> the wheel listener clears
  `follow` and animation targets the current offset, so the view stops where
  the user left it.
- [Backspace shrinks content while scrolled to the bottom] -> GPUI clamps the
  offset to the new maximum; the at-end check keeps `follow` true.
- [One-frame lag of `max_offset` after new text] -> target catches up on the
  next 33 ms tick; the easing hides the delay.
- [Scrollbar geometry from last-frame bounds on the very first long line] ->
  the ticker re-reads and redraws every frame while recording; a transient
  frame without the thumb is acceptable.

## Migration Plan

Single-binary app; no data or format changes. Revert the commit to roll back.
