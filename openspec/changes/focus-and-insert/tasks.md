# Tasks

## 1. Pure insertion policy

- [x] 1.1 Add `murlyka-core::insert` (exported from `lib.rs`): `InsertError` (clipboard unavailable/write failed, input unavailable, paste failed), wait constants `120 ms` / `500 ms`, clipboard/paste/sleeper traits and helpers `prepare_text` (read previous text, write final text) and `finish_insertion` (wait, paste, wait, restore previous text or clear, restore even on paste failure); unit tests with mock adapters for order/timings, restore text, clear empty/non-text, write failure, paste failure restoration and ignored restore failure.
- [x] 1.2 Run `cargo test -p murlyka-core insert` and `cargo clippy --all-targets -- -D warnings`.

## 2. Platform focus targets

- [x] 2.1 Extend `crates/murlyka/src/focus.rs` with Windows `FocusReturn` (`GetForegroundWindow`/`IsWindow`/`SetForegroundWindow` via `windows-sys` 0.61.2) and macOS `FocusReturn` (`NSWorkspace.frontmostApplication` pid, `NSRunningApplication::runningApplicationWithProcessIdentifier` + `activateWithOptions(empty())` via `objc2`/`objc2-app-kit`), keeping the Linux X11 implementation and no-op fallback; cfg-gated target dependencies in workspace/app manifests.
- [x] 2.2 Capture `FocusReturn` in `window::run` before `cx.open_window` and pass it into `SessionView::new`; keep restoring it in `close_window` before `window.remove_window()`.

## 3. Clipboard paste adapter and window flow

- [x] 3.1 Add `crates/murlyka/src/insert.rs` with `arboard` 3.7.0 (`default-features = false`) and `enigo` 0.6.1: `PreparedInsertion::prepare(text)` creates clipboard, reads previous text (`ContentNotAvailable` -> none, other errors -> `ClipboardUnavailable`), writes final text, creates `Enigo` (`InputUnavailable`), and an async/step API to send Ctrl+V (Cmd+V via `Key::Meta` on macOS), always releasing the modifier, restore previous text or clear the clipboard, and map errors.
- [x] 3.2 Update `Session` with `insert_error: Option<InsertError>`, `insertion_failed`, `retry_insertion` and remove the temporary dead-code expectation on `final_text`; unit tests for failure state, retry clearing, Esc cancel and same final text reuse.
- [x] 3.3 Replace the no-op seam in `window.rs::complete_final`: on `inserting` run `PreparedInsertion::prepare`; on error store it in the session, keep the window visible and render the insertion failure screen (status «осечка», title «Не получилось вставить», explanation «Проверь доступ к буферу обмена и разрешение на управление вводом (Accessibility / Input Monitoring на macOS) — и попробуем ещё раз.», «Попробовать снова», Esc hint); on success spawn a GPUI foreground task (120 ms timer, paste, 500 ms timer, clipboard restore, log errors without text, `cx.quit()`), hide window first via `close_window` so focus is restored before paste; wire the retry button and Esc close; verify the event loop stays alive with the window removed until restore completes.
- [x] 3.4 Run the full gates (`cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`) and the `--features sherpa` check/build when `SHERPA_ONNX_LIB_DIR` exists; run Xvfb + i3 smoke for focus return and adapter-level clipboard save/write/restore/paste where feasible; no stray processes left.

## 4. Coordinator

- [ ] 4.1 PR CI green (check matrix ubuntu/windows/macos, openspec, deny; update `deny.toml` if new licenses require), squash-merge, archive the change.
