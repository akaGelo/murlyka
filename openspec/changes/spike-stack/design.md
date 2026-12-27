# Design

## Context

Spike `spike-stack` checks the two riskiest assumptions of `murlyka` before any product code: (1) that upstream `sherpa_onnx` 2.0.4 loads and streams GigaAM-v4 `rnnt-streaming-640ms`, and (2) that GPUI 0.3.x can host the 408×468 dictation window with the required focus, keyboard and insert behavior. All experiments ran on Linux (Arch, kernel host `gelo-zenbook`, Rust 1.100.1, X11 i3 session; GUI checks isolated on Xvfb `:99`). Throwaway prototypes live in `/tmp/murlyka-spike` and are not committed.

## Goals / Non-Goals

**Goals:**
- Prove or refute streaming GigaAM-v4 (`rnnt-streaming-640ms`) through the Rust crate on Linux, incl. partials, e2e punctuation/digits, load time and RAM.
- Prove or refute the fallback: offline GigaAM-v4 CTC E2E via upstream 2.0.4.
- Verify GPUI 0.3.x: window 408×468 on top, keyboard keys in US and RU layouts, single-binary build.
- Verify `cpal` capture, `arboard` clipboard save/restore and `enigo` paste on X11.
- Record facts, limitations and a Go/No-Go recommendation.

**Non-Goals:**
- Product code, UI design implementation, model downloader UX.
- Windows/macOS execution (no local machines; only verification plans).
- Real Wayland session, IME, real microphone speech quality, packaging/signing.

## Decisions

### ASR: upstream 2.0.4 cannot load `rnnt-streaming-640ms`

- `sherpa-onnx` 2.0.4 Rust crate (default `static` feature, downloads the upstream v2.0.4 prebuilt libs) aborts in `OnlineRecognizer::create` with
  `online-transducer-nemo-model.cc:InitEncoder:481 'vocab_size' does not exist in the metadata`
  for every tried `model_type`: `gigaam_v4`, `zapformer`, `transducer` (same files: `v4_rnnt_640ms_stream_step.int8.onnx`, `v4_rnnt_640ms_e2e_decoder.onnx`, `v4_rnnt_640ms_e2e_joint.onnx`, `tokens.e2e.txt`).
- Upstream status: PR #4328 (offline RNN-T) closed unmerged 2026-12-12; PR #4329 (streaming) still open; `master` has no `gigaam_v4` model type. The model card's compatibility table shows "Sherpa release" empty for v4 streaming and only "Sherpa preview" checked.
- Streaming works with the `ai-babai/sherpa-onnx` fork: built branch `feature/gigaam-v4-streaming`, commit `ec02f3b084646ae816bf336cc45f5c224bf5ab17` (2026-12-22, CMake version 2.0.4), `model_type="gigaam_v4"`. Frontend `v4_rnnt_640ms_stream_frontend.onnx` is found beside the encoder.
- Rust crate `sherpa-onnx` 2.0.4 itself is reusable with the fork libs: `sherpa-onnx = { version = "2.0.4", default-features = false, features = ["shared"] }` + `SHERPA_ONNX_LIB_DIR=<build>/lib` (needs `libsherpa-onnx-c-api.so` and `libonnxruntime.so` there).
- Linux fork build: `cmake -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DSHERPA_ONNX_ENABLE_PYTHON=OFF -DSHERPA_ONNX_ENABLE_TESTS=OFF -DSHERPA_ONNX_ENABLE_GPU=OFF -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF` — portaudio download hangs from `files.portaudio.com` and is not needed; onnxruntime 1.28.2 is downloaded automatically.
- Measured (debug probe, 19.4 s RU speech): load 2.09 s, total 3.38 s, peak RSS 376 572 kB (~377 MB); partials arrive per 640 ms block with cumulative text; final text keeps e2e punctuation, digits and `ё`:
  `Добрый день. Доходность вашего портфеля с 1 января по 30 сентября 2026 года составила 12,4% годовых — это на 3,1% пункта выше индекса Мосбиржи Купон по ОФЗ 26238 поступит 15 ноября.`
- Fallback verified: offline CTC E2E with upstream 2.0.4 (`OfflineNemoEncDecCtcModelConfig`, `ctc-e2e/model.int8.onnx` + `ctc-e2e/tokens.txt`): load 1.08–1.45 s, decode 0.63–0.88 s for 19–23 s audio, formatted text with punctuation/digits. Trade-off: no live partial draft, UX changes.

### Model files and network

- Pinned HF repo `ai-babai/gigaam-v4-onnx` revision `b383b237364db47ff2e0682cde51be5396c97b7b` (last modified 2026-11-27).
- `rnnt-streaming-640ms` = 13 files (~259 MB), sizes and SHA256 match the local cache manifest from the reference implementation (all 13 verified by `sha256sum` against the published sizes/oids); `ctc-e2e` = `model.int8.onnx` 242 080 937 B + `preprocessor.onnx` + `tokens.txt`/`vocab.txt`.
- Public HF downloads from this host stall (~14 KB in 25 s); a local Hugging Face mirror serves the same files quickly. A public release must rely on HF directly (not verified at speed here).

### UI: GPUI 0.3.0 works on X11, focus caveats

