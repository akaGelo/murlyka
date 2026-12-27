# Proposal

## Why

The model can be downloaded and audio captured into 16 kHz mono chunks, but nothing turns that audio into live text yet. The next piece is GigaAM-v4 RNN-T streaming recognition: cumulative partial text every 640 ms, early buffered speech fed once the model loads, a flush to final text on finish, all offline and without ever writing audio or transcripts to disk or logs.

## What Changes

- Add `murlyka-core::asr`: `SAMPLE_RATE_HZ` and `BLOCK_SAMPLES` (10 240 = 640 ms) with a pure `BlockFeeder` that regroups arbitrary 16 kHz sample chunks into fixed 640 ms blocks and flushes the trailing remainder.
- Add an app `sherpa` module behind a Cargo feature `sherpa` (off by default; CI stays without fork libraries): `Recognizer::load(model_dir)` wraps `sherpa-onnx` 2.0.4 linked against the pinned `ai-babai` fork libraries (`SHERPA_ONNX_LIB_DIR`), configuration `model_type = "gigaam_v4"`, greedy decoding, endpoint disabled, 4 threads; `StreamingRecognizer` accepts 16 kHz samples and returns the latest cumulative partial text, and `finish` flushes to the final text.
- Add a feature-gated, ignored smoke test that loads a model dir and a WAV fixture from environment variables and checks that partials and a final text are produced (no transcript printed).
- No window or session loop yet: `record-window` wires capture, early buffer and recognizer; no network is used for recognition.

## Capabilities

### New Capabilities
- `streaming-draft`: live offline streaming transcription — cumulative partial draft in 640 ms blocks, RU/EN in one stream, early audio fed after model load, final text flush, no transcript or audio on disk/logs.

### Modified Capabilities
None.

## Impact

- `crates/murlyka-core`: new `asr` module; no new dependencies.
- `crates/murlyka`: new optional dependency `sherpa-onnx = 2.0.4` (`shared` feature) behind the `sherpa` feature; new `sherpa` module.
- Local verification requires `SHERPA_ONNX_LIB_DIR` pointing at fork libraries and a downloaded model; CI compiles and tests the workspace without the `sherpa` feature.
