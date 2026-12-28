# Tasks

## 1. Config and pure helpers

- [ ] 1.1 Extend `murlyka-core::state::Config` with `paste_shortcut: PasteShortcut` (`ctrl_v` default, `ctrl_shift_v`, snake_case serde) and `wayland_restore_token: Option<String>` (skip when none); update existing tests and add parse, roundtrip and invalid-value tests.
- [ ] 1.2 Add `config::set_paste_shortcut` and `config::set_wayland_restore_token` atomic setters preserving other keys, with tests including malformed-config refusal.
- [ ] 1.3 Add pure helpers with unit tests: Wayland session detection from `WAYLAND_DISPLAY`, and the portal keycode sequence per `PasteShortcut` (Ctrl 29, Shift 42, V 47, press/release order).

## 2. Wayland portal injector

- [ ] 2.1 Add direct `zbus` dependency (version matching `Cargo.lock`, blocking API) and `crates/murlyka/src/wayland.rs`: `RemoteDesktop` session (`CreateSession`, `SelectDevices` with `persist_mode = 2` and stored `restore_token`, `Start`), restore-token callback, `NotifyKeyboardKeycode` paste, `Session.Close`; missing RemoteDesktop interface reported distinctly for the XTEST fallback.
- [ ] 2.2 Wire clipboard and injector in `PreparedInsertion`: Wayland `PasteKeys` variant sending through the portal session and closing it in `finish` after the clipboard handover wait; enigo path kept for non-Wayland and fallback.
- [ ] 2.3 Make insertion preparation asynchronous in `window.rs` (background task, single in-flight guard, window stays on the finalizing screen, `update_in` to hide or to show the failure screen; retry repeats preparation); persist `wayland_restore_token` from the portal response; denied/failed portal maps to `InsertError::InputUnavailable`.
- [ ] 2.4 Skip X11 focus capture/restore in Wayland sessions (`focus.rs`), keep `give_keyboard_focus`; unit tests for the no-restore predicate.

## 3. Chip and popover

- [ ] 3.1 Add `assets/keyboard.svg` and the footer paste-shortcut chip (only in Wayland sessions, hidden on the insertion failure screen) with «Ctrl+V»/«Ctrl+Shift+V» label; let the microphone chip shrink accordingly.
- [ ] 3.2 Add the «КАК ВСТАВЛЯТЬ» popover with «Ctrl+V — окна» and «Ctrl+Shift+V — терминалы», persist via `config::set_paste_shortcut`, one-popover-at-a-time state with session tests, Esc closes the paste popover first.

## 4. Docs

- [ ] 4.1 Update `README.md`: «Вставка на Wayland» section (portal, one-time «Allow Remote Control?», chip, `paste_shortcut`, `wayland_restore_token`), limitations bullet, manual checklist item.

## 5. Gates and live smoke

- [ ] 5.1 Run gates (`cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`); build with `--features sherpa` when `SHERPA_ONNX_LIB_DIR` exists.
- [ ] 5.2 Xvfb + i3 smoke: X11 classification, focus return, no chip, `paste_shortcut` ignored.
- [ ] 5.3 Live GNOME Wayland smoke on Yoga: first insertion shows the consent dialog and saves the token; second run pastes without dialog (ptyxis with «Ctrl+Shift+V — терминалы» chosen in the chip, zenity with Ctrl+V); chip persists `paste_shortcut`; Esc returns focus to the previous Wayland window; token survives across runs.

## 6. Coordinator

- [ ] 6.1 PR CI green (check matrix ubuntu/windows/macos, openspec, deny), squash-merge, archive the change.