- `gpui` 0.3.0 + `gpui_platform` 0.3.0. On Linux `gpui_platform` needs explicit features: `features = ["x11"]` (with default features only it compiles the platform without any window backend and silently runs headless — `open_window` reports success, no X window appears). `wayland` feature was not built: dependency resolution initially hit a stale local crates.io sparse-index cache; refreshed entries with `cargo info <crate>`, x11 then built. Wayland remains unverified.
- Minimal view (`div().track_focus(...)`, `on_key_down`, `WindowKind::PopUp`, `TitleBarOptions { appears_transparent: true }`, `app_id`) opened a window on Xvfb `:99` (1280×800, 96 DPI): `Map State: IsViewable`, `Override Redirect State: yes`, `_NET_WM_WINDOW_TYPE_NOTIFICATION` — unmanaged by a WM, so not tiled.
- Requested logical 408×468 appeared as 638×731 px on Xvfb: GPUI logged `Using scale factor from Xft.dpi: 1.5625` (so the session's Xft.dpi, not `xdpyinfo`'s 96 DPI, drives the scale); on a 96 DPI display it should be 1:1 — re-check on the real display. On Xvfb without DRI3 the Vulkan Intel adapter failed the surface check and wgpu picked `llvmpipe (LLVM 23.1.7, Gl)` software rendering; XInput reported `Found no xinput mouse pointers` (Xvfb limitation).
- Keyboard (after explicit `XSetInputFocus` via `xdotool windowfocus`): Enter → `key="enter"`, `key_char=None`; Space → `"space"`, `Some(" ")`; Backspace → `"backspace"`; Escape → `"escape"`; punctuation `.,!?;:` → matching `key`/`key_char`. In RU layout (`setxkbmap us,ru -option grp:caps_toggle`) Cyrillic key yields `key="cyrillic_ef"`, `key_char=Some("Ф")` (Caps state active) and punctuation still arrives as `key_char`.
- Focus caveat: GPUI relies on the WM for focus; `Window::activate_window()` only sends `_NET_ACTIVE_WINDOW` (ignored for override-redirect PopUp) and `App::activate` is a no-op on Linux. For an override-redirect overlay the app must set input focus itself (e.g. X11 helper) — to verify on real i3; normal managed/fullscreen windows may be a safer path if PopUp focus proves fragile.
- Build: single debug binary 595 MB links only system `libxcb*`/`libxkbcommon*`/`libc` etc.; release size not measured. On Xvfb GPUI warned about missing `.SystemUIFont` (no fonts loaded in the probe); the real app must bundle/load its fonts.
- IME and Wayland (compositors) are unverified. Fallback assessment: egui/iced/native remain viable; GPUI has not shown a blocker on X11 beyond the focus/scale items above.

### Audio (`cpal` 0.18.2) and insert (`arboard` 3.7, `enigo` 0.6)

- `cpal` 0.18 API differs from older versions: `device.description()?.name()`, `sample_rate()` is `u32`, `build_input_stream(config, cb, err, timeout)` takes owned `StreamConfig`. On this laptop: ALSA host; default input 48 kHz stereo F32; 69 632 frames captured in ~1.5 s (expected 72 000), RMS² ≈ 5e-6. Device list contains dummies (`Discard all samples…`, `PipeWire Sound Server`) and duplicate/blank names (`sof-hda-dsp, ` ×4) — the mic picker needs `DeviceId` as a tiebreaker/filter.
- `arboard` 3.7 on X11: get/set/get and restore of the original text work; another process (`xclip`) reads text while the owner lives; after process exit the selection is gone ("target STRING not available"). Confirms: keep the process alive until paste completes and restore the clipboard before exit.
- `enigo` 0.6 on X11 injects Unicode text (Cyrillic `б`, `.`, Return), verified via `xev`; Ctrl+V press/release verified (during a test the target xev window had closed and the paste landed in the owner's focused window — evidence the injection works on a live X11 session; subsequent tests must keep focus pinned).
- X11 previous-window focus: `xdotool getactivewindow` / `windowactivate` are available; full remember-and-restore flow was not exercised end-to-end.

## Go / No-Go (recommendation)

- **ASR streaming:** Conditional Go — only with the pinned `ai-babai` fork C++ libraries built per OS and linked to the `sherpa-onnx` 2.0.4 Rust crate; upstream 2.0.4 alone is No-Go for streaming. If the fork-build/packaging risk is unacceptable, the verified fallback is upstream offline CTC (loses the live draft UX).
- **UI:** Conditional Go for GPUI 0.3.x on Linux/X11. Before broad implementation: verify on the real i3 session (window size 408×468, PopUp focus, staying above), Wayland build/smoke, IME, and a Windows/macOS CI build. Otherwise fall back to egui/iced/native windows.
- **Audio/insert:** Go on Linux/X11.

## Risks / Trade-offs

- Fork dependency: `feature/gigaam-v4-streaming` is a preview branch (upstream PR #4329 open); per-OS C++ builds (Linux/Windows/macOS) are new CI work and must be pinned by commit and checksummed. Upstream merge could later remove the fork.
- Public model download: direct HF was throttled from this network; real download speed and resume behavior must be checked from a clean network.
- GPUI Linux focus for override-redirect windows is not provided by the toolkit; needs a small X11 helper or a different window strategy, and Wayland behavior is unknown.
- Local quality checks used TTS clips; a clean English/mixed RU-EN recording and real microphone dictation still need a human check.

## Spike artifacts

- `/tmp/murlyka-spike/asr` — upstream 2.0.4 loading attempt (fails with metadata error).
- `/tmp/murlyka-spike/asr-fork` — streaming via fork libs (`model_type="gigaam_v4"`), measured numbers above.
- `/tmp/murlyka-spike/asr-offline` — upstream 2.0.4 offline CTC fallback.
- `/tmp/murlyka-spike/ui` — GPUI 0.3.0 probe (`x11` feature), key log at `/tmp/murlyka-spike/ui-keys.log`.
- `/tmp/murlyka-spike/audio`, `/tmp/murlyka-spike/insert` — `cpal`, `arboard`, `enigo` probes.
- `/tmp/murlyka-spike/sherpa-onnx-fork`, `/tmp/murlyka-spike/sherpa-build` — fork clone and built libraries.
