# Proposal

## Why

Insertion works in editors (`gedit`) but not in terminal windows such as the terminal pane of Herdr App: Ctrl+V there is bound to `terminal.paste_image` while text paste is Ctrl+Shift+V (Herdr App also accepts Shift+Insert). Most Linux/Windows terminals use Ctrl+Shift+V (xterm, kitty, Alacritty, WezTerm, GNOME Terminal, Konsole, Herdr App); macOS terminals paste with Cmd+V. Sending plain Ctrl+V therefore inserts nothing in a terminal target.

## What Changes

- Classify the remembered target window/application at capture time: Linux X11 reads `WM_CLASS` via `x11rb`, Windows reads the window class via `GetClassNameW`, macOS checks the frontmost app bundle id/localized name; known terminal identifiers include `herdr-app`, `kitty`, `xterm`, `Alacritty`, WezTerm, foot, GNOME Terminal, Konsole, Windows Terminal/conhost, iTerm2 and similar.
- Pure identifier classifier in `murlyka-core::insert` with unit tests.
- Paste shortcut selection: on Linux and Windows terminal targets send Ctrl+Shift+V; non-terminal targets keep Ctrl+V; macOS keeps Cmd+V; unknown targets (including Wayland fallback) keep the default shortcut.
- Extend the `insert` capability with the terminal paste requirement.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `insert`: adds terminal target detection and Ctrl+Shift+V paste shortcut selection.

## Impact

- `murlyka-core::insert` (classifier), `crates/murlyka/src/{focus,insert,window}.rs`; no new dependencies (existing `x11rb`, `windows-sys`, `objc2-app-kit`, `enigo`).
- Known limitation stays: terminals that reject synthetic input or use a different shortcut cannot be handled generically; Ctrl+Shift+V only.
