# insert Specification

## Purpose

Inserting the finalized text into the previously focused window via clipboard paste: remembering and restoring the target window, saving and restoring the clipboard, and showing a retryable message when insertion cannot be prepared.

## Requirements

### Requirement: Target window is remembered
Before the dictation window takes input focus, the app MUST remember the previously focused window or application on X11, Windows and macOS, and restore focus to it before pasting. When the target is gone or the platform exposes no focus API (Wayland), insertion MUST be best-effort into the currently focused window.

#### Scenario: Focus target captured on X11
- **WHEN** the dictation window opens over a focused application on X11
- **THEN** the previously focused X11 window is remembered before the popup takes focus

#### Scenario: Focus target captured on Windows and macOS
- **WHEN** the dictation window opens on Windows or macOS
- **THEN** the foreground window or frontmost application is remembered before the dictation window is shown

#### Scenario: Focus restored before paste
- **WHEN** final text is ready and insertion starts
- **THEN** focus returns to the remembered target before the paste shortcut is sent

#### Scenario: Missing target or Wayland fallback
- **WHEN** the remembered target no longer exists or the platform has no focus API
- **THEN** the app does not fail and pastes into the currently focused window when possible

### Requirement: Clipboard paste restores the clipboard
Once the final text is ready the app MUST prepare insertion while visible: create the input injector, save clipboard text and write the final text. On success it MUST hide the window, wait about 120 ms, send the paste shortcut (Ctrl+V, Ctrl+Shift+V or the Wayland `paste_shortcut`; Cmd+V on macOS), wait about 500 ms, restore the saved text or clear the clipboard if it had none, and exit success. The process MUST stay alive until restoration; recognized text MUST NOT reach logs or disk.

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

### Requirement: Insertion failure is shown
If insertion cannot be prepared — clipboard unavailable or unwritable, input simulation unavailable such as missing macOS Accessibility/Input Monitoring, or a denied Wayland RemoteDesktop session — the app MUST keep the window visible and show an insertion failure screen with a retry action and an Esc close hint, without crashing.

#### Scenario: Clipboard preparation fails
- **WHEN** the clipboard cannot be created, read or written
- **THEN** the window stays visible with status «осечка», title «Не получилось вставить», explanation «Проверь доступ к буферу обмена и разрешение на управление вводом (Accessibility / Input Monitoring на macOS) — и попробуем ещё раз.», «Попробовать снова» and an Esc hint

#### Scenario: Input simulation is unavailable
- **WHEN** the keyboard injector cannot be created, for example because macOS accessibility permission is missing
- **THEN** the window shows the same insertion failure screen and does not crash

#### Scenario: Wayland portal permission denied
- **WHEN** the RemoteDesktop session cannot be started or the permission dialog is declined on Wayland
- **THEN** the window shows the same insertion failure screen and «Попробовать снова» requests the portal session again

### Requirement: Retry and cancel insertion failure
Retrying on the insertion failure screen MUST re-attempt insertion with the same final text. Esc on that screen MUST close the window and exit without inserting text.

#### Scenario: Retry succeeds
- **WHEN** the user presses «Попробовать снова» and preparation now succeeds
- **THEN** the window hides, insertion runs with the same final text, and the process exits successfully

#### Scenario: Esc on failure closes without inserting
- **WHEN** Esc is pressed on the insertion failure screen
- **THEN** the window closes and the process exits without inserting text

### Requirement: Terminal targets use Ctrl+Shift+V
On Linux X11 and Windows, when the remembered target belongs to a terminal application (for example Herdr App, kitty, xterm, Alacritty, WezTerm, foot, GNOME Terminal or Konsole), insertion MUST send Ctrl+Shift+V instead of Ctrl+V. Non-terminal targets MUST keep Ctrl+V, macOS MUST keep Cmd+V, and targets without a known class MUST use the default shortcut; in a Wayland session the shortcut comes from `paste_shortcut` instead.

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
- **WHEN** the target identity cannot be determined
- **THEN** insertion sends the default Ctrl+V (Cmd+V on macOS; in a Wayland session the `paste_shortcut` value)

### Requirement: Wayland paste uses the RemoteDesktop portal
In a Wayland session the app MUST send the paste shortcut through the xdg-desktop-portal RemoteDesktop virtual keyboard (`NotifyKeyboardKeycode`, evdev keycodes), requesting a persistent keyboard session (`persist_mode = 2`), reusing the stored `restore_token` from `config.toml`, saving a new token, and closing the portal session before exit. When the portal has no RemoteDesktop interface, insertion MUST fall back to XTEST.

#### Scenario: First Wayland insertion requests permission
- **WHEN** no stored restore token exists and the final text is ready
- **THEN** the window stays visible while the portal permission dialog is answered and the granted restore token is written to `config.toml`

#### Scenario: Later insertions reuse the token
- **WHEN** a stored restore token is accepted by the portal
- **THEN** no permission dialog is shown and the paste shortcut is sent through the portal session

#### Scenario: Portal session is closed after paste
- **WHEN** insertion finishes in a Wayland session
- **THEN** the portal session is closed before the process exits

#### Scenario: Portal without RemoteDesktop falls back to XTEST
- **WHEN** the session's portal does not expose the RemoteDesktop interface
- **THEN** insertion uses the existing XTEST injector

### Requirement: Wayland paste shortcut choice
In a Wayland session the paste shortcut MUST come from `paste_shortcut` in `config.toml`: `ctrl_v` (default) or `ctrl_shift_v`. Other platforms MUST ignore `paste_shortcut` and keep automatic target classification.

#### Scenario: Default Ctrl+V in a Wayland session
- **WHEN** `paste_shortcut` is absent and the session is Wayland
- **THEN** insertion sends Ctrl+V

#### Scenario: Ctrl+Shift+V for native terminals
- **WHEN** `paste_shortcut` is `ctrl_shift_v` in a Wayland session
- **THEN** insertion sends Ctrl+Shift+V, for example into ptyxis or xfce4-terminal

#### Scenario: Other platforms keep classification
- **WHEN** the session is not Wayland
- **THEN** `paste_shortcut` does not change the `WM_CLASS`/window class/application classification

### Requirement: Paste shortcut uses the physical V key
On macOS insertion MUST send Cmd with the ANSI V keycode (9) and on Windows Ctrl with the `VK_V` virtual key (0x56), independent of the active non-Latin keyboard layout, so a Russian layout does not turn Cmd+V into Cmd+A or replace Ctrl+V with a typed character. Linux keeps the X11 `v` keysym; Latin layouts that move letters, such as Dvorak, are not covered.

#### Scenario: Russian layout paste on macOS
- **WHEN** the active macOS keyboard layout is Russian and the final text is ready
- **THEN** insertion sends Cmd with the ANSI V keycode (9) and the text is pasted, not selected

#### Scenario: Russian layout paste on Windows
- **WHEN** the active Windows keyboard layout is Russian and the final text is ready
- **THEN** insertion sends Ctrl with `VK_V` (0x56) and the target application pastes the text

#### Scenario: English layout keeps the same shortcut
- **WHEN** the active keyboard layout is English
- **THEN** insertion sends the same Cmd+V / Ctrl+V sequence
