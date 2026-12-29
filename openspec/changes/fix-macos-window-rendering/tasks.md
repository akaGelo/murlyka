# Tasks

## 1. macOS rendering fix

- [x] 1.1 Enable the `font-kit` feature on the `gpui_platform` dependency so the macOS backend uses the real text system instead of `NoopTextSystem`; verify `cargo check --all-targets` on Linux.
- [x] 1.2 Hide the native macOS titlebar/traffic lights when the window opens via `set_native_titlebar_visibility(false)` under `cfg(target_os = "macos")`; verify compilation on macOS.
- [x] 1.3 Build a local macOS test app with the fix and `sherpa` dylibs on the owner's Mac mini; verify text renders, native traffic lights are gone, and the app captures/recognizes speech.

## 2. Integration checks

- [x] 2.1 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and `openspec validate --strict --all`.
- [ ] 2.2 Run independent `rust-review`, open a PR, pass CI, squash-merge, archive `fix-macos-window-rendering` and publish the next release tag.
