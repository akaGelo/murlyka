# Proposal

## Why

All session building blocks exist and are tested — lifecycle state machine, config and model store, microphone capture, streaming recognizer adapter and `DraftEditor` — but the binary still exits right after startup: there is no window, so a user cannot see download progress, the welcome intro, the live draft, statuses, the microphone picker or press any key. This change gives `murlyka` its single GPUI window and wires the first complete session up to the final text.

## What Changes

- Add the 408×468 GPUI `record-window`: always-above popup with two themes («Тихий сад» light, «Тёплый вечер» dark, chosen from the system appearance), the agreed mockup layout, copy and artwork (embedded SVG cat, brand mark and icons; system font selection).
- Implement every window screen with the agreed copy: `download` (progress in MB and percent, failure and retry), `welcome` (learner phrase, «Попробовать»), `record.preparing` / `record.listening` (statuses, timer, wave, live draft, Backspace hint), `finalizing` («собираю слова…»), `no-mic` (explanation, «Выбрать микрофон», «Повторить»), `error` (explanation, «Попробовать снова»), plus the microphone popover and footer key hints.
- Add a pure, unit-tested session model that maps keys (Enter/Space/Esc/Backspace/signs, US and RU layouts) and background events to lifecycle transitions, draft edits, the empty-draft hint and adapter effects.
- Wire the session: background model download with progress and retry, welcome intro persisted via `intro_seen`, capture started in `record.preparing` while the model loads in parallel, early audio buffered in memory, streaming partials applied through `DraftEditor` (behind feature `sherpa`), final flush and window hide, cancel on Esc, microphone listing/selection persisted in `config.toml`, `no-mic` and `error` retries, clean process exit with model release.
- Set X11 input focus on the overlay window in-process (`x11rb` `XSetInputFocus`) so keys reach the window without a window manager.

## Capabilities

### New Capabilities
- `window`: the single dictation window — frame, themes, screens and copy, keyboard controls, microphone picker, and the session wiring that drives recording, download and recognition in the window.

### Modified Capabilities
None.

## Impact

- `Cargo.toml` / `Cargo.lock`: add `gpui` 0.3.0 and `gpui_platform` 0.3.0 (`x11` feature), Linux-only `raw-window-handle` 0.6.2 and `x11rb` 0.13.2; possibly new license entries in `deny.toml`.
- `crates/murlyka`: new GPUI window, pure session model, X11 focus helper; `main.rs` replaces the placeholder boot; `config.rs` gains microphone persistence; `audio`/`sherpa`/`mark_intro_seen` dead-code markers go away.
- Build time and binary size grow with GPUI; CI stays on default features (no `sherpa`), real recognition remains a `--features sherpa` build.
- Out of scope: inserting text into the target window (remembering focus, clipboard, paste/restore, permissions) is `focus-and-insert`; Wayland-native windowing, IME, bundled fonts, packaging and docs stay deferred.
