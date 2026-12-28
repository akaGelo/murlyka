# Proposal

## Why

On i3 the first real launch left the keyboard dead after the window closed: `focus::give_keyboard_focus` steals X11 input focus with `XSetInputFocus` using `revert_to = None` and never remembers the previously focused window. When the override-redirect popup is destroyed, X11 leaves focus on no window, so no application receives keys until `i3-msg restart`. The single focus attempt on the first tick also ignores errors, so a popup that is not mapped yet can stay unfocused. This change restores focus to the previous window and makes focus acquisition reliable.

## What Changes

- Linux X11 focus helper: capture the currently focused window with `XGetInputFocus` before the first `XSetInputFocus`; restore it with `XSetInputFocus` when the window closes or hides (Esc, finish, exit), before `remove_window`; use `revert_to = PointerRoot` as a safety net so abrupt window destruction never leaves focus on none; report whether the focus request was accepted.
- Window loop: capture the saved focus when the view is created; retry the initial focus request on each tick until X11 accepts it (window mapped), then stop stealing focus; restore focus in `close_window`.
- Other platforms keep native focus handling (no-op helper).
- Add the `Focus returns on close` requirement to the `window` capability.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `window`: adds focus restoration when the window closes or hides and reliable initial focus acquisition on X11.

## Impact

- `crates/murlyka/src/focus.rs`, `crates/murlyka/src/window.rs`.
- No new dependencies; no changes to lifecycle states, copy, or UI layout.
