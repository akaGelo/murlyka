# Spec Delta

## ADDED Requirements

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
