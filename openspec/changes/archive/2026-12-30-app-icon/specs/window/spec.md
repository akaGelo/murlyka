# Spec Delta

## ADDED Requirements

### Requirement: X11 window icon
On Linux the window MUST provide the Murlyka application icon to the X11 window manager as its window icon.

#### Scenario: Window opens on X11
- **WHEN** the window opens on Linux X11 or XWayland
- **THEN** the X11 window carries the Murlyka icon in `_NET_WM_ICON`
