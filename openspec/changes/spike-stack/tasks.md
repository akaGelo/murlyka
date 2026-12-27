# Tasks

## 1. OpenSpec setup

- [x] 1.1 Initialize git and OpenSpec in the repository
- [x] 1.2 Create `spike-stack` change with proposal and tasks

## 2. ASR spike (`sherpa_onnx` + GigaAM-v4)

- [x] 2.1 Verify upstream `sherpa_onnx` 2.0.4 API for streaming GigaAM-v4 RNNT e2e; pin the Hugging Face revision and list the 13 model files with SHA256
- [x] 2.2 Download `rnnt-streaming-640ms` to the OS cache dir and load it from Rust on Linux; record load time and RAM
- [x] 2.3 Feed PCM/WAV fixtures through the streaming recognizer; confirm partials every 640 ms, e2e punctuation/case/digits, and check RU, EN and mixed RU/EN quality (RU verified; EN/mixed not verified — no clean EN recording used)
- [x] 2.4 Record how Windows and macOS are verified (CI build/run) and what stays unverified locally

## 3. UI spike (GPUI 0.3.x)

- [x] 3.1 Minimal GPUI 0.3.x window 408×468 above other windows on X11 and Wayland; check decorations, show/hide (X11 verified on Xvfb; real i3 and Wayland pending)
- [x] 3.2 Keyboard handling: Enter/Space/Esc/Backspace and `.,!?;:` in RU layout, IME behavior, focus retention (keys and RU layout verified; IME unverified)
- [ ] 3.3 Single-binary build and packaging on Linux; check GPUI builds in a Windows/macOS CI matrix (Linux build done; CI matrix not run)
- [x] 3.4 Assess fallback (egui/iced/native windows) if GPUI fails the requirements

## 4. Audio and insert spike

- [x] 4.1 `arboard` 3.7 clipboard save/place/wait/restore + `enigo` 0.6 paste (Ctrl/Cmd+V, terminals Ctrl+Shift+V) on X11/Wayland (X11 verified; Wayland pending)
- [ ] 4.2 Remember the previously focused window and restore focus on X11; document Wayland best-effort behavior (X11 tools checked, end-to-end restore not exercised)
- [x] 4.3 `cpal` capture and resampling sanity check

## 5. Decision

- [x] 5.1 Write `design.md` with facts, versions, limitations and Go/No-Go (plus fallback if needed)
- [x] 5.2 Run `openspec validate --strict` and report to the coordinator
