# Tasks

## 1. Resumable file download

- [ ] 1.1 Remove the startup `.part` cleanup and the drop guard that deletes `.part` on error in `crates/murlyka/src/model_store.rs`; verify a failed `ensure_model` call leaves `<name>.part` on disk.
- [ ] 1.2 Request with `Range: bytes=<part_len>-` when `.part` exists; append the body on `206`, truncate and rewrite from zero on `200`, and drop `.part` then repeat without `Range` on `416`; verify each status with a range-capable `TestServer` and unit tests.
- [ ] 1.3 Skip the request when `.part` already has the expected size, delete a `.part` longer than expected, and discard `.part` on SHA256 mismatch; verify with tests for a complete partial, an oversized partial and a corrupted partial.
- [ ] 1.4 Count existing `.part` bytes in progress when an attempt starts and adjust it back if the server forces a restart; rewrite `retry_after_failure_succeeds_and_removes_leftover_part_files` for resume semantics and verify progress never exceeds the total.
- [ ] 1.5 Simulate a connection cut mid-body (server closes early) and verify the next `ensure_model` call completes the file via `Range` without re-downloading the saved prefix.

## 2. Checks

- [ ] 2.1 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`.

## Workflow follow-up

- Run independent `rust-review`, address findings, open a PR, pass CI, squash-merge, archive `resume-model-download` and publish the next release tag.
