# Proposal

## Why

The stack spike passed conditionally: Linux/X11 focus, PopUp and insert are verified, GPUI 0.3.x compiles on ubuntu/windows/macos CI, and streaming ASR works only with pinned fork libraries. Before any model download, audio capture or window code, the repository needs a real Rust skeleton with one binary, a single-instance launch guard, a pure lifecycle state machine and CI gates, so later changes land in a tested structure instead of throwaway probes.

## What Changes

- Add a Cargo workspace: pure library crate `murlyka-core` and one application binary crate `murlyka`; pin the toolchain in `rust-toolchain.toml`.
- Add `murlyka-core::lifecycle`: a pure window state machine (`download`, `welcome`, `record.preparing`, `record.listening`, `finalizing`, `inserting`, `no-mic`, `error`, `closed`) with events, effects and unit tests.
- Add `murlyka-core::paths`: per-OS config, cache and lock locations computed from environment inputs, with unit tests; no user settings yet.
- Add single-instance launch: the binary holds a per-user exclusive lock for its lifetime; a second launch exits immediately without disturbing the active session.
- Add the app entry point that resolves the startup state from persisted facts and exposes `--version`; no window, model, audio or clipboard work yet.
- Add GitHub Actions CI for ubuntu/windows/macos running fmt, check, clippy, tests and `openspec validate --strict`.

## Capabilities

### New Capabilities
- `launch`: starting the single binary via an OS hotkey, one instance per user, second launch behavior, one dictation per process.
- `lifecycle`: window states and transitions, empty-draft guard, cancel/finish semantics, resource release on exit.

### Modified Capabilities
None.

## Impact

- New: `Cargo.toml`, `rust-toolchain.toml`, `crates/murlyka-core/`, `crates/murlyka/`, `.github/workflows/ci.yml`.
- Later changes add GPUI, `sherpa_onnx` fork libraries, `cpal`, `arboard` and `enigo`; this change stays dependency-light (`thiserror`, `anyhow`).
- Specs `launch` and `lifecycle` are introduced by this change and become the baseline for all later capabilities.
