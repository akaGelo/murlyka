# Proposal

## Why

Before building `murlyka`, the two riskiest technical assumptions must be proven: that upstream `sherpa_onnx` 2.0.4 can load and stream the GigaAM-v4 ONNX `rnnt-streaming-640ms` model on Linux, Windows and macOS, and that GPUI 0.3.x can deliver the dictation window with the required focus, keyboard and cross-platform behavior. If either fails, the UI stack or ASR approach changes, so a spike is a gate before broad implementation.

## What Changes

- Research spike only; no product code, no OpenSpec capability specs.
- Verify ASR: upstream `sherpa_onnx` 2.0.4 Rust crate with `ai-babai/gigaam-v4-onnx` `rnnt-streaming-640ms` (pin revision, list files and SHA256), model load time, RAM, streaming partials every 640 ms, e2e punctuation/case/digits, RU/EN quality sanity.
- Verify UI: GPUI 0.3.x window 408×468 on top of other windows, focus, Enter/Space/Esc/Backspace and punctuation (`.,!?;:`) in RU layout, IME, X11 and Wayland, single-binary packaging.
- Verify audio and insert: `cpal` capture/resampling; `arboard` 3.7 clipboard save/restore + `enigo` 0.6 paste; remembering and restoring the previously focused window; macOS and Windows permissions/limitations noted.
- Record facts, versions, commands, limitations and the Go/No-Go decision (with fallback choice if GPUI fails) in `design.md`.

## Capabilities

### New Capabilities

None — this change is a research spike and intentionally has no spec-level behavior (`skip_specs: true`).

### Modified Capabilities

None.

## Impact

No production code. Throwaway prototype code stays outside the main tree (scratch directory); the repository gains only the spike proposal, tasks and `design.md` with the decision. The outcome shapes `app-skeleton` and subsequent changes.
