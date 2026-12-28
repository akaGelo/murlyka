# Design

## Context

See `proposal.md` — Why. Verified on Yoga (Ubuntu 26.04, GNOME Shell 50, Wayland, xdg-desktop-portal 1.21.1, xdg-desktop-portal-gnome 50):

- `org.freedesktop.portal.RemoteDesktop` version 2 is exposed; `CreateSession`, `SelectDevices` (`types = 1` keyboard, `persist_mode = 2`), `Start` returns `restore_token`; `NotifyKeyboardKeycode(session, options, keycode, state)` with evdev keycodes (Ctrl 29, Shift 42, V 47, Return 28) injects into ptyxis (Wayland-native) and zenity (GTK/Wayland) with Ctrl+Shift+V and Ctrl+V respectively.
- With a stored `restore_token`, `Start` returns in ~0.01 s and no dialog is shown; closing the session with `org.freedesktop.portal.Session.Close` keeps the token valid across runs (5/5 consecutive sessions). Without `Close` a token was lost once and the dialog returned (xdg-desktop-portal 1.21 bug, upstream PR #2001).
- X11↔Wayland clipboard bridging works in both directions: an X11 `CLIPBOARD` owner (xclip) is seen by `wl-paste`, and a Wayland owner by X11 `xclip`; arboard (X11) can be reused unchanged.
- GNOME does not expose the focused Wayland window class (`org.gnome.Shell.Introspect.GetWindows` is portal-only, `ext-foreign-toplevel-list` is not implemented), so a Wayland session cannot auto-detect terminals.
- `XGetInputFocus`/`XSetInputFocus` under GNOME XWayland: the popup gets keys, but calling X11 focus restore on close can steal focus from a Wayland window; focus should be left to the compositor.

## Goals / Non-Goals

**Goals:**
- Paste into Wayland-native apps on GNOME Wayland through the RemoteDesktop portal.
- One-time consent, persistent restore token in `config.toml`, graceful session close.
- Predictable paste shortcut in Wayland sessions via `config.toml` and a visible footer chip; automatic classification kept on X11/i3, Windows and macOS.
- Wayland session leaves focus restoration to the compositor.
- No settings screen, no new daemon, no GNOME Shell extension; graceful XTEST fallback where the portal lacks RemoteDesktop.

**Non-Goals:**
- Native Wayland windowing (GPUI window stays X11/XWayland).
- Direct keystroke typing of the transcript (clipboard paste only).
- Auto-detecting the focused Wayland window class or the terminal target on Wayland.
- Changing Windows/macOS behaviour; SIGSEGV on early Esc during model load (separate change).

## Decisions

- **Wayland session detection:** `WAYLAND_DISPLAY` is set and non-empty → Wayland session. A pure helper `is_wayland_session_from(wayland_display: Option<&OsStr>) -> bool` keeps it unit-testable; callers pass `std::env::var_os("WAYLAND_DISPLAY")`.
- **Portal client (`wayland.rs`, blocking zbus):** add direct `zbus` dependency matching the version already in `Cargo.lock` (5.19.1, blocking API; no new runtime). The blocking connection uses a 10 s method timeout for plain calls (`NotifyKeyboardKeycode`, `Close`, `Introspect`) while waiting for a `Response` signal stays untimed (the consent dialog belongs to the user). One `WaylandSession` owns the session bus connection and portal session path:
  1. `CreateSession` with `handle_token`/`session_handle_token`, wait for the `org.freedesktop.portal.Request.Response` signal on `/org/freedesktop/portal/desktop/request/<sender>/<token>` (subscribe before the call). No artificial timeout while the consent dialog is open; a vanished bus/portal is an error.
  2. `SelectDevices` with `handle_token`, `types = 1` (keyboard), `persist_mode = 2`, and `restore_token` when `config.toml` has one; wait for its `Response` before calling `Start`.
  3. `Start`; read `devices` (keyboard bit must be set) and `restore_token` from the response and persist the token as `wayland_restore_token` if it differs from the stored value (never logged). Non-zero response codes become `PortalError::ResponseFailed(code)` and are logged without the token.
  4. `paste(shortcut)`: `NotifyKeyboardKeycode(session, {}, code, state)` with evdev keycodes — Ctrl 29 (Ctrl+V), Ctrl 29 + Shift 42 (Ctrl+Shift+V), V 47; a pure `run_key_sequence` presses modifiers in order, clicks V, releases in reverse order and releases already-pressed keys best-effort on any failure (any D-Bus error → `InsertError::PasteFailed`).
  5. `close()`: `org.freedesktop.portal.Session.Close` before the process exits so the restore token stays valid.
  Detection of the portal: the Introspect reply must name the exact `org.freedesktop.portal.RemoteDesktop` interface; if it is missing (for example xdg-desktop-portal-wlr) or the portal cannot be introspected at all, insertion falls back to the existing XTEST injector and does not show a failure. Request tokens include a per-call random component.
- **Async preparation:** `attempt_insertion` no longer blocks the UI thread. It keeps the window visible on the `finalizing` screen, spawns a background task that builds the clipboard state and the injector (`PreparedInsertion`), and returns the result to the view (`WeakEntity::update_in`) with a single in-flight guard. `Ok` → hide the window and run the timed paste task as today; `Err` → `session.insertion_failed(error)` shows the insertion failure screen, and «Попробовать снова» repeats the async preparation. On Wayland the injector is `WaylandKeys` (portal session); elsewhere it stays `EnigoKeys` (XTEST/native). The clipboard write/restore stays arboard on X11 and the portal session is closed at the end of `finish`, after the clipboard handover wait.
- **Shortcut selection:** in a Wayland session the shortcut comes only from `paste_shortcut` in `config.toml` (`PasteShortcut::CtrlV` default, `PasteShortcut::CtrlShiftV`), serialized as `ctrl_v` / `ctrl_shift_v` in `murlyka-core::state::Config`, applied to every target. Outside Wayland sessions `paste_shortcut` is ignored and the existing `WM_CLASS`/window class/bundle classification is kept. Invalid values are a config parse error like any other malformed config.
- **Focus in Wayland sessions:** `FocusReturn::capture` returns no saved window and not-terminal in a Wayland session, and `restore` becomes a no-op (no `XSetInputFocus`), letting Mutter return focus when the popup closes; `give_keyboard_focus` stays as is. X11/i3, Windows and macOS paths are untouched.
- **Chip and popover:** footer left cluster becomes the microphone chip (shrinks and truncates further) plus, only in Wayland sessions, a paste-shortcut chip: new `assets/keyboard.svg` icon + `Ctrl+V` or `Ctrl+Shift+V`, styled like the microphone chip (rounded 9, muted 12 px). Pressing it opens the popover «КАК ВСТАВЛЯТЬ» (same look as «ОТКУДА СЛУШАТЬ?», anchored left above the footer, with ×) with two radio rows «Ctrl+V — окна» and «Ctrl+Shift+V — терминалы». Choosing a row saves `paste_shortcut` via `config::set_paste_shortcut`, updates the view and closes the popover. Only one popover is open at a time (opening one closes the other); Esc closes the open popover first. The chip is hidden outside Wayland sessions and in the insertion failure footer.
- **Config:** `Config` gains `paste_shortcut: PasteShortcut` (serde snake_case, `#[serde(default)]` = `ctrl_v`, always serialized so the key is discoverable) and `wayland_restore_token: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`); `config::set_paste_shortcut` and `config::set_wayland_restore_token` rewrite atomically preserving the other keys, and refuse malformed configs like the existing setters.
- **README copy:** update «Ограничения и разрешения» (Wayland: X11/XWayland window, portal paste, one-time «Allow Remote Control?», native terminals need Ctrl+Shift+V), add a short «Вставка на Wayland» subsection with the chip, `paste_shortcut` values and `wayland_restore_token`, and a manual checklist item (GNOME Wayland first-run consent, chip, ptyxis/Claude Code paste, zenity Ctrl+V, focus return, second run without dialog).
- **Verification on Yoga:** build with `--features sherpa`, run live on the GNOME Wayland session: first insertion shows the dialog once and saves the token; a second run pastes without dialog (verified via a real terminal and a GTK entry); token survives across processes; Esc while recording closes the window and focus returns to the previous Wayland window; chip toggles shortcut and persists; Xvfb + i3 smoke for the X11 path; Windows/macOS compile via CI only.

## Risks / Trade-offs

- [Wayland cannot detect terminals] → explicit `paste_shortcut` + visible chip; default `ctrl_v` works in GUI apps, `ctrl_shift_v` in native terminals.
- [First run shows a portal consent dialog] → awaited during async preparation with the finalizing screen visible; denial shows the retryable failure screen.
- [xdg-desktop-portal 1.21 may drop a restore token after a failed restore] → always close the session gracefully; if the portal asks again, answering once restores silence.
- [Focus return under GNOME is unverified without X11 restore] → live check on Yoga during implementation; if the compositor does not return focus, adjust the Wayland focus handling in a follow-up revision of this change.
