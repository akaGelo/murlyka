# Tasks

## 1. Fix paste key

- [x] 1.1 Add `paste_key()` in `crates/murlyka/src/insert.rs`: `Key::Other(9)` on macOS (ANSI V), `Key::Other(0x56)` on Windows (`VK_V`), `Key::Unicode('v')` elsewhere; use it in `run_paste_sequence`.
- [x] 1.2 Update the paste sequence tests to use `paste_key()` and add `paste_key_matches_platform`.

## 2. Specs and checks

- [x] 2.1 Add the layout-independent paste requirement to the `insert` spec delta and run `openspec validate --strict --all`.
- [x] 2.2 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`.
- [ ] 2.3 Verify live on the Mac mini after the release: paste into Terminal under the Russian layout inserts text instead of selecting all.
- [ ] 2.4 Verify live on Windows when a laptop is available: paste from Murlyka into Notepad and Windows Terminal under the Russian layout.

## Workflow

- Run independent `rust-review`, open a PR, pass CI, squash-merge, archive the change and publish the next release tag.
