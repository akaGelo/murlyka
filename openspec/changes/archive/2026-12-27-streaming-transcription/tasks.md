# Tasks

## 1. Core block feeder

- [x] 1.1 Add `murlyka-core::asr` with `SAMPLE_RATE_HZ = 16_000`, `BLOCK_SAMPLES = 10_240` and `BlockFeeder` (`push`, `finish`); unit tests: arbitrary chunk splits equal one-shot, exact multiple leaves no remainder, remainder flushed once on finish, empty input emits nothing; verify `cargo test -p murlyka-core asr`.

## 2. Sherpa adapter behind feature

- [x] 2.1 Add optional dependency `sherpa-onnx = { version = "2.0.4", default-features = false, features = ["shared"] }` and the `sherpa` feature in the workspace/app crate; compile-gate the module so default builds stay without native libraries; verify `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` pass without the feature.
- [x] 2.2 Implement `crates/murlyka/src/sherpa.rs`: `AsrError` (`MissingFile`, `LoadFailed`), `Recognizer::load(model_dir)` checking the four required files and building the gigaam_v4 greedy config (4 threads, endpoint disabled), `StreamingRecognizer` with `new`, `accept` (640 ms blocks, decode while ready, returns changed cumulative text) and `finish` (feeder remainder, `input_finished`, drain decode, final text); no logging of text; verify `SHERPA_ONNX_LIB_DIR=/tmp/murlyka-spike/sherpa-build/lib cargo check --features sherpa --all-targets` and clippy with the feature.

## 3. Smoke test and local verification

- [x] 3.1 Add an ignored smoke test in the `sherpa` module (unit test inside `sherpa.rs`, since the app is a binary crate): reads `MURLYKA_TEST_MODEL_DIR` and `MURLYKA_TEST_WAV`, returns early when unset, asserts non-empty partial and final text without printing the transcript.
- [x] 3.2 Run the smoke test locally with `SHERPA_ONNX_LIB_DIR=/tmp/murlyka-spike/sherpa-build/lib`, `MURLYKA_TEST_MODEL_DIR=/tmp/murlyka-spike/models/streaming` and valid 16 kHz fixtures (`/tmp/murlyka-close/asr/wav16/ctrl-ru.wav`, `/tmp/murlyka-spike/en-16k.wav`; the spike `test-ru.wav` is truncated); record outcomes and timings in the report.
- [x] 3.3 Run the full gate set: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`, plus the `--features sherpa` check/clippy and the ignored smoke test; all pass.
- [x] 3.4 Coordinator: PR CI green on all jobs (check matrix, openspec, deny), squash-merge, archive the change.
