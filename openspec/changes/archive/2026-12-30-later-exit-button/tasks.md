# Tasks

## 1. Window buttons

- [x] 1.1 Add a `click_later` handler in `crates/murlyka/src/window.rs` that runs the existing Escape/cancel session path and finishes the click safely; verify existing `escape_cancels_every_non_closed_state` and download/error retry tests still pass.
- [x] 1.2 Add a secondary «Позже» button (`download-later`) to `render_download_screen` after the note, centered; verify it uses `button(..., false, ...)` and exits through `click_later`.
- [x] 1.3 Add a secondary «Позже» button (`error-later`) next to «Попробовать снова» in `render_error_screen`; verify both download-failure and model-error states share this screen and the button closes the app.

## 2. Docs and checks

- [x] 2.1 Update `docs/mockup.html` download and error views to show «Позже», and update the README manual checklist; verify mockup scenarios still render.
- [ ] 2.2 Build a local macOS test app and verify «Позже» closes the window on download and error screens.
- [x] 2.3 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`.

## Workflow follow-up

- Run independent `rust-review`, address findings, open a PR, pass CI, squash-merge, archive `later-exit-button` and publish the next release tag.
