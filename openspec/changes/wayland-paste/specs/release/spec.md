# Spec Delta

## MODIFIED Requirements

### Requirement: Russian README with visuals
`README.md` MUST be written in Russian and MUST show what the app looks like using real screenshots and a link to the interactive mockup, and MUST cover install, build from source, first-run model download, keys, Wayland paste through the portal with the paste-shortcut chip and config keys, OS hotkey setup for i3/GNOME/KDE/Windows/macOS, privacy, limitations, permissions and a manual check list.

#### Scenario: README shows the interface
- **WHEN** a reader opens the README
- **THEN** screenshots of the real window are embedded and `docs/mockup.html` is linked

#### Scenario: README covers installation and hotkeys
- **WHEN** a reader wants to install and bind a hotkey
- **THEN** the README documents the release installer, building with sherpa, and hotkey setup examples for i3, GNOME, KDE, Windows and macOS

#### Scenario: README states limitations and permissions
- **WHEN** a reader checks platform support
- **THEN** the README explains X11/XWayland-only windowing, Wayland paste through the RemoteDesktop portal with the «Ctrl+V»/«Ctrl+Shift+V» chip and the `paste_shortcut`/`wayland_restore_token` keys, terminal Ctrl+Shift+V behaviour, macOS Accessibility/Input Monitoring, Windows UIPI and the clipboard restore caveat on bare X11
