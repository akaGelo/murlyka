# Design

## Context

See `proposal.md` — Why. The session building blocks are already in place: `murlyka-core::lifecycle` (state machine), `murlyka-core::draft::DraftEditor`, `config`/`model_store`/`audio`/`sherpa` adapters, `EarlyBuffer` and `BlockFeeder`. The stack spike proved GPUI 0.3.0 + `gpui_platform` 0.3.0 with feature `x11`: a `WindowKind::PopUp` window with `TitleBarOptions { appears_transparent: true }` is an override-redirect, `_NET_WM_WINDOW_TYPE_NOTIFICATION` window that stays above managed windows and is not tiled; keys reach GPUI only after an explicit `XSetInputFocus`; Enter/Space/Escape/Backspace and `.,!?;:` arrive in US and RU layouts (`key_char` carries the typed character, e.g. punctuation); logical 408×468 is scaled by the display factor. The agreed HTML mockup (`murlyka-mockup.html`) defines the two palettes, layout, copy, artwork and states. This change turns the placeholder boot into the real window and runs the first full session up to the final text; actual insertion into the target window is the next change (`focus-and-insert`).

## Goals / Non-Goals

**Goals:**
- A 408×468 GPUI window with the two mockup themes selected from the system appearance, mockup layout/copy/statuses, embedded mockup artwork and system-resolved fonts.
- All screen states (`download`, `welcome`, `record.preparing`, `record.listening`, `finalizing`, `no-mic`, `error`) and the microphone popover driven by a pure, unit-tested session model.
- Session wiring: background download with progress and retry; welcome persists `intro_seen`; `record.preparing` starts capture immediately while the model loads in parallel; early audio stays in memory and is recognized in order; partials update the draft through `DraftEditor`; Enter/Space flushes and hides the window; Esc cancels everywhere; microphone choice persists in `config.toml`; process exits cleanly and releases the model.
- Working keyboard input on X11 via in-process `XSetInputFocus`; keys work in US and RU layouts.

**Non-Goals:**
- Inserting text into the previously focused window (remember target, clipboard save/set/restore, Ctrl/Cmd+V via `enigo`, Wayland best-effort, OS permission/UIPI messages) — `focus-and-insert`.
- Wayland-native windowing (feature `wayland` stays off; on Wayland the X11 backend via XWayland is used best-effort), IME, bundled fonts, manual theme choice.
- Changing the model manifest/download source, packaging, README, release pipelines — `release-and-docs`.
- Decorative mockup chrome outside the card (the cat ears above the window, window shadow/rounded outer corners) — the 408×468 card fills the window; the cat illustration, brand mark and icons inside the card are reproduced.

## Decisions

### GPUI window
- Dependencies: `gpui = "0.3.0"`, `gpui_platform = { version = "0.3.0", features = ["x11"] }`; Linux-only `raw-window-handle = "0.6.2"` and `x11rb = { version = "0.13.2", default-features = false }` for the focus helper. On Windows/macOS the `x11` feature is inert (target-gated dependency) and GPUI uses its native platform backend.
- Boot: keep `--version`, path resolution, cache dir creation, instance lock and config loading before GUI startup. The placeholder `match startup_state` is removed: `main` runs the GPUI application window (`gpui_platform::application().with_assets(...).run(...)`) and returns `ExitCode::SUCCESS` when the app quits.
- Window options (from the spike): `Bounds::centered(None, size(px(408.), px(468.)), cx)`, `WindowKind::PopUp`, `TitleBarOptions { title: Some("мурлыка"), appears_transparent: true, traffic_light_position: None }`, `window_decorations: Some(WindowDecorations::Client)`, `app_id: Some("murlyka")`, `focus: true`, `show: true`.
- Closing: `window.remove_window()` followed by `cx.quit()`; `Application::run` returns and the process exits 0.

