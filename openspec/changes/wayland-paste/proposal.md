# Proposal

## Why

In a GNOME Wayland session (Ubuntu on Yoga) the murlyka window runs as an X11/XWayland client and sends the paste shortcut through XTEST, which only reaches XWayland applications. Wayland-native apps — ptyxis, xfce4-terminal, GNOME apps, Firefox — never receive Ctrl+V or Ctrl+Shift+V, so dictation does not insert text on Ubuntu GNOME. The spike on Yoga confirmed that the xdg-desktop-portal `RemoteDesktop` v2 virtual keyboard (`NotifyKeyboardKeycode`) injects into Wayland-native apps, that a `persist_mode = 2` `restore_token` skips the «Allow Remote Control?» dialog on later runs when the session is closed with `Session.Close`, and that the X11 clipboard is bridged to Wayland by the compositor.

## What Changes

- Wayland session detection (`WAYLAND_DISPLAY` set) and a `RemoteDesktop` portal injector: persistent keyboard session (`persist_mode = 2`), restore token persisted to `config.toml`, `NotifyKeyboardKeycode` with evdev keycodes, session closed before exit; XTEST fallback when the portal has no `RemoteDesktop` interface.
- Insertion preparation becomes asynchronous: the window stays visible (finalizing screen) while the injector is prepared, so the first-time consent dialog appears over the window without freezing it; the existing failure screen and retry are kept.
- In a Wayland session the app no longer saves or restores X11 focus (the compositor returns focus when the popup closes); X11/i3, Windows and macOS focus handling is unchanged.
- New `paste_shortcut` setting in `config.toml` (`ctrl_v` default, `ctrl_shift_v` for native terminals) and a footer paste-shortcut chip with the «КАК ВСТАВЛЯТЬ» popover, shown only in Wayland sessions.
- README: Wayland paste section, the chip, both config keys and manual checklist item.
- Delta specs for `insert`, `window` and `release`.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `insert`: Wayland portal paste, restore-token persistence, Wayland shortcut setting and fallback.
- `window`: paste-shortcut chip and popover, Wayland focus handling, Esc closes any open popover.
- `release`: README documents Wayland paste, the chip and config keys.

## Impact

- New `crates/murlyka/src/wayland.rs` portal client (direct `zbus` dependency at the version already in `Cargo.lock`, blocking API); `crates/murlyka/src/{insert,window,focus,config}.rs`; `crates/murlyka-core/src/{state,insert}.rs`; new icon asset for the chip; `README.md`.
- Out of scope: making the window itself Wayland-native, direct text typing without the clipboard, GNOME Shell extensions, other compositors beyond the portal fallback; the SIGSEGV on Esc while the model is still loading is a separate change.
