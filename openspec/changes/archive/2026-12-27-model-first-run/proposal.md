# Proposal

## Why

The skeleton has the lifecycle state machine and per-OS paths, but a first run has no model to dictate with. The app must fetch the pinned GigaAM-v4 ONNX streaming package with visible progress, verify every file by SHA256, keep it in the OS cache, remember a one-time intro flag in `config.toml`, and stop touching the network once the model is present — otherwise the window layer has nothing to start dictation with.

## What Changes

- Add `murlyka-core::model`: the pinned GigaAM-v4 `rnnt-streaming-640ms` manifest (revision `b383b237364db47ff2e0682cde51be5396c97b7b`, 13 files, 259,064,265 bytes, per-file SHA256), model directory naming, download URL building and the presence rule (all files with expected sizes).
- Add `murlyka-core::state`: `Config { intro_seen }` with pure TOML serialization/deserialization and defaults.
- Add application config I/O: load `<config_dir>/config.toml` (missing file → defaults, malformed file → error, never silently overwritten) and atomic save (temp file + rename).
- Add application model downloader: HTTPS fetch of the 13 files into `<cache_dir>/models/<model-version>/` via `ureq`, per-file `.part` + rename, SHA256 verification, cumulative progress callback in bytes, clean error reporting; retry restarts from a clean state.
- Wire the placeholder boot: model presence and `intro_seen` select the lifecycle state; when the model is missing the binary downloads it and prints progress to stderr until the GPUI window replaces the output; a present model makes no network request.
- Update integration tests so boot paths never download the real model in CI.

## Capabilities

### New Capabilities
- `transcription`: pinned GigaAM-v4 streaming model package, cache location, download progress, SHA256 verification, error/retry and offline behavior after download.
- `state`: persistent per-user `config.toml`: OS location, TOML format, defaults, atomic writes and the one-time `intro_seen` flag.

### Modified Capabilities
None.

## Impact

- `crates/murlyka-core`: new `model` and `state` modules; new dependencies `serde`, `toml`.
- `crates/murlyka`: new `config` and `model_store` modules; new dependencies `ureq`, `sha2`.
- `crates/murlyka/tests/cli.rs`: boot tests use an isolated fake model directory.
- `deny.toml`: license/source allow-list may gain entries required by the new dependency tree.
