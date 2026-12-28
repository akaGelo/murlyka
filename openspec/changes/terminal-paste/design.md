# Design

## Context

See `proposal.md` — Why. `PreparedInsertion::prepare` currently always sends Ctrl+V (Cmd+V on macOS). `FocusReturn::capture` remembers only the target window handle/XID/PID. Herdr App (WM_CLASS `herdr-app`) maps Ctrl+V to `terminal.paste_image` and Ctrl+Shift+V / Shift+Insert to `terminal.paste` (its key bindings `keys.json`: `"ctrl-shift-v": "terminal.paste"`, `"ctrl-v": "terminal.paste_image"`, `"shift-insert": "terminal.paste"`); kitty, Alacritty, WezTerm, GNOME Terminal and Konsole likewise use Ctrl+Shift+V; macOS terminals use Cmd+V.

## Goals / Non-Goals

**Goals:**
- Detect whether the remembered target is a terminal at capture time on Linux X11, Windows and macOS.
- Choose Ctrl+Shift+V for terminal targets on Linux/Windows; keep Ctrl+V elsewhere and Cmd+V on macOS.
- Pure, unit-tested identifier classifier in `murlyka-core::insert`.

**Non-Goals:**
- Generic terminal input detection beyond a curated identifier list.
- Shift+Insert fallback or per-application configuration.
- Changing Wayland fallback (unknown target keeps default Ctrl+V).

## Decisions

- **Pure classifier (`murlyka-core::insert`):** add `pub fn is_terminal_identifier(identifier: &str) -> bool` (case-insensitive, trims whitespace) matching exact known terminal identifiers/classes (`foot`, `footclient`, `st`, `hyper`, `kgx`, `org.gnome.console`, `terminator`, `tilix`) and distinctive substrings such as `terminal`, `herdr`, `kitty`, `xterm`, `alacritty`, `wezterm`, `ghostty`, `konsole`, `rxvt`, `st-`, `cascadia_hosting_window_class`, `consolewindowclass`, `mintty`, `putty`, `iterm2`. Cover unit tests: `herdr-app`, `herdr`, `kitty`, `XTerm`, `Alacritty`, `org.wezfurlong.wezterm`, `Gnome-terminal`, `xfce4-terminal`, `konsole`, `foot`, `footclient`, `st-256color`, `CASCADIA_HOSTING_WINDOW_CLASS`, `ConsoleWindowClass`, `com.apple.Terminal`, `com.googlecode.iterm2`, `org.gnome.Console`, `kgx`, `terminator`, `tilix`; negatives `gedit`, `firefox`, `code`, `org.gnome.gedit`, `status`, `hypertext`, `footnote`, empty string.
- **Capture metadata (`focus.rs`):**
  - Linux X11: when capturing the focused XID, also query the `WM_CLASS` property (`get_property(..., AtomEnum::WM_CLASS, AtomEnum::STRING, ...)`) on a best-effort connection and classify its NUL-separated values (lossy UTF-8); store `terminal: bool` in `FocusReturn`. Missing property/query error → `false`. Wayland/no X11 → `false`.
  - Windows: after `GetForegroundWindow`, read the class name with `GetClassNameW` and classify it; store `terminal`.
  - macOS: classify `NSRunningApplication::bundleIdentifier()` and `localizedName()` (both `Option<Retained<NSString>>`, convert with `to_string()`); store `terminal` (macOS shortcut stays Cmd+V regardless).
  - Every `FocusReturn` impl gets `pub fn is_terminal(&self) -> bool` (fallback returns `false`).
- **Window wiring (`window.rs`):** after `FocusReturn::capture()` before `open_window`, read `terminal_target = focus_return.is_terminal()` and pass it into `SessionView::new` (new field/parameter). `attempt_insertion` calls `PreparedInsertion::prepare(text, self.terminal_target)`; retry uses the same target flag.
- **Shortcut (`crates/murlyka/src/insert.rs`):** `PreparedInsertion::prepare(text, terminal: bool)` stores a `PasteShortcut` on `EnigoKeys`. The press/click/release sequence is a pure helper with injectable key sender so unit tests cover failures at Ctrl press, Shift press, paste click and release while still releasing every pressed modifier. `send_paste`:
  - macOS: press `Key::Meta`, click `Key::Unicode('v')`, release `Key::Meta` (unchanged, also for terminals).
  - Linux/Windows non-terminal: `Key::Control` + `v`.
  - Linux/Windows terminal: press `Key::Control`, press `Key::Shift`, click `v`, release `Key::Shift`, release `Key::Control`.
  - All pressed modifiers MUST be released even if a press/click fails; failures map to `InsertError::PasteFailed`.
- **Tests/verification:** classifier unit tests; `cargo fmt/check/clippy/test/openspec`; Xvfb + i3 smoke verifying focus return still works and, where feasible, a terminal target (e.g. kitty or an xterm configured for Ctrl+Shift+V, or the adapter with `terminal = true` into a terminal) receives Ctrl+Shift+V paste while gedit still receives Ctrl+V; report exactly what was verified.

## Risks / Trade-offs

- [Terminals not in the identifier list] → unknown targets keep Ctrl+V; list covers major Linux/Windows/macOS terminals and Herdr App; extendable in one table.
- [macOS terminal classification unused] → macOS always uses Cmd+V per requirement; `is_terminal` still compiled and used for consistency/tests.
- [Windows/macOS compile risk] → `GetClassNameW` already lives in `Win32_UI_WindowsAndMessaging` (enabled); `bundleIdentifier`/`localizedName` are safe methods on `NSRunningApplication` with existing `NSRunningApplication` feature; CI macOS/Windows jobs verify.
- [Wayland] → no target identity in fallback; default Ctrl+V remains best-effort.

## Open Questions

None. Deferred: Shift+Insert fallback, Wayland-native target detection.
