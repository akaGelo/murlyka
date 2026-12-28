# Proposal

## Why

The record window currently hides and exits as soon as the final text is ready — nothing is placed into the window the user was typing in. The TZ requires one dictation to end with the finalized text inserted into the window focused before launch (on Wayland best-effort into the current window), with the clipboard saved and restored and the process kept alive until the paste has settled. Focus capture/restore exists for Linux X11 only and the `inserting` step is a no-op seam.

## What Changes

- Remember the focused target before the window takes focus on all platforms: X11 (`XGetInputFocus`), Windows (`GetForegroundWindow`), macOS (frontmost application via `NSWorkspace`); restore focus before pasting; Wayland and missing targets fall back to the currently focused window.
- Add clipboard paste insertion: prepare (save current clipboard text, put final text, create the input injector) before hiding, then hide, wait ~120 ms, send Ctrl+V (Cmd+V on macOS), wait ~500 ms, restore the saved clipboard text or clear the clipboard if it had no text, and exit success. The process stays alive until restoration completes.
- Pure, mock-tested insertion policy in `murlyka-core::insert` (timings, previous-clipboard handling, restore-or-clear, failure ordering) and OS adapters in the app (`arboard` 3.7 text only, `enigo` 0.6, Windows/macOS focus crates).
- Insertion failure screen: when insertion cannot be prepared (clipboard unavailable/unwritable, input simulation unavailable such as missing macOS Accessibility/Input Monitoring), keep the window visible with «Не получилось вставить», explanation, «Попробовать снова» and Esc close; retry re-attempts with the same final text.
- Replace the no-op insertion seam in `window.rs` and add `insert` capability plus a lifecycle clarification for preparation failure.

## Capabilities

### New Capabilities
- `insert`: remembering and restoring the target window, clipboard paste with backup/restore, insertion failure presentation and timings.

### Modified Capabilities
- `lifecycle`: `finalizing`/`inserting` clarification — insertion preparation failure keeps the window visible with a retry action instead of hiding.

## Impact

- New deps: `arboard` 3.7.0 (`default-features = false`), `enigo` 0.6.1, Windows `windows-sys` 0.61.2, macOS `objc2` 0.6.5 + `objc2-app-kit` 0.3.2; possible `deny.toml` license updates.
- `murlyka-core::insert` (new), `crates/murlyka/src/{insert,focus,window,session}.rs`, `Cargo.toml`, `Cargo.lock`.
- Known limitation: Ctrl/Cmd+V only; terminal Ctrl+Shift+V detection and Wayland-native input injection are not part of this change.
