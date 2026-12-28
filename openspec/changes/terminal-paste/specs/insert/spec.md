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

## MODIFIED Requirements

### Requirement: Clipboard paste restores the clipboard
Once the final text is ready the app MUST prepare insertion while visible: save clipboard text, write the final text and create the input injector. On success it MUST hide the window (`inserting`), wait about 120 ms, send the paste shortcut (Ctrl+V, Ctrl+Shift+V for Linux/Windows terminals, Cmd+V on macOS), wait about 500 ms, restore the saved text or clear the clipboard if it had none, and exit success. The process MUST stay alive until restoration; recognized text MUST NOT reach logs or disk.

#### Scenario: Preparation happens while the window is visible
- **WHEN** the final text is ready
- **THEN** the previous clipboard text is saved, the final text is written and the input injector is created before the window hides

#### Scenario: Paste sequence with mock adapters
- **WHEN** insertion runs with mock clipboard and keyboard adapters
- **THEN** it reads the previous clipboard text, writes the final text, waits about 120 ms, sends the paste shortcut, waits about 500 ms and restores the clipboard

#### Scenario: Previous clipboard text restored
- **WHEN** the clipboard held a text value before insertion
- **THEN** after insertion the clipboard holds that same text again

#### Scenario: Empty or non-text clipboard cleared
- **WHEN** the clipboard held no text before insertion
- **THEN** after insertion the clipboard is cleared instead of keeping the transcript

#### Scenario: Paste failure still restores the clipboard
- **WHEN** sending the paste shortcut fails
- **THEN** the saved clipboard is still restored before the failure is reported

#### Scenario: Process stays alive until restore
- **WHEN** the final text is ready
- **THEN** the window hides and the process remains alive through the paste wait and clipboard restoration, then exits with success