### Themes, fonts and artwork
- `Theme` struct with colour tokens and font roles; built from the mockup palettes:
  - «Тихий сад» (light): surface `#fffaf0`, surface-2 `#f6efe1`, popover `#fffdf7`, text `#2c3527`, text-soft `#46513f`, muted `#7d8874`, muted-2 `#9aa38f`, border `#d9d3c1`, border-soft `#e8e1d1`, accent `#6e8f5c`, accent-strong `#567549`, on-accent `#fffaf0`, rec `#d27b54`, warm `#c98a3e`, chip `#f3eee0`, track `#e6dfce`, hover `rgba(110,143,92,.09)`.
  - «Тёплый вечер» (dark): surface `#1e2822`, surface-2 `#26322a`, popover `#243029`, text `#f2ebda`, text-soft `#d5d1c2`, muted `#9aa596`, muted-2 `#7c877d`, border `#39473c`, border-soft `#2f3b33`, accent `#e2b66a`, accent-strong `#e2b66a`, on-accent `#1a231d`, rec `#e07a5f`, warm `#e2b66a`, chip `#263229`, track `#2f3e34`, hover `rgba(226,182,106,.09)`.
- Theme selection from `window.appearance()`: `Dark | VibrantDark` → «Тёплый вечер», everything else → «Тихий сад». Read on every render so an appearance change repaints without config.
- Fonts are resolved once at startup from `cx.text_system().all_font_names()`: UI role candidates `Inter`, `Segoe UI`, `Helvetica Neue`, `SF Pro Text`, `Noto Sans`, `Liberation Sans`, `DejaVu Sans`, `IBM Plex Sans`; display/draft serif candidates `Iowan Old Style`, `Palatino Linotype`, `Palatino`, `Georgia`, `Noto Serif`, `PT Serif`, `Liberation Serif`, `DejaVu Serif`; mono candidates `SF Mono`, `Menlo`, `Consolas`, `DejaVu Sans Mono`, `Liberation Mono`, `Noto Sans Mono`. First available wins; fallback `.SystemUIFont`. No font files are bundled.
- Artwork from the mockup is embedded as small SVG files under `crates/murlyka/assets/` through a minimal `AssetSource` (`include_bytes!`): brand cat mark, sleeping cat, microphone, chevron, mic-off and cloud-error icons. Render with `svg().path(...)`; no external files at runtime.
- Layout follows the mockup proportions: header (padding ~17/20/9, brand 13.5 semibold with 17 px mark, status chip 11.5 pill with 7 px dot), centered screens (kicker 10.5 uppercase, serif `h2` 24, lead 13.5), record view (label «черновик» + mono timer, 38 px wave of 30×3 px accent bars, serif draft 21 px/1.46, italic placeholder, Backspace hint), footer (mic chip pill, key hints with kbd chips), buttons (primary accent-strong pill, ghost bordered), popover anchored above the footer with its own surface, border and list rows with radio markers. Shadows/blur are approximated by solid surfaces and borders.

### Pure session model
- New pure module `crates/murlyka/src/session.rs` (no GPUI, `cpal`, filesystem or thread imports; unit tests next to code). It owns the current `AppState` (via `lifecycle::reduce`), one `DraftEditor`, `empty_hint: bool`, and `mic_popover_open: bool`, and exposes the current state, draft text, hint/popover flags, and the final text once ready.
- It accepts abstract inputs and returns adapter effects:
  - Keys (`Key::Enter`, `Space`, `Escape`, `Backspace`, `Sign(char)`, `Other`): Backspace and signs edit the draft only in `record.*`; Enter/Space in `record.*` reduce `FinishRequested { draft_empty }` — empty keeps the state and sets the hint, non-empty enters `finalizing` and yields a finish-recognition effect; Esc closes an open popover first and otherwise reduces `Cancel`; other keys are ignored in every state; welcome/download/finalizing/no-mic/error react only to Esc and their own actions.
  - Events: download progress/finished/failed, model ready/failed, partial text (applied through `DraftEditor::apply_partial` when in `record.*`), final text (`apply_final`, then `FinalTextReady` → `inserting`), no-mic, hint expiry.
  - Actions: «Попробовать» (`welcome` → `record.preparing` + persist-intro effect), retry on download failure (reduce `Retry`), retry from `error` (reduce `Retry` → `download`), «Повторить» in `no-mic` (reduce `MicRetry` → `record.preparing`), choosing a microphone (persist + restart capture; from `no-mic` reduces `MicRetry`), «Не вижу микрофон» (`no-mic`).
- The empty-draft hint is set on an empty finish request, cleared on the hint-expiry event, on any draft edit, and on leaving the recording state.

