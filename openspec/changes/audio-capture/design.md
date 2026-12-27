# Design

## Context

See `proposal.md` — Why. Existing core modules: `lifecycle`, `paths`, `model`, `state`. Spike facts: `cpal` 0.18.2 exposes `device.description()?.name()`, `device.id()` (`DeviceId` displayed as `<host>:<device>`, parsed back with `FromStr`, looked up via `host.device_by_id`); the dev laptop default input is ALSA 48 kHz stereo F32; the device list contains dummy entries (`Discard all samples…`, `PipeWire Sound Server`) and duplicate/blank names, so entries need an id tiebreaker. GigaAM streaming expects 16 kHz mono f32. The binary boot is still a placeholder until `record-window`; this change supplies the audio layer and its tests.

## Goals / Non-Goals

**Goals:**
- Pure conversion pipeline in `murlyka-core::audio`: raw sample decoding, mono downmix, streaming resampling to 16 kHz f32, early-audio buffer, device label rule and device choice rule.
- App audio adapter on `cpal` 0.18.2: device enumeration with OS names, default marking, capture with conversion and error channel.
- `microphone: Option<String>` in `config.toml`.
- CI builds `cpal` on Linux (`libasound2-dev`); tests need no audio hardware.

**Non-Goals:**
- GPUI microphone popover, mic picker UI, rendering `no-mic` state — `record-window`.
- Streaming ASR consumption of captured chunks, model loading, session loop — `streaming-transcription` / `record-window`.
- Audio playback, level meters, VAD, gain control, device hot-plug notifications.
- Saving audio anywhere (forbidden by privacy rules).

## Decisions

- **Core `murlyka-core::audio` (pure, no cpal):**
  - `TARGET_SAMPLE_RATE_HZ: u32 = 16_000`.
  - `SampleEncoding { F32, F64, I16, U16, I32, U32, I8, U8 }` with `decode(&self, bytes: &[u8]) -> Vec<f32>` (little-endian, integer ranges normalized to -1..1); `AudioError::UnsupportedEncoding` for formats not listed (I24/U24/I64/U64). Unit tests per encoding including silence and extremes.
  - `AudioConverter::new(input_rate: u32, channels: u16) -> Result<Self, AudioError>`, `push(&mut self, interleaved: &[f32], out: &mut Vec<f32>)`, `flush(&mut self, out: &mut Vec<f32>)`. Downmix averages channels per frame; `16 kHz mono` is a pass-through fast path; otherwise wrap `rubato` 5.1.1 `Fft::<f32>::new(input_rate, 16_000, 1024, 1, FixedSync::Input)` with `audioadapter_buffers` `InterleavedSlice` adapters: accumulate mono frames, process every full `input_frames_next()` chunk into `out`, on `flush` process the residual with `Indexing { partial_len: Some(n), .. }`. Arbitrary push sizes must give the same stream as one big push. Tests: 48k/44.1k/96k sine frequency, duration ratio, chunked-vs-single equality, stereo downmix, 16k pass-through.
  - `EarlyBuffer`: in-memory FIFO over `Vec<f32>` with `push`, `drain`, `len`, `is_empty`; no disk I/O. Documents the unbounded-growth trade-off (16 kHz f32 = 64 KB/s; sessions are seconds; cap deferred).
  - `device_labels(&[(name, id)]) -> Vec<String>`: unique non-empty name → name unchanged; empty name → id; duplicated name → `"{name} ({id})"`. `choose_device(stored: Option<&str>, default: Option<&str>, available: &[String]) -> Option<String>`: stored id when present in `available`, else default when present, else `None`. Both pure and unit-tested.
- **App `crates/murlyka/src/audio.rs`:**
  - `InputDevice { id, name, label, is_default }`; `list_input_devices()` uses `cpal::default_host()`, `host.input_devices()`, `device.id()`, `device.description()` name (empty on error), `device_labels` and marks the device whose id equals `host.default_input_device()`'s id. OS order preserved.
  - `AudioError` (thiserror): `NoInputDevice`, `DeviceUnavailable`, `PermissionDenied`, `Config(String)`, `Stream(String)`, `UnsupportedFormat(String)`, `Conversion(#[from] murlyka_core::audio::AudioError)`. A classifier maps cpal `ErrorKind` (permission → PermissionDenied, device not available/busy → DeviceUnavailable/NoInputDevice, unsupported config → Config) — tests for the mapping.
  - `Capture::start(device_id: Option<&str>, on_samples: impl FnMut(&[f32]) + Send + 'static) -> Result<Capture, AudioError>`: resolve device via `choose_device` (stored → default fallback); `host.device_by_id(&id.parse()?)`; `device.default_input_config()`; build with `build_input_stream_raw(cfg.config(), cfg.sample_format(), …)`; callback decodes bytes with `SampleEncoding` (mapping `SampleFormat`), pushes through `AudioConverter`, emits non-empty 16 kHz chunks to `on_samples`; stream errors go to an `std::sync::mpsc` channel exposed by `Capture` (`errors()` / `try_error()`); `stream.play()` on start; dropping `Capture` stops the stream. No audio files.
  - Capture is started without hardware in CI: tests cover pure selection/labels/error classification and a tolerant `list_input_devices()` call; actual capture is exercised in the dev machine/manual and later in `record-window`.
  - Note trade-off: conversion runs inside cpal's callback (simple, tested) and may allocate; moving to a consumer thread is deferred until latency proves a problem.
- **Config:** `murlyka_core::state::Config { intro_seen: bool, microphone: Option<String> }` with `#[serde(default, skip_serializing_if = "Option::is_none")]`; old files without the key load unchanged; roundtrip tested. UI save path arrives in `record-window`.
- **Binary:** unchanged placeholder; `startup_state` and config loading work as before with the new optional field.
- **CI:** Linux `check` job installs `pkg-config` and `libasound2-dev` before cargo steps; Windows/macOS rely on bundled/system audio APIs. `deny.toml` gets new license entries only if `cargo deny` reports them.

## Risks / Trade-offs

- [cpal 0.18 `build_input_stream_raw` + manual decoding adds our own format table] → covered by per-encoding unit tests; unsupported formats return a clear `UnsupportedFormat` error instead of panic.
- [Resampling inside the audio callback with rubato can allocate] → acceptable for v1 (chunk 1024 input frames, one channel); revisit if xruns appear.
- [Early buffer is unbounded in memory] → 16 kHz f32 is 64 KB/s; a session is seconds-to-minutes; add a cap when long-session limits are decided.
- [CI headless has no audio devices] → hardware paths are not asserted in unit tests; pure logic and error classification carry the coverage; real capture is verified manually and via `record-window`.
- [Windows/macOS `cpal` build requirements (AudioToolbox/CoreAudio bindings, wasapi)] → verified by the PR CI matrix.

## Open Questions

Deferred: maximum recording duration and buffer cap, sample format edge cases (24-bit packed), hot-plug device change handling during recording, and gain/VAD processing.
