# Design

## Context

See `proposal.md` — Why. Current seam: `window.rs::complete_final` applies the final text, enters `inserting`, closes the window and immediately calls `insertion_done`/exit without inserting. `focus.rs` already has `FocusReturn` for X11 (`XGetInputFocus`/`XSetInputFocus`, captured in `SessionView::new`) and `give_keyboard_focus`. The stack spike validated the X11 scheme: restore focus to the target → set clipboard → wait ~120 ms → send Ctrl+V via `enigo` → wait ≥400 ms → restore clipboard, keeping the process alive; `gedit` accepts XTEST paste under live i3, terminals may reject synthetic input and need Ctrl+Shift+V (out of scope here). `arboard` 3.7.0 and `enigo` 0.6.1 are cached, as are `windows-sys` 0.61.2 and `objc2`/`objc2-app-kit` 0.6.5/0.3.2 for native focus capture.

## Goals / Non-Goals

**Goals:**
- Remember and restore the focused target on X11, Windows and macOS; fall back to current focus on Wayland or when the target is gone.
- Clipboard paste insertion with previous-text backup, ~120 ms pre-paste wait, Ctrl/Cmd+V, ~500 ms post-paste wait, restore previous text or clear clipboard, then exit success with the process alive until restore.
- Pure, mock-tested insertion policy in `murlyka-core::insert`; thin OS adapters in the app.
- Predictable insertion-failure screen in the window (clipboard/input preparation failure) with retry and Esc, without crashing.

**Non-Goals:**
- Terminal detection / Ctrl+Shift+V insertion.
- Wayland-native focus or input APIs (X11/XWayland and compositor default focus only).
- Restoring non-text clipboard formats (cleared instead), preserving clipboard history/primary selection.
- New settings, screens after successful insertion, or packaging/docs (`release-and-docs`).

## Decisions

### Dependencies
- Workspace: `arboard = { version = "3.7.0", default-features = false }` (text clipboard only; no image-data feature to keep the dependency graph small), `enigo = "0.6.1"` (default `x11rb` backend on Linux; native Windows/macOS backends).
- Linux focus: existing `x11rb`/`raw-window-handle`; Windows target dep `windows-sys = { version = "0.61.2", features = ["Win32_Foundation", "Win32_UI_WindowsAndMessaging"] }`; macOS target dep `objc2-app-kit = { version = "0.3.2", default-features = false, features = ["std", "NSWorkspace", "NSRunningApplication", "libc"] }` (`libc` is required for the process-identifier APIs on `NSRunningApplication`). `BSL-1.0` is added to `deny.toml` for `error-code`/`clipboard-win` pulled by `arboard` on Windows; any further new licenses are handled during the PR CI deny check.

### Target window capture and restore (`focus.rs`)
- `FocusReturn` gets three real platform implementations with the same `capture() -> Self` / `restore(self)` API plus the existing fallback:
  - Linux: existing `XGetInputFocus`/`XSetInputFocus` X11 implementation (pointer-root fallback). Under Wayland-only (no X11 connection) capture stores nothing and restore is a no-op, so focus falls back to the compositor's current window.
  - Windows: `capture` stores `GetForegroundWindow()` as `isize` (null -> none); `restore` checks `IsWindow` and calls `SetForegroundWindow`; missing window is ignored.
  - macOS: `capture` stores `NSWorkspace::sharedWorkspace().frontmostApplication().processIdentifier()` (via `objc2-app-kit`); `restore` finds `NSRunningApplication::runningApplicationWithProcessIdentifier(pid)` and calls `activateWithOptions(NSApplicationActivationOptions::empty())` (avoid the deprecated `ActivateIgnoringOtherApps` constant so `-D warnings` stays clean); missing app is ignored.
- Capture happens in `window::run` **before** `cx.open_window` (so macOS/Windows cannot capture the murlyka window itself) and is passed into `SessionView::new`. `close_window` still restores focus before `window.remove_window()`, covering Esc, finish/hide and every exit path.
- Linux/Wayland/other platforms compile without the Windows/macOS dependencies via `cfg(target_os = …)`.

### Pure insertion policy (`murlyka-core::insert`)
- Export `InsertError` (`ClipboardUnavailable`, `ClipboardWriteFailed`, `InputUnavailable`, `PasteFailed`) with `thiserror`.
- Constants: `PRE_PASTE_WAIT = 120 ms`, `POST_PASTE_WAIT = 500 ms`, `CLIPBOARD_HANDOVER_WAIT = 150 ms` (Linux grace before process exit so a clipboard manager can take the restored text).
- Traits for mock adapters: clipboard (`read_text -> Result<Option<String>, InsertError>`, `write_text`, `clear`), paste keys (`send_paste`), sleeper (`sleep(Milliseconds)` or duration). Helper functions:
  - `prepare_text(clipboard, text) -> Result<Option<String>, InsertError>`: read the previous text (`None` when there is no text), write the final text, return the previous text for later restoration. Read/write failures map to the error kinds above.
  - `finish_insertion(clipboard, keys, previous, sleeper) -> Result<(), InsertError>`: sleep 120 ms, send paste, sleep 500 ms, restore previous text or clear when `None` (restore/clear failures ignored), and return the paste error if paste failed — the restore step MUST run even when paste fails.
