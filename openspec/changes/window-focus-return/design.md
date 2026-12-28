# Design

## Context

See `proposal.md` — Why. `crates/murlyka/src/focus.rs` currently calls `x11rb` `set_input_focus(InputFocus::NONE, xid, CURRENT_TIME)`. In x11rb the first argument is `revert_to`; passing `InputFocus::NONE` means that destroying the focused popup leaves X11 focus on no window. The helper also runs once on the first ticker tick and ignores errors, so an unmapped popup fails silently and never gets focus. Reproduction under Xvfb + i3: target window focused, popup gets focus, Esc exits the process with code 0, then `XGetInputFocus` is empty (`xdotool getwindowfocus` fails) until `i3-msg restart`.

## Goals / Non-Goals

**Goals:**
- Remember the X11 window focused before the first focus grab and restore it when the murlyka window closes or hides (Esc, finish, any exit).
- Make `XSetInputFocus` for the popup use `revert_to = PointerRoot` so abrupt window destruction does not leave focus on none.
- Retry the initial popup focus request on the ticker until X11 accepts it; stop retrying once accepted.
- Keep Windows/macOS behavior untouched (no-op helper).

**Non-Goals:**
- Insertion into the target window and the final focus choreography for paste (`focus-and-insert`).
- Wayland-native focus handling.
- Changing screens, lifecycle, copy or dependencies.

## Decisions

- **Saved focus type (`focus.rs`):** Linux-only `FocusReturn` struct:
  - `capture() -> Self`: connect with `RustConnection::connect(None)`, `get_input_focus()?.reply()?.focus`, ignore `None`/`PointerRoot` (0/1) and own errors, store `Option<u32>`.
  - `restore(self)`: if an XID was saved, `set_input_focus(InputFocus::POINTER_ROOT, xid, CURRENT_TIME)` and flush; if that fails or no XID was saved, set focus to pointer root (or root window with revert_to `PointerRoot`) so the X server is never left on `None`. All errors ignored.
  - On non-Linux `FocusReturn` is a zero-sized no-op with the same `capture`/`restore` API.
- **Popup focus (`focus::give_keyboard_focus(window) -> bool`):** get the XID from `HasWindowHandle` (`XcbWindowHandle`/`XlibWindowHandle`), connect, call `set_input_focus(InputFocus::POINTER_ROOT, xid, CURRENT_TIME)` and check the request synchronously (`check()` + flush) so a not-yet-mapped window returns `false`; return `true` on success. Non-X11 handles and non-Linux return `true` (nothing to wait for).
- **Window wiring (`window.rs`):** `SessionView` stores `focus_return: FocusReturn` captured in `SessionView::new` before any popup focus attempt. `initial_focus_done` is set only when `give_keyboard_focus` returns `true`; while it is false the ticker calls `window.focus(&focus_handle, cx)` and `give_keyboard_focus(window)` each tick. After success, no periodic refocus; explicit clicks still call `refocus`. `close_window` restores the saved focus before `window.remove_window()` so the popup destruction does not alter the restored target focus. Both cancel/exit and finish/hide paths go through `close_window`.
- **Verification:** unit gates plus an Xvfb + i3 smoke: target `xterm` focused before launch, popup focused while open, after Esc focus is back on the target window (`xdotool getwindowfocus` equals target) and the app exits with code 0; after graceful exit no window is left without focus and no stray processes remain.

## Risks / Trade-offs

- [The previously focused window may be gone when restoring] → `XSetInputFocus` error is ignored and the fallback points X11 at pointer root.
- [Capturing focus after the popup already grabbed it] → `FocusReturn::capture` runs in `SessionView::new`, before the first ticker focus attempt; GPUI does not call `XSetInputFocus` itself, so the saved XID is the previous target window.
- [Native platform focus handling on macOS/Windows] → unchanged; helper compiles to no-ops outside Linux.

## Open Questions

None. Deferred: focus behaviour for text insertion in `focus-and-insert`.
