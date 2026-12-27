# Tasks

## 1. Workspace scaffold

- [x] 1.1 Add root workspace `Cargo.toml` (members `crates/murlyka-core`, `crates/murlyka`; resolver 3; edition 2024; `rust-version = "1.100"`), `rust-toolchain.toml` pinned to `1.100.1` with `rustfmt` and `clippy`, `.gitignore` entry for `/target`, and both crate manifests with explicit dependency versions (`thiserror` in core, `anyhow` in the app); verify `cargo check --all-targets` passes.
- [x] 1.2 Add `crates/murlyka-core/src/lib.rs` exposing `paths` and `lifecycle`, and `crates/murlyka/src/main.rs` stub; verify `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` pass.

## 2. Paths

- [x] 2.1 Implement `murlyka_core::paths`: resolve config dir, cache dir and lock file from injected env values per OS (Linux XDG defaults and overrides, macOS Library dirs, Windows APPDATA/LOCALAPPDATA); unit tests next to the code cover defaults, overrides per OS and the lock path; verify `cargo test -p murlyka-core paths`.

## 3. Lifecycle state machine

- [x] 3.1 Implement `murlyka_core::lifecycle`: `AppState`, `Event`, `reduce(state, event)` and `startup_state(has_model, intro_seen)` matching specs/lifecycle — startup matrix, download progress/failure/retry/verified, welcome and try, preparing/listening, model failure, empty-draft guard, finalizing, hidden inserting, insertion done, Esc cancel from every non-closed state, no-mic and retry, error retry → download; invalid events return the state unchanged.
- [x] 3.2 Write unit tests next to the code: table-driven cases for every allowed transition, invalid events as no-ops, indefinite wait keeps the state, `Closed` is terminal, `startup_state` matrix; verify `cargo test -p murlyka-core lifecycle`.

## 4. Single instance and entry point

- [x] 4.1 Implement `InstanceLock` in `crates/murlyka/src/instance.rs` using `std::fs::File::try_lock` on a given lock path with typed error `AlreadyRunning` on `WouldBlock`; the guard holds the file for its lifetime; unit tests cover first acquire, second acquire → `AlreadyRunning`, re-acquire after drop; verify `cargo test -p murlyka instance`.
- [x] 4.2 Implement `main.rs`: `--version` prints `murlyka <version>` and exits 0 without touching directories or the lock; default flow resolves dirs from env, creates the cache dir, acquires the instance lock (exit 0 silently when `AlreadyRunning`), computes `startup_state(false, false)` placeholder and exits 0; integration tests in `crates/murlyka/tests/cli.rs` verify `--version` output/status and a normal run with isolated env dirs; verify `cargo test -p murlyka`.

## 5. CI and checks

- [x] 5.1 Add `.github/workflows/ci.yml` (push/PR to `main` and `workflow_dispatch`): `check` matrix on ubuntu-latest/windows-latest/macos-latest with toolchain 1.100.1 + rustfmt/clippy running `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`; `openspec` job on ubuntu with `@fission-ai/openspec@2.4.2` running `openspec validate --strict`; `deny` job on ubuntu running `cargo deny check` with `deny.toml` (advisories, license allow-list, bans, sources); verify the local gate commands pass and the workflow YAML parses.
- [x] 5.2 Coordinator pushes a branch and confirms the CI run is green on all jobs (check matrix, openspec, deny) before this change is archived.
- [x] 5.3 Run the full gate set locally: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict`; all pass.
