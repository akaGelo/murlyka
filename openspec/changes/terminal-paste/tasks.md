# Tasks

## 1. Terminal paste shortcut

- [x] 1.1 Add `is_terminal_identifier(&str) -> bool` to `murlyka-core::insert` with case-insensitive exact/substring matching for Herdr App (`herdr-app`/`herdr`), kitty, xterm, Alacritty, WezTerm, foot, GNOME Terminal, Konsole, xterm variants, Windows Terminal/conhost/mintty/PuTTY and macOS terminal bundle ids; unit tests for positive and negative identifiers.
- [x] 1.2 Extend `FocusReturn` in `crates/murlyka/src/focus.rs` with `terminal: bool` and `is_terminal(&self) -> bool`: Linux queries `WM_CLASS` of the captured XID via `x11rb`; Windows uses `GetClassNameW` on the captured HWND; macOS checks `bundleIdentifier`/`localizedName`; fallback returns false. Keep all errors best-effort.
- [x] 1.3 Capture `terminal_target` in `window::run` before `open_window` and pass it to `SessionView`; change `PreparedInsertion::prepare(text, terminal: bool)` and `EnigoKeys::send_paste` to send Ctrl+Shift+V for terminal targets on Linux/Windows, Ctrl+V otherwise, Cmd+V on macOS, always releasing pressed modifiers; update all call sites and tests.
- [x] 1.4 Run gates (`cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`), build with `--features sherpa` when `SHERPA_ONNX_LIB_DIR` exists, and run Xvfb + i3 smoke: focus return unchanged; terminal target receives Ctrl+Shift+V (Herdr class identification covered by classifier test; verify with a real terminal under Xvfb where feasible) and non-terminal gedit still pastes with Ctrl+V.

## 2. Coordinator

- [ ] 2.1 PR CI green (check matrix ubuntu/windows/macos, openspec, deny), squash-merge, archive the change.
