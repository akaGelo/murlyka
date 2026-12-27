# Proposal

## Why

After the model and config are in place, a dictation session still has nothing to recognize from. The app needs microphone capture that starts immediately while the model loads, converts the system audio format to mono 16 kHz f32 expected by GigaAM, lists input devices honestly with their OS names, remembers a chosen microphone, survives missing or unavailable devices as the `no-mic` state, and buffers early audio so the first words are not lost.

## What Changes

- Add `murlyka-core::audio`: sample encodings decoded from raw bytes, mono downmix, streaming resampling to 16 kHz f32 (`rubato` FFT resampler), and an in-memory early-audio buffer; all pure and unit-tested.
- Extend `murlyka-core::state::Config` with an optional `microphone` device identifier (backward-compatible default: none).
- Add `crates/murlyka/src/audio.rs`: input device listing via `cpal` 0.18 with OS names, default marking, duplicate/empty name disambiguation by system device id, device selection with fallback to the system default, and capture (`build_input_stream_raw`) delivering 16 kHz mono chunks; capture start failures map to the `no-mic` session state.
- Add Linux CI dependency (`libasound2-dev`) for `cpal`; keep the binary placeholder unchanged (the window layer will start capture in `record-window`).

## Capabilities

### New Capabilities
- `audio`: microphone capture for dictation — 16 kHz mono conversion, device list with system names and disambiguation, microphone selection persistence behavior, early buffering, no audio on disk, `no-mic` on capture failures.

### Modified Capabilities
- `state`: add the optional persisted `microphone` field to `config.toml`.

## Impact

- `crates/murlyka-core`: new `audio` module; new dependencies `rubato`, `audioadapter-buffers`.
- `crates/murlyka`: new `audio` module; new dependency `cpal` 0.18.2.
- `.github/workflows/ci.yml`: Linux job installs `pkg-config` and `libasound2-dev`.
- `deny.toml`: license allow-list may gain entries for new transitive crates.
