# Tasks

## 1. Core audio conversion

- [x] 1.1 Add `murlyka-core::audio`: `TARGET_SAMPLE_RATE_HZ`, `SampleEncoding` with little-endian `decode` for F32/F64/I16/U16/I32/U32/I8/U8, and `AudioError` (thiserror); unit tests per encoding including silence and extremes and an unsupported-format error; verify `cargo test -p murlyka-core audio`.
- [x] 1.2 Implement `AudioConverter` (channel averaging downmix, 16 kHz mono fast path, `rubato` 5.1.1 `Fft<f32>` streaming resampler with `FixedSync::Input` and `audioadapter_buffers` adapters, `push` and `flush`); unit tests: 48k/44.1k/96k sine frequency and duration ratio, stereo downmix, chunked input equals single push, 16 kHz pass-through; verify `cargo test -p murlyka-core audio`.
- [x] 1.3 Add `EarlyBuffer` (in-memory FIFO: `push`, `drain`, `len`, `is_empty`), `device_labels` (unique name unchanged, empty → id, duplicate → `name (id)`) and `choose_device` (stored if available, else default, else none); unit tests for each rule; verify `cargo test -p murlyka-core audio`.

## 2. State microphone field

- [x] 2.1 Extend `murlyka-core::state::Config` with `microphone: Option<String>` (serde default, skipped when none); tests: old file without the key loads with `None`, roundtrip with a stored id; verify `cargo test -p murlyka-core state`.

## 3. App audio adapter

- [x] 3.1 Add `crates/murlyka/src/audio.rs`: `AudioError` with cpal error-kind classification, `InputDevice { id, name, label, is_default }` and `list_input_devices()` via cpal 0.18.2 (OS names, core `device_labels`, default marking); unit tests for label/choice integration and error classification; a tolerant smoke test calls `list_input_devices()` without requiring hardware; verify `cargo test -p murlyka audio`.
- [x] 3.2 Implement `Capture::start` using `cpal` `build_input_stream_raw` with `SampleEncoding` mapping and `AudioConverter` in the callback, 16 kHz chunk callback, stream errors via an `mpsc` channel exposed by `Capture`, `play()` on start, drop stops; verify `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` clean on a machine where capture unit tests do not require audio devices.

## 4. CI and verification

- [x] 4.1 Update `.github/workflows/ci.yml` Linux `check` job to install `pkg-config` and `libasound2-dev` before cargo steps; verify the workflow YAML parses.
- [x] 4.2 Run the full gate set: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`; all pass.
- [x] 4.3 Coordinator: PR CI green on all jobs (check matrix, openspec, deny; update `deny.toml` allow-list if cargo-deny reports new licenses), squash-merge, archive the change.
