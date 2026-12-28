# Tasks

## 1. Focus return

- [ ] 1.1 In `crates/murlyka/src/focus.rs` add Linux-only `FocusReturn` (`capture` via `XGetInputFocus`, ignoring none/pointer-root and errors; `restore` via `XSetInputFocus` to the saved window or pointer-root fallback) with a no-op non-Linux version; change `give_keyboard_focus` to return `bool`, use `revert_to = InputFocus::POINTER_ROOT`, and check the request synchronously so an unmapped popup reports failure.
- [ ] 1.2 In `crates/murlyka/src/window.rs` capture `FocusReturn` in `SessionView::new`, store it in the view, retry the initial focus attempt on each ticker tick until `give_keyboard_focus` returns `true`, and restore focus in `close_window` before `window.remove_window()` (covering Esc, finish/hide and every exit path).
- [ ] 1.3 Run gates: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`; verify with an Xvfb + i3 smoke that focus goes target → popup → target after Esc, the process exits 0, and no stray processes remain.

## 2. Coordinator

- [ ] 2.1 PR CI green (check matrix, openspec, deny), squash-merge, archive the change.