### Session orchestration
- The GPUI view owns the session model, backend channels and handles. Background work runs on plain `std::thread`s and `cpal`'s callback; events travel through `std::sync::mpsc` channels into the view. One foreground ticker loop (~33 ms) drains events, polls `Capture::try_error()`, expires the empty hint and updates the timer/wave, then calls `cx.notify()`. Model load, download and recognition never run on the UI thread.
- Download: the adapter starts `model_store::ensure_model(spec, model_dir, &base_url, progress_callback)` on a thread; the callback throttles to changed percent and sends `DownloadProgress { downloaded, total }`. `Ok` sends `DownloadFinished { intro_seen }` using the loaded config flag; `Err` logs context to stderr (no URL query, no text) and sends `DownloadFailed`. Retry spawns a fresh download; `ensure_model` already re-checks stored files.
- Welcome: «Попробовать» calls `config::mark_intro_seen(config_dir)` (failure logged to stderr, session continues), reduces `Try` and starts recording.
- Recording pipeline: on entering `record.preparing` from startup/welcome/no-mic retry:
  1. `Capture::start(config.microphone.as_deref(), on_samples)` starts immediately; `on_samples` sends mono 16 kHz chunks into an in-memory `mpsc` channel feeding the engine. A `Capture::start` error reduces `NoMic`.
  2. An engine thread loads `Recognizer::load(model_dir)` and sends `ModelReady` or `ModelFailed`. With feature `sherpa` disabled the engine reports `ModelFailed` immediately (build-only path; CI stays feature-off, real recognition needs `--features sherpa` and the fork libs).
  3. Until the model is ready, samples stay queued in memory (capture order). After load the engine feeds the queued audio through `StreamingRecognizer::accept` into `EarlyBuffer`-equivalent order (queue drain before live samples); every non-empty `Some(text)` becomes a `Partial(String)` event, which the view applies via `apply_partial`.
  4. On finish the view drops `Capture` (stops capture), sends `Finish` to the engine; the engine drains queued audio, calls `StreamingRecognizer::finish()` (includes trailing audio) and sends `Final(String)`.
  5. The view applies `apply_final`, reduces `FinalTextReady` → `inserting`, hides/removes the window, reduces `InsertionDone` → `closed`, quits. In this change the insertion step is a no-op seam — the text stays only in memory and is not placed into any window; `focus-and-insert` replaces the seam with real insertion.
- Cancel: `Cancel` → `closed(cancelled)`; drop capture, signal the engine to stop, remove window, quit.
- Microphone: `audio::list_input_devices()` supplies `{id, name, label, is_default}`. The active chip label is the stored config id when present in the list, otherwise the default device's label. Choosing a device calls a new `config::set_microphone(config_dir, Some(id))` helper (load, set, `save_atomic`, preserving `intro_seen`; unit-tested) and restarts capture: from `no-mic` it reduces `MicRetry` and starts a fresh engine; during `record.*` it drops the old capture and starts a new `Capture` into the same engine channel, keeping state and draft; a start failure reduces `NoMic` and stops the engine. «Не вижу микрофон» reduces `NoMic`. «Повторить» reduces `MicRetry` and starts capture/engine again. If listing devices itself fails, the popover shows no rows and `no-mic` still offers retry.
- Nothing recognized or captured is logged or written to disk; errors carry only static context and file names.
- CLI tests: the placeholder-boot tests in `crates/murlyka/tests/cli.rs` that expected an immediate exit with a present model or an exit 1 on download failure no longer hold and would hang headless CI. Keep the tests that finish before GUI startup (`--version`, second launch while the lock is held, malformed config) and replace the removed boot/download/welcome coverage with pure session-model unit tests (`startup_state` mapping, welcome does not persist `intro_seen` until «Попробовать», download failure marks the screen failed and retry restarts).

