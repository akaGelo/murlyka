# Spec Delta

## ADDED Requirements

### Requirement: Terminal targets use Ctrl+Shift+V
On Linux and Windows, when the remembered target belongs to a terminal application (for example Herdr App, kitty, xterm, Alacritty, WezTerm, foot, GNOME Terminal or Konsole), insertion MUST send Ctrl+Shift+V instead of Ctrl+V. Non-terminal targets MUST keep Ctrl+V, macOS MUST keep Cmd+V, and unknown targets MUST use the default shortcut.

#### Scenario: Herdr App terminal target
- **WHEN** the remembered target window is Herdr App (`herdr-app`)
- **THEN** insertion sends Ctrl+Shift+V, which Herdr App binds to `terminal.paste`

#### Scenario: Known Linux terminal target
- **WHEN** the remembered X11 target has a terminal `WM_CLASS` such as `kitty`, `xterm` or `Alacritty`
- **THEN** insertion sends Ctrl+Shift+V

#### Scenario: Known Windows terminal target
- **WHEN** the remembered Windows target has a terminal window class such as `CASCADIA_HOSTING_WINDOW_CLASS`, `ConsoleWindowClass` or `mintty`
- **THEN** insertion sends Ctrl+Shift+V

#### Scenario: Non-terminal target keeps Ctrl+V
- **WHEN** the target is an editor or browser such as `gedit` or Firefox
- **THEN** insertion sends Ctrl+V as before

#### Scenario: macOS keeps Cmd+V
- **WHEN** the target is a terminal on macOS
- **THEN** insertion still sends Cmd+V

#### Scenario: Unknown target uses default
- **WHEN** the target identity cannot be determined, for example on Wayland fallback
- **THEN** insertion sends the default Ctrl+V (Cmd+V on macOS)
