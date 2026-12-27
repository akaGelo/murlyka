# Design

## Context

See `proposal.md` — Why. Constraints from the repo: AGENTS.md conventions (pure logic next to unit tests, `thiserror` in libraries, `anyhow` in the app, no `unwrap()`/`expect()` in production paths, pinned toolchain and crate versions); the archived `spike-stack` design fixes GPUI 0.3.x, `sherpa_onnx` 2.0.4 with fork libs, `cpal`, `arboard` 3.7 and `enigo` 0.6 for later changes. Dev machine has system Rust 1.100.1 (Arch, no rustup); CI runners are GitHub-hosted with rustup.

## Goals / Non-Goals

**Goals:**
- A workspace with a pure core library and one binary that compiles and is tested on Linux, Windows and macOS in CI.
- The `lifecycle` contracts expressed as a pure, exhaustively unit-tested state machine.
- Per-OS path resolution and a per-user single-instance guard, both tested.
- CI gates: fmt, check, clippy, workspace tests, `openspec validate --strict`, `cargo deny check`.

**Non-Goals:**
- GPUI window, UI tokens/themes, model download, ASR, audio capture, DraftEditor, clipboard/paste — separate changes.
- Reading or writing `config.toml` beyond path calculation (comes with `model-first-run`).
- Wayland overlay strategy, IME, packaging/signing.
- Any settings screen, tray, daemon, telemetry or global hotkey.

## Decisions

- **Workspace layout:** `crates/murlyka-core` is the pure library (`lifecycle`, `paths`, later `DraftEditor` and the state machine); `crates/murlyka` is the application boundary (binary, OS I/O, later GPUI/ASR/audio/insert adapters). Alternative: one crate with modules — rejected because the purity boundary is a project convention and keeps core tests independent from OS APIs.
- **Toolchain and editions:** `rust-toolchain.toml` pins `1.100.1` with `rustfmt` and `clippy` components; edition 2024, `rust-version = "1.100"`. CI installs the same 1.100.1. Dependency versions are explicit in `Cargo.toml` and locked by `Cargo.lock`.
- **State machine shape:** `AppState` enum carries only what the specs observe (`Download { downloaded_bytes, total_bytes, failed }`, `Welcome`, `Record(RecordPhase)`, `Finalizing`, `Inserting`, `NoMic`, `Error`, `Closed(Outcome)` with `Outcome::{Inserted, Cancelled}`). `Event` covers download progress, download finished (`intro_seen` selects `welcome` or `record.preparing` so the intro is never repeated), download failed, retry, try, model ready/fail, finish request with `draft_empty`, final text ready, insertion done, no-mic (from either recording phase), mic retry and cancel. `reduce(state, event) -> AppState` is pure and total: invalid events return the state unchanged. `startup_state(has_model, intro_seen)` encodes the startup matrix. No effects/actor machinery in this change — the window layer will derive actions from state changes when it arrives. Alternative: `StateMachine` struct with interior state — rejected, a fold over an enum is simpler to test and reason about.
- **Persistence of the intro flag:** the transition out of `welcome` records the intent; the `config.toml` write (with the `intro_seen` flag) is implemented in `model-first-run`, where the first-run flow lives. In this change `startup_state` takes `intro_seen` as an input.
- **Single instance:** `InstanceLock` in the app crate uses `std::fs::File::try_lock` (stable since Rust 1.89, works on Unix and Windows) on `<cache_dir>/murlyka.lock`. `TryLockError::WouldBlock` maps to `InstanceError::AlreadyRunning`; the guard owns the `File`; the lock is released when the process exits; the lock file is not unlinked (avoids races). A second launch exits with status 0 and prints nothing. Alternative: `fs4`/`fd-lock` crates — rejected, std suffices; `single-instance` IPC crate — rejected, extra dependency for the same behavior.
- **Paths:** `murlyka_core::paths` resolves dirs from injected env values (no direct `std::env` access in core): Linux `$XDG_CONFIG_HOME/murlyka` or `$HOME/.config/murlyka`, `$XDG_CACHE_HOME/murlyka` or `$HOME/.cache/murlyka`; macOS `$HOME/Library/Application Support/murlyka`, `$HOME/Library/Caches/murlyka`; Windows `%APPDATA%\murlyka`, `%LOCALAPPDATA%\murlyka\cache`. Lock file is `<cache_dir>/murlyka.lock`. The app builds the env snapshot from `std::env::var_os`.
- **Entry point in this change:** `main` handles `--version` first (prints `murlyka <version>`, exit 0, no dirs/lock); default flow resolves dirs, creates the cache dir, acquires the lock (exit 0 silently if already running), computes `startup_state` with `has_model = false, intro_seen = false` as a placeholder and exits 0. The real window/session loop replaces the placeholder in `record-window`. This keeps the binary runnable and the lock exercised without inventing UI.
- **CI:** `.github/workflows/ci.yml` on push/PR to `main` and `workflow_dispatch`: `check` matrix on ubuntu/windows/macos (toolchain 1.100.1 + rustfmt/clippy; `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`); `openspec` job on ubuntu (`@fission-ai/openspec@2.4.2`, `openspec validate --strict --all`); `deny` job on ubuntu (`cargo deny check` with `deny.toml`: advisories, license allow-list, bans, sources). No Linux GUI system packages yet — GPUI arrives later.
- **Errors:** core exposes typed `thiserror` errors; the binary uses `anyhow` and returns `ExitCode`; no `unwrap`/`expect` outside tests.

## Risks / Trade-offs

- [CI workflow is first added on `main`; first run may reveal runner-specific issues] → The apply step runs the same commands locally; the coordinator pushes and fixes the workflow before archiving.
- [`cargo deny` config syntax changes between versions] → Keep `deny.toml` minimal (advisories, licenses, bans, sources) and let the CI job validate it; pin no extra crates beyond `thiserror`/`anyhow`.
- [Windows `try_lock` semantics differ from Unix `flock`] → The lock guard is tested in CI on all three OS via the same unit tests.
- [Placeholder exit after boot] → Documented; no external behavior promised beyond `--version` and single-instance exit until `record-window` lands.

## Open Questions

None that change this change's scope. Deferred to later changes: Wayland overlay strategy (LayerShell vs AnchoredPopup), IME, human EN/mixed ASR check, terminal paste, resume behavior for interrupted downloads, the `config.toml` schema details.
