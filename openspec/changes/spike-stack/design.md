# Design

## Context

Spike `spike-stack` checks the two riskiest assumptions of `murlyka` before any product code: (1) that upstream `sherpa_onnx` 2.0.4 loads and streams GigaAM-v4 `rnnt-streaming-640ms`, and (2) that GPUI 0.3.x can host the 408×468 dictation window with the required focus, keyboard and insert behavior. All experiments ran on Linux (Arch, kernel host `gelo-zenbook`, Rust 1.100.1, X11 i3 session; GUI checks isolated on Xvfb `:99`). Throwaway prototypes live in `/tmp/murlyka-spike` and `/tmp/murlyka-close` and are not committed.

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

### Follow-up probes (before `app-skeleton`)

- **Real i3 (`DISPLAY=:0`, i3 4.25.1):** `Xft.dpi=150` → GPUI scale 1.5625, so 408×468 logical = 638×731 px; depth 32 ARGB, IsViewable. PopUp is override-redirect with `_NET_WM_WINDOW_TYPE_NOTIFICATION`; i3 does not manage it (absent from `get_tree` and `_NET_CLIENT_LIST_STACKING`), not tiled, and stays above focused managed windows (pixel-verified over xterm and Herdr). The overlay does not take keyboard focus by itself (`activate is not implemented on Linux`); `xdotool windowfocus` (XSetInputFocus) works → Enter/Escape/Backspace/Space and `.,!?;:` arrive in `on_key_down`. Returning focus to a scratch gedit + `enigo` Ctrl+V + clipboard restore verified end-to-end. Clicking the overlay does not focus it. RU keys were not re-captured on i3 (owner's group switched to US mid-test); RU is verified on Xvfb. In-process the overlay XID is available via `HasWindowHandle` (`XcbWindowHandle`); `Window::activate_window()` only sends `_NET_ACTIVE_WINDOW` and is ignored for override-redirect PopUp.
- **X11 end-to-end on a private Xvfb `:98`:** reproducible `/tmp/murlyka-close/x11/e2e.sh` (3 runs, ~6 s each): gedit target accepts enigo/xdotool keys, Ctrl+V, Ctrl+S; popup stays above the target; without a focus helper keys stay in the target (0 entries in the overlay log); `XGetInputFocus` works with and without a WM (PointerRoot → treat as no target); flow: remember target → show PopUp → XSetInputFocus(popup) → keys → XSetInputFocus(target) → `arboard` set → 120 ms → enigo Ctrl+V → 400 ms → restore. The owner process must stay alive: on X11 the clipboard is gone after exit. Timings: window show 189–200 ms, focus popup 4–5 ms, Enter delivery ~19 ms, focus return 3–4 ms, paste+restore helper 531–537 ms, Ctrl+S→file 31–34 ms. Logical 408×468 at scale 1.0 is exactly 408×468 px. Not verified: terminal paste (Ctrl+Shift+V/Shift+Insert) end-to-end; xterm/kitty rejected XTEST keys on the owner's live i3 session (works on Xvfb).
- **Wayland:** no compositor is installed on this host; a minimal headless compositor (`mini-wl.c`, ~630 lines C) was built to smoke-test. GPUI 0.3.0 with `features=["wayland"]` builds and opens a mapped `xdg_toplevel` 408×468 (`wl_shm` buffer, scale 1; Vulkan Intel fails surface test on mini-wl → llvmpipe GL). Keys arrive incl. RU group via xkb keymap (`key_char="а"`, evdev key codes without +8). Mandatory globals: `wl_compositor`, `xdg_wm_base`, `wl_shm`, `wl_seat` (+`wl_output`). On Wayland `WindowKind::PopUp` is a plain managed `xdg_toplevel` (not `xdg_popup`), so a real compositor will tile it; an overlay needs LayerShell (`zwlr_layer_shell_v1`) or `AnchoredPopup` with a parent. Focus is compositor-driven (`xdg_activation_v1`, layer-shell keyboard interactivity, popup grab) and unverified on a real compositor. `enigo` 0.6 default is X11-only (Wayland-only → no connection); Wayland needs feature `wayland` (wlroots virtual keyboard/pointer) or libei/portal, neither tested. `arboard` without `wayland-data-control` needs XWayland; GNOME/Mutter lacks data-control. Real GNOME/KDE/sway/Hyprland session remains unverified.
- **CI matrix (compile-only):** a minimal GPUI 0.3.0 + `gpui_platform` 0.3.0 probe (`spikes/ui-ci`, `Bounds` 408×468, `WindowKind::PopUp`, transparent titlebar, app_id, track_focus) builds on GitHub Actions: ubuntu-latest, windows-latest and macos-latest all SUCCESS, first try, rustc 1.101.0 (run `52141771005`, branch `spike-ci-matrix` commit `632d83c`, not merged into `main`). Linux job used the `x11` feature plus `libxkbcommon`/xcb dev packages; runners are headless, only `cargo check`/`cargo build` ran — no runtime window, no wayland feature in the matrix.
- **ASR EN and mixed RU/EN (Piper TTS fixtures, 16 kHz mono):** EN (lessac): punctuation/case/digits mostly hold — `"Revenue grew by 12.4% in 2026, compared with 8.1% last year."` exact; weak spots: `;`→`.`, `09:05`→`905`, occasional missing final period; low-quality amy voice leaks RU «от» and garbles `cc`. Mixed RU/EN: simple Latin terms kept (`Wi-Fi`, `Bluetooth`, `MacBook`, `CI`, `GitHub`), but English words are often transliterated (`pull request`→«пул и квест», `meeting`→«Мэты», `Zoom` inconsistent) and a stitched RU→EN seam transliterates the first EN words. Timings (debug build): load 1.54–1.82 s, decode 0.14–0.70 s for 2.4–12.1 s audio, peak RSS 366–382 MB; partials are monotone, one per ~640 ms block, trailing punctuation only in the final. TTS voice irina has its own RU errors. Real human EN/mixed speech and the microphone path remain unverified.

## Go / No-Go (recommendation)

- **ASR streaming:** Conditional Go — only with the pinned `ai-babai` fork C++ libraries built per OS and linked to the `sherpa-onnx` 2.0.4 Rust crate; upstream 2.0.4 alone is No-Go for streaming. RU, EN and mixed quality sanity via TTS passed with transliteration caveats; a human EN/mixed check stays open. If the fork-build/packaging risk is unacceptable, the verified fallback is upstream offline CTC (loses the live draft UX).
- **UI:** Conditional Go for GPUI 0.3.x. Linux/X11 verified on the real i3 session (scaling, non-tiled PopUp, above other windows, focus helper, keys) and X11 end-to-end insert is verified. Wayland: build and window smoke pass, but `PopUp` becomes a managed `xdg_toplevel` (overlay needs LayerShell/AnchoredPopup) and focus/clipboard/insert are unverified on a real compositor. Before broad implementation: a Wayland overlay/focus strategy, IME, runtime checks on Windows/macOS (only a compile-only CI matrix is green); otherwise fall back to egui/iced/native windows.
- **Audio/insert:** Go on Linux/X11 (remember/restore focus, clipboard save/place/restore, paste, keep-alive all verified). Wayland insert/clipboard depends on the compositor (`enigo` wayland/libei, `arboard` wayland-data-control or XWayland) and is unverified.

## Risks / Trade-offs

- Fork dependency: `feature/gigaam-v4-streaming` is a preview branch (upstream PR #4329 open); per-OS C++ builds (Linux/Windows/macOS) are new CI work and must be pinned by commit and checksummed. Upstream merge could later remove the fork.
- Public model download: direct HF was throttled from this network; real download speed and resume behavior must be checked from a clean network.
- GPUI Linux focus for override-redirect windows is not provided by the toolkit; needs a small X11 helper or a different window strategy, and Wayland behavior is unknown.
- Local quality checks used TTS clips; a clean English/mixed RU-EN recording and real microphone dictation still need a human check. EN/mixed streaming tends to transliterate English words into Cyrillic.
- Wayland: even if the window opens, the overlay/tiling, focus, clipboard and synthetic paste each depend on the compositor; GNOME/Mutter lacks data-control/clipboard without XWayland. A real Wayland session test is still required.
- X11 clipboard lives only while the owner process is alive (no clipboard manager assumed); terminal paste (Ctrl+Shift+V) and synthetic keys under some Windows/terminals (xterm/kitty on live i3) need per-app handling.

## Spike artifacts

- `/tmp/murlyka-spike/asr` — upstream 2.0.4 loading attempt (fails with metadata error).
- `/tmp/murlyka-spike/asr-fork` — streaming via fork libs (`model_type="gigaam_v4"`), measured numbers above.
- `/tmp/murlyka-spike/asr-offline` — upstream 2.0.4 offline CTC fallback.
- `/tmp/murlyka-spike/ui` — GPUI 0.3.0 probe (`x11` feature), key log at `/tmp/murlyka-spike/ui-keys.log`.
- `/tmp/murlyka-spike/audio`, `/tmp/murlyka-spike/insert` — `cpal`, `arboard`, `enigo` probes.
- `/tmp/murlyka-spike/sherpa-onnx-fork`, `/tmp/murlyka-spike/sherpa-build` — fork clone and built libraries.
- `/tmp/murlyka-close/{i3,x11,wayland,asr}` — follow-up probes: real i3 facts, reproducible Xvfb e2e script, mini headless Wayland compositor, Piper TTS EN/mixed fixtures and results.