### X11 focus helper
- GPUI's `Window` implements `raw_window_handle::HasWindowHandle`. On Linux (`#[cfg(target_os = "linux")]` module), get the `XcbWindowHandle`/`XlibWindowHandle` XID, connect with `x11rb::rust_connection::RustConnection::connect(None)`, call `set_input_focus(InputFocus::NONE, xid, CURRENT_TIME)` and flush. Errors are ignored (best-effort). The helper is called after the window is mapped (first ticker pass) and after every mouse click that needs the keyboard again («Попробовать», retries, microphone actions); `window.focus(&focus_handle, cx)` keeps GPUI's internal focus on the root `track_focus` element. On non-X11 handles/OSes it is a no-op.
- Key conversion in `on_key_down`: ignore keystrokes with Control, Alt or platform modifiers (Shift allowed); map `key` `"enter"`, `"space"`, `"escape"`, `"backspace"`; otherwise use `key_char` (falling back to `key` for single ASCII chars) and accept only one of `.,!?;:` as `Sign`; everything else is `Other`.

### Screen, status and copy map

| State | Status chip (tone) | Screen |
|---|---|---|
| `download` | «учусь слушать» (load) | kicker «первый запуск», cat, «Учусь слушать», lead «Скачиваю слух для распознавания: модель GigaAM-v4, 259 МБ. Один раз — дальше всё локально.», progress bar, `N из 259 МБ` + percent, fine «можно не смотреть — я мурлыкну, когда буду готова» |
| `download` failed | «осечка» (error) | cloud icon, «Слух не скачался», lead «Не удалось загрузить модель GigaAM-v4. Проверь соединение — и попробуем ещё раз.», «Попробовать снова» |
| `welcome` | «знакомимся» (done) | kicker «знакомство», cat, «Давай познакомимся», learner phrase, key line, «Попробовать» |
| `record.preparing` | «просыпаюсь» (load) | record view, placeholder «просыпаюсь…», dim wave |
| `record.listening` | «слушаю» (rec) | record view, placeholder «скажи что-нибудь…», animated wave |
| `finalizing` | «собираю слова…» (load) | record view, frozen wave, key hints hidden |
| `no-mic` | «тишина» (error) | mic-off icon, «Не слышу микрофон», lead «Проверь доступ в системе или выбери другой микрофон — я подожду.», «Выбрать микрофон», «Повторить», footer with Esc закрыть |
| `error` | «осечка» (error) | cloud icon, «Слух не скачался», lead «Не удалось загрузить модель GigaAM-v4. Проверь соединение — и попробуем ещё раз.», «Попробовать снова» |

- Record view also shows «черновик», mm:ss timer (starts at 00:00 when preparing begins, ticks while recording, freezes in finalizing), 30-bar wave animated from elapsed time (~20–30 fps via the ticker), draft text in serif with italic placeholder, footer mic chip + `Enter вставить` / `Esc отмена`; in `no-mic` footer hint is `Esc закрыть`.
- Download position: `N` is `round(downloaded / 1_000_000)` out of 259, percent `downloaded * 100 / total` (0 before the first progress event).
- Empty draft hint: placeholder switches to «пока пусто — скажи что-нибудь…» (rec colour) for ~1.3 s and then returns to the phase placeholder.
- Microphone popover: head «откуда слушать?» with `×`, rows with radio marker + label (default device marked), action «Не вижу микрофон»; opens above the footer from the mic chip in record and no-mic states; Esc or `×` closes it.

## Risks / Trade-offs

- [GPUI pulls a large dependency graph (wgpu, platform crates) and may need new license entries] → Gate locally with `cargo clippy`/`cargo test`; CI `deny` job catches licenses, extend `deny.toml` allow-list only for valid licenses.
- [X11 PopUp focus is override-redirect and ignores `_NET_ACTIVE_WINDOW`] → In-process `XSetInputFocus` via `x11rb` after map and after clicks; no `xdotool` runtime dependency.
- [Wayland is served through XWayland only in this change] → Documented limitation; focus/insert on Wayland stays best-effort in `focus-and-insert`.
- [Text insertion is not implemented here] → After Enter the window hides and exits without inserting; owner can test the full visible UI and live draft, and `focus-and-insert` adds insertion next.
- [Default build has no recognizer (feature `sherpa` off)] → Recording ends in `error` in default builds; real sessions need `--features sherpa` with fork libs (`SHERPA_ONNX_LIB_DIR`, runtime library path).
- [Fonts depend on installed families] → Candidate lists cover common Linux/macOS/Windows fonts; fallback `.SystemUIFont`.

## Open Questions

None blocking. Deferred to later changes: Wayland-native windowing, IME, bundled fonts, exact permission messages (macOS/Windows) and terminal paste.
