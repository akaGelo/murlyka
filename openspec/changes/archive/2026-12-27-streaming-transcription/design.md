# Design

## Context

See `proposal.md` — Why. Existing: `murlyka-core::{audio, model, state, lifecycle, paths}`, app `audio` (capture → 16 kHz chunks) and `config`/`model_store`; model files live in `<cache_dir>/models/gigaam-v4-rnnt-streaming-640ms-b383b237/` (13 files, see `model-first-run`). Spike facts (`spike-stack`): upstream `sherpa_onnx` 2.0.4 cannot load `rnnt-streaming-640ms`; streaming works with `sherpa-onnx = { version = "2.0.4", default-features = false, features = ["shared"] }` linked against fork libraries (`ai-babai/sherpa-onnx`, branch `feature/gigaam-v4-streaming`, commit `ec02f3b084646ae816bf336cc45f5c224bf5ab17`) via `SHERPA_ONNX_LIB_DIR`; `OnlineRecognizerConfig` with `model_type = "gigaam_v4"`, encoder = `v4_rnnt_640ms_stream_step.int8.onnx`, decoder = `v4_rnnt_640ms_e2e_decoder.onnx`, joiner = `v4_rnnt_640ms_e2e_joint.onnx`, tokens = `tokens.e2e.txt`, `greedy_search`, `enable_endpoint = false`; feed 10 240-sample blocks (640 ms); decode while `is_ready`; `get_result().text`; `input_finished()` + drain for final. Measured: load ~1.5–2 s, ~377 MB RSS, partials per block, trailing punctuation only in final; 4 threads preferred. Fork libs exist locally at `/tmp/murlyka-spike/sherpa-build/lib`, model at `/tmp/murlyka-spike/models/streaming`, WAV fixtures at `/tmp/murlyka-spike/*.wav` and `/tmp/murlyka-close/asr/wav16/`.

## Goals / Non-Goals

**Goals:**
- Pure `BlockFeeder` in core regrouping any 16 kHz sample chunks into exact 640 ms blocks plus a finish remainder.
- Feature-gated `sherpa` adapter in the app: model loading, streaming partial updates, final flush.
- Local verification with the fork libraries and a real WAV fixture; CI stays green without them.

**Non-Goals:**
- Window, session loop, threading between capture and recognizer, UI text rendering — `record-window`.
- Draft editing (Backspace, punctuation, deleted-span protection) — `draft-editor`.
- Packaging fork libraries for Windows/macOS or shipping them — tracked as an open packaging gap.
- Language detection/switching, hotwords, VAD, punctuation post-processing (model is e2e).

## Decisions

- **Cargo feature `sherpa` (default off):** `crates/murlyka/Cargo.toml` gets `sherpa = ["dep:sherpa-onnx"]` with `sherpa-onnx = { version = "2.0.4", default-features = false, features = ["shared"], optional = true }` in `[workspace.dependencies]`. With the feature on, `sherpa-onnx-sys` links dynamically from `SHERPA_ONNX_LIB_DIR`; with the feature off, nothing from the native libs is compiled. Rationale: fork libraries are not built in CI for ubuntu/windows/macos yet, so default CI builds/tests stay green; the real backend is enabled in local and release builds (`--features sherpa`). Alternative — building the fork in CI per OS — deferred to packaging work because of C++ build time and platform toolchains.
- **Core `murlyka-core::asr` (pure, always compiled):** `SAMPLE_RATE_HZ: u32 = 16_000`, `BLOCK_SAMPLES: usize = 10_240`; `BlockFeeder` with `push(&mut self, samples: &[f32], on_block: impl FnMut(&[f32]))` and `finish(&mut self, on_block: impl FnMut(&[f32]))` (or returning collected blocks — whichever avoids extra allocation while staying borrow-friendly), keeping a `pending` buffer of at most `BLOCK_SAMPLES-1` samples; `finish` emits the non-empty remainder and clears state. Tests: arbitrary chunk splits produce the same block sequence as one push, exact multiples leave no remainder, remainder is flushed once, empty input emits nothing.
- **App `crates/murlyka/src/sherpa.rs` behind `#[cfg(feature = "sherpa")]`:**
  - `AsrError` (thiserror): `MissingFile(String)` (checked before calling sherpa), `LoadFailed` (when `OnlineRecognizer::create` returns `None`).
  - `Recognizer::load(model_dir: &Path) -> Result<Self, AsrError>`: verifies the four required files exist (`v4_rnnt_640ms_stream_step.int8.onnx`, `v4_rnnt_640ms_e2e_decoder.onnx`, `v4_rnnt_640ms_e2e_joint.onnx`, `tokens.e2e.txt`), builds `OnlineRecognizerConfig` as in Context (num_threads = 4), wraps `OnlineRecognizer`.
  - `StreamingRecognizer { recognizer, stream, feeder, last_text }`: `new(Recognizer)` opens a stream; `accept(&mut self, samples: &[f32]) -> Option<String>` feeds samples through `BlockFeeder`, for each block calls `stream.accept_waveform(16_000, block)` then decodes while `is_ready`, reads `get_result().text`, and returns `Some(text)` only when the text changed (cumulative), storing it; `finish(mut self) -> String` flushes the feeder remainder, calls `stream.input_finished()`, drains `is_ready` decodes and returns the final text; `current_text(&self) -> &str`.
  - No `println!`/logging of text anywhere in production code; errors carry file names or `LoadFailed`, never transcript content.
