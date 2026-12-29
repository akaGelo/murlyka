# Tasks

## 1. Voice level in core and capture

- [ ] 1.1 Add a pure `VoiceLevel` helper in `crates/murlyka-core/src/audio.rs` computing normalized RMS with attack/release smoothing; verify with unit tests for speech rising, silence decaying, clamping and empty chunks.
- [ ] 1.2 Send the smoothed level from `Capture`'s audio callback through a shared atomic and expose `Capture::voice_level()`; reset it on drop/restart; verify with `cargo test -p murlyka` and confirm no extra stream, file, log line or network call is added.

## 2. Cat animation model and assets

- [ ] 2.1 Add the «Слухач» cat face SVG layers under `crates/murlyka/assets/` and register them in `assets.rs`; verify the asset test lists every layer and all layers share the `0 0 160 118` viewBox.
- [ ] 2.2 Add a pure `cat_face.rs` animation/pose model (wake timing, level mapping, blink/twitch schedules, pause/resume hysteresis, finalizing override, pivot-preserving transform helper); verify with unit tests for wake progress, silence pause, speech resume, final pose and fixed rotation pivots.

## 3. Window integration and copy

- [ ] 3.1 Replace the wave with the layered cat face in `window.rs` driven by the ticker and the current capture voice level, extending ticker repaint while `finalizing`; verify the old wave constants/functions/tests are removed and `cargo check --all-targets` passes.
- [ ] 3.2 Update record copy: `record.preparing` status shows «слушаю» with the recording tone and the empty placeholder shows «скажи что-нибудь…» immediately; verify window/session tests assert no «просыпаюсь» copy appears on the record screen.
- [ ] 3.3 Update `docs/mockup.html` and README record-screen copy/checklist for the cat face; verify the mockup shows the cat face instead of the wave and the exploratory `docs/cat-face-prototypes.html` is refreshed or removed.

## 4. Integration checks

- [ ] 4.1 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and `openspec validate --strict --all`; all must pass.
- [ ] 4.2 Live/headless check in both themes: wake-up, voice-reactive arcs/ears/pupils/whiskers, pause after about 0.8 s of silence and resume on speech, finalizing pose, and long-draft scrolling/scrollbar unchanged.

## Workflow follow-up

- Run an independent `rust-review` and address its findings.
- Open a PR, pass CI, squash-merge, archive `cat-face` and validate specs.
- Publish the next release tag after archive.
