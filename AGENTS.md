# AGENTS.md

## Project

`murlyka` — local RU/EN dictation for Linux, Windows and macOS. An OS hotkey
launches one binary: it records, shows a live draft, and on Enter inserts
the text into the previously focused window and exits. No settings, tray,
history or cloud. Specs in `openspec/` are the source of truth.

## Before editing

- Read the relevant `openspec/` change/spec first.
- Use the `rust-best-practices` skill for any Rust change, `rust-review` for
  reviews, `rust-port` when porting the reference Python draft editor.
- `spike-stack` is a gate: no broad implementation until its Go/No-Go is
  recorded.

## Stack

- Rust, single native binary; no Python, Tauri, Electron or web stack.
- UI: GPUI 0.3.x (fallback only by spike result). ASR: `sherpa_onnx` 2.0.4
  with GigaAM-v4 ONNX `rnnt-streaming-640ms` (INT8, 640 ms, e2e, RU/EN, CPU).
- Audio: `cpal`; insert: `arboard` 3.7 + `enigo` 0.6 (or native APIs).
- Pin toolchain in `rust-toolchain.toml`; pin crate versions in `Cargo.toml`.

## Commands

```bash
cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test --workspace
openspec validate --strict
```

All must pass before reporting a change done. CI runs the same gates plus
`cargo audit` / `cargo deny check`.

## Conventions

- Boring, idiomatic Rust: strong types, enums over bool flags, narrow
  visibility, small functions. `thiserror` in libraries, `anyhow` in the app;
  no `unwrap()`/`expect()` in production paths.
- Keep draft editing (`DraftEditor`) and the window state machine pure and
  unit-tested, separate from GPUI and OS adapters. Unit tests next to code,
  integration tests in `tests/`.
- Never save audio or log transcripts; the only network call is the model
  download (pinned revision, SHA256 per file).
- No secrets, tokens, internal corporate URLs or home paths in the repo.

## v1 scope — do not add

History, dictionaries, LLM post-processing, cloud, multi-model, settings
screen, tray, autostart, auto-update, telemetry, global hotkey registration,
"inserted"/"closed" screens. Keys: Enter finishes, Esc cancels, Space and any
printable character type into the draft, Backspace erases typed text then the
last word, `.,!?;:` append signs to a non-empty draft.

## Gotchas

- Wayland: focus return is best-effort; fall back to inserting into the current
  window. macOS needs Mic/Accessibility/Input Monitoring; Windows UIPI blocks
  elevated windows — show a clear message, never crash.
- Buffer early audio while the model loads; deleted fragments must not reappear
  when a partial is re-recognized.