- **Smoke test:** an `#[ignore = "requires fork sherpa-onnx libs and the model"]` unit test inside `sherpa.rs` (the app crate is a binary crate without a lib target, so an integration test cannot import the module): reads `MURLYKA_TEST_MODEL_DIR` and `MURLYKA_TEST_WAV`; returns early if unset; loads the recognizer, feeds WAV samples (read via `sherpa_onnx::Wave::read`), asserts at least one non-empty partial and a non-empty final, never prints the transcript. Local command documented in tasks; `MURLYKA_TEST_WAV` must be a valid 16 kHz WAV (`/tmp/murlyka-spike/test-ru.wav` turned out truncated; `/tmp/murlyka-close/asr/wav16/ctrl-ru.wav` and `/tmp/murlyka-spike/en-16k.wav` are valid).
- **Model dir:** callers pass `model::model_dir(paths.cache_dir(), &GIGAAM_V4_RNNT_640MS)`; no new path logic here.
- **Binary:** unchanged placeholder; the session loop that loads the model in a background thread, drains `EarlyBuffer` in order and drives `StreamingRecognizer` is built in `record-window` (the lifecycle events `ModelReady`/`ModelFailed` already exist).
- **CI:** unchanged workflows; default feature set has no `sherpa-onnx` dependency. Local gate additionally runs `SHERPA_ONNX_LIB_DIR=/tmp/murlyka-spike/sherpa-build/lib cargo clippy --all-targets --features sherpa -- -D warnings` and the ignored smoke test.

## Risks / Trade-offs

- [Without the `sherpa` feature, CI does not compile the adapter code] → Local `cargo clippy --all-targets --features sherpa` and the ignored smoke test are run in this change; a future CI job may add the fork build on Linux.
- [Fork libraries are required at link time (shared) on each OS; no prebuilt Windows/macOS fork libs yet] → Packaging gap recorded; `release-and-docs` will own per-OS builds/signing; until then local Linux builds use `/tmp` fork libs.
- [Real-time threads: model load ~1.5–2 s and decoding ~100 ms per 640 ms block; decode runs on the session thread in v1] → `record-window` decides the threading; latency measured in the spike is acceptable for streaming.
- [Partial text is cumulative model output; an empty model result yields an empty draft] → Draft editing (`draft-editor`) layers user edits over it; this change keeps the raw cumulative text.
- [Transcript accidentally reaching logs] → No logging calls in the adapter; errors carry paths only; smoke test avoids printing text.

## Open Questions

Deferred: threading model between capture callback, recognizer and UI (record-window); per-OS fork library builds and CI (release-and-docs); whether to reuse one recognizer across streams (single dictation per process, so one is enough).
