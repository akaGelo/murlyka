# Tasks

## 1. Core model manifest

- [x] 1.1 Add `murlyka-core::model`: `ModelFile`, `ModelSpec`, `GIGAAM_V4_RNNT_640MS` with the 13 files (sizes and SHA256 from design.md), `total_bytes()`, `version_dir_name()`, `file_url(base_url, file)`, default base URL constant; unit tests verify 13 unique files, total 259,064,265, 64-hex hashes and revision-pinned URLs; verify `cargo test -p murlyka-core model`.
- [x] 1.2 Add model presence and model-dir helpers (`model_dir(cache_dir, spec)`, `is_present(dir, spec)` checking every file exists with the expected size); unit tests cover complete, missing and wrong-size cases using sparse files; verify `cargo test -p murlyka-core`.

## 2. Core config schema

- [x] 2.1 Add `murlyka-core::state`: `Config { intro_seen: bool }` with serde, `#[serde(default)]`, `from_toml`/`to_toml` and `ConfigError`; unit tests cover defaults, roundtrip and malformed TOML; verify `cargo test -p murlyka-core state`.

## 3. App config I/O

- [x] 3.1 Add `crates/murlyka/src/config.rs`: `load(config_dir)` (missing → default, malformed → error), `save_atomic(config_dir, &Config)` (same-dir temp file, `sync_all`, rename; leaves no temp file), plus `mark_intro_seen`; unit tests in a temp dir cover missing, roundtrip, malformed-not-overwritten and atomic replace; verify `cargo test -p murlyka config`.

## 4. App model store and downloader

- [x] 4.1 Add `crates/murlyka/src/model_store.rs`: `verify_file` (streaming SHA256 via `sha2`), `ensure_model(spec, model_dir, base_url, on_progress)` using `ureq` — skip files already matching size and SHA256, discard stray `.part` files, download chunk-wise to `.part`, check size and digest, rename on success, report cumulative `(downloaded_bytes, total_bytes)`; bounded connect/read timeouts, no total timeout; errors with the failing file/URL context.
- [x] 4.2 Unit tests for `model_store` with a small fake `ModelSpec` and a local `TcpListener` HTTP server: successful download with monotonic progress ending at total, checksum mismatch removes the file and fails, existing correct file is skipped, retry after failure succeeds and leftover `.part` is removed; verify `cargo test -p murlyka model_store`.

## 5. Boot wiring and integration tests

- [x] 5.1 Wire `main.rs`: after the lock, load config (error → message and exit 1), compute `has_model`, call `startup_state(has_model, config.intro_seen)`; on `Download` run `ensure_model` with throttled stderr progress (`MB / total MB (N%)`), exit 0 on success and 1 on failure; `Welcome`/`Record(Preparing)` placeholders exit 0 unchanged; never write `intro_seen` in the placeholder.
- [x] 5.2 Update `crates/murlyka/tests/cli.rs`: helper creating a fake present model directory with sparse files of expected sizes so boot does not download; tests cover `--version`, second instance with lock held, boot with present model + `intro_seen = true`, and a failing download path (base URL pointing to an unreachable local port) exiting non-zero; verify `cargo test -p murlyka`.
- [x] 5.3 Run the full gate set: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`; all pass.
- [x] 5.4 Coordinator: PR CI green on all jobs (check matrix, openspec, deny; update `deny.toml` allow-list if cargo-deny reports new licenses), squash-merge, archive the change.
