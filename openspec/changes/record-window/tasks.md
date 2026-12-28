# Tasks

## 1. Pure session model and config

- [ ] 1.1 Add pure `session` module in `crates/murlyka` (no GPUI/cpal/thread imports): wraps `lifecycle::reduce` and `DraftEditor`; models state, draft, empty-draft hint, mic popover flag and final text; maps abstract keys (Enter, Space, Escape, Backspace, Sign, Other) and events (download progress/finished/failed, model ready/failed, partial, final, no-mic, hint expiry) to lifecycle transitions and adapter effects (download start/retry, persist intro, start recording, finish recognition, persist microphone, restart capture, exit). Esc closes an open popover first, otherwise cancels from every non-closed state; empty finish sets the hint, edits/expiry/state change clear it; welcome/download/finalizing/no-mic/error only react to Esc and their own actions.
- [ ] 1.2 Unit tests next to the session module: keys in each state (record edits, empty finish hint, non-empty finish, Esc priority/cancel, ignored keys), welcome Try effect, download failure retry, error retry to download, no-mic retry, mic choice/no-mic action, partial reconciliation through `DraftEditor`, final text through `apply_final`, hint lifecycle.
- [ ] 1.3 Add `config::set_microphone(config_dir, Option<&str>)` (load, set/clear, `save_atomic`, preserves `intro_seen`) with unit tests; remove `dead_code` expectations from `audio`, `sherpa` and `config::mark_intro_seen` that become used.
- [ ] 1.4 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`.

## 2. GPUI record window

- [ ] 2.1 Add workspace/app dependencies `gpui` 0.3.0, `gpui_platform` 0.3.0 (`x11` feature), Linux-only `raw-window-handle` 0.6.2 and `x11rb` 0.13.2 (`default-features = false`); add embedded SVG assets from the mockup (brand mark, sleeping cat, microphone, chevron, mic-off, cloud-error) with a minimal `AssetSource`; `Theme` tokens for «Тихий сад» and «Тёплый вечер» selected from `window.appearance()`; runtime font-family resolution from `cx.text_system().all_font_names()` with the candidate lists; 408×468 `WindowKind::PopUp` window options per design (`app_id = "murlyka"`, transparent titlebar, title «мурлыка»).
- [ ] 2.2 Implement rendering for all screens with mockup layout and copy: header brand + status chip; download (cat, progress bar, `N из 259 МБ` and percent, failure with retry); welcome (cat, learner phrase, key line, «Попробовать»); record (черновик, mm:ss timer, 30-bar animated wave, serif draft/placeholder, Backspace hint, footer mic chip and Enter/Space/Esc hints); finalizing; no-mic (icon, copy, both buttons, Esc hint); error (icon, copy, retry); microphone popover («откуда слушать?», device rows with default/selected markers, `×`, «Не вижу микрофон»).
- [ ] 2.3 Wire input and focus: root `track_focus` + `on_key_down` conversion (US/RU via `key_char`, ignore Control/Alt/platform, Shift allowed), click handlers for all buttons and microphone controls, `window.remove_window()` + `cx.quit()` on close; X11 focus helper (Linux-only, `x11rb` `XSetInputFocus` from `HasWindowHandle` XID, best-effort) applied after map/first tick and after clicks; foreground ticker (~33 ms) for timer, wave animation, empty-hint expiry.
- [ ] 2.4 Run gates and, when `SHERPA_ONNX_LIB_DIR` is available, `cargo check -p murlyka --features sherpa`.

## 3. Session wiring

- [ ] 3.1 Replace the placeholder boot in `main.rs` with the GPUI application window (keeping `--version`, paths, cache dir, instance lock and config load before GUI startup): open in `startup_state`, run model download on a background thread with throttled progress events and retry, enter welcome or record.preparing according to `intro_seen`, persist `intro_seen` on «Попробовать» via `mark_intro_seen`, handle error retry back to download.
- [ ] 3.2 Wire recording: start `Capture::start` on `record.preparing`; engine thread loads the sherpa recognizer (feature `sherpa`; feature-off path reports model failure), queues early audio in memory in capture order and feeds it before live audio; apply partials via `DraftEditor`; on finish drop capture, flush recognizer with trailing audio, apply final text, enter inserting, hide window and exit success; Esc cancels everywhere; drop capture/stop engine on close; poll capture async errors; keep audio and text out of disk and logs.
- [ ] 3.3 Wire microphone flow: list input devices with labels/default/selected, show active label in footer chip, persist choice with `set_microphone`, restart capture on choose (no-mic → record.preparing; record keeps state and draft), «Не вижу микрофон» → no-mic, «Повторить» → record.preparing with fresh capture/engine, capture failures → no-mic.
- [ ] 3.4 Run the full gate set: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`; smoke-launch the window on a display/Xvfb to confirm it opens, takes keys and exits on Esc.

## 4. Coordinator

- [ ] 4.1 PR CI green (check matrix ubuntu/windows/macos, openspec, deny; extend `deny.toml` licenses if the new graph requires), squash-merge, archive the change.