- Unit tests with mock clipboard/keys/sleeper verify the step order and wait durations, restoring the old text, clearing when there was no text, paste failure still restoring the clipboard, write failure not pasting, and ignored restore failures.
- The app adapter (`crates/murlyka/src/insert.rs`) implements the traits with `arboard`/`enigo`; because GPUI foreground tasks can await executor timers, the app runs the timed sequence with `cx.background_executor().timer(...)` and the same core helpers/constants (no blocking sleeps on the UI thread).

### Insertion orchestration in the window
- Preparation (foreground, while the window is still visible):
  1. `PreparedInsertion::prepare(text)` opens `arboard::Clipboard` (maps `ContentNotAvailable` to "no previous text", other errors to `ClipboardUnavailable`), writes the final text (`ClipboardWriteFailed`), and creates `enigo::Enigo::new(&Settings::default())` (`InputUnavailable`; this catches missing macOS Accessibility/Input Monitoring).
  2. On error: the session records `insert_error = Some(error)` and the window stays visible, rendering the insertion failure screen (status «осечка», icon, title «Не получилось вставить», explanation «Проверь доступ к буферу обмена и разрешение на управление вводом (Accessibility / Input Monitoring на macOS) — и попробуем ещё раз.», button «Попробовать снова», footer hint Esc закрыть). Retry clears the error and runs preparation again with the same `final_text`; Esc cancels through the normal `Cancel` path (restores focus and exits without inserting).
  3. On success: set `QuitMode::Explicit` on the app so closing the last window does not quit, spawn a GPUI foreground task (`cx.spawn`, holding the prepared clipboard and enigo on the UI thread — no Send requirement), then `close_window` hides the window and restores focus to the target. The task itself waits 120 ms (after focus restore), sends paste (`Key::Unicode('v')` with `Key::Control` on Linux/Windows or `Key::Meta` on macOS, always releasing the modifier), waits 500 ms, restores the previous text or clears the clipboard, and on Linux (`#[cfg(target_os = "linux")]`) waits the 150 ms handover grace while the clipboard owner is still alive. On success it calls `session.insertion_done()` via the weak view if still available, logs insertion errors to stderr without recognized text, and finally calls `cx.update(|cx| cx.quit())` so the process exits success only after the clipboard owner is done. The event loop stays alive with the window removed because the foreground task and `QuitMode::Explicit` keep it running (verified in the Xvfb smoke).
- `Session` gains `insert_error: Option<InsertError>`, `insertion_failed(error)`, `retry_insertion()` (clears the error) and removes the temporary dead-code expectation from `final_text`; `insertion_done` is called after paste/clipboard restoration completes (not before hiding) and is documented accordingly. Unit tests cover failure, retry, Esc cancel and final text reuse.
- `render_body`/`render_footer` handle `AppState::Inserting` with an `insert_error`: show the failure screen and Esc hint; without an error `Inserting` stays blank (window is removed).

### Verification
- Unit tests for `murlyka-core::insert` and session insertion state.
- Gates: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`; `cargo check -p murlyka --features sherpa` with local fork libs.
- Xvfb + i3 smoke: focus target `xterm` → murlyka popup → after Esc target focus again (existing focus check), and an adapter-level insertion check under `DISPLAY` that clipboard text is written, pasted into a focused target (e.g. `gedit`) and restored; app process exits 0 and no stray processes remain. If no controllable target/paste check is feasible in headless Xvfb, report exactly what was verified (clipboard save/restore and focus restore) and leave full target paste acceptance to the owner's i3 test.

## Risks / Trade-offs

- [XTEST synthetic Ctrl+V may be ignored by some terminals / apps] → Known v1 limitation; terminals needing Ctrl+Shift+V and Wayland-native input are deferred; manual checklist in `release-and-docs`.
- [Post-hide paste failure cannot be shown in the removed window] → Preparation catches clipboard/enigo creation and permission failures before hiding; failures after hiding are logged to stderr and the clipboard is still restored before exit, no panic.
- [X11 clipboard ownership] → On bare X11 without a clipboard manager the restored clipboard text lives only while the owner process runs; the 150 ms handover grace lets a clipboard manager (if present) take it before exit, and the app cannot keep a background owner process (no tray/daemon in v1).
- [Windows UIPI blocks elevated targets] → Best-effort `SetForegroundWindow`/SendInput; no crash; UIPI-specific diagnostics are a documented limitation.
- [Windows/macOS focus code compiles only in CI] → Keep it minimal, cfg-gated, and verify by the macOS/Windows CI matrix jobs.
- [Event loop may exit when the last window is removed] → Verify under Xvfb; if needed, keep the app alive via a foreground task or an App-level quit until insertion completes.

## Open Questions

None blocking. Deferred: terminal Ctrl+Shift+V detection, Wayland-native input injection, UIPI detection/message specifics, rich clipboard (image) restoration.
