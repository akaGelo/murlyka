# Spec Delta

## MODIFIED Requirements

### Requirement: Russian README with visuals
`README.md` MUST be written in Russian and MUST show what the app looks like using real screenshots and a link to the interactive mockup, and MUST cover install, build from source, first-run model download, keys, Wayland paste through the portal with the paste-shortcut chip and config keys, OS hotkey setup for i3/GNOME/KDE/Windows/macOS, privacy, limitations, permissions and a manual check list.

#### Scenario: README shows the interface
- **WHEN** a reader opens the README
- **THEN** screenshots of the real window are embedded and `docs/mockup.html` is linked

#### Scenario: README covers installation and hotkeys
- **WHEN** a reader wants to install and bind a hotkey
- **THEN** the README documents the Linux release installer, the macOS and Windows release archives with their Gatekeeper/SmartScreen steps, building with sherpa, hotkey setup examples for i3, GNOME, KDE, Windows and macOS, and for macOS the Shortcuts «Открыть приложение» + «Меню „Службы“» path with the recommended `⌃⌥M` chord and links to `docs/macos.md` and `docs/macos-setup.txt`

#### Scenario: README states limitations and permissions
- **WHEN** a reader checks platform support
- **THEN** the README explains X11/XWayland-only windowing, Wayland paste through the RemoteDesktop portal with the «Ctrl+V»/«Ctrl+Shift+V» chip and the `paste_shortcut`/`wayland_restore_token` keys, terminal Ctrl+Shift+V behaviour, macOS Accessibility/Input Monitoring, Windows UIPI and the clipboard restore caveat on bare X11

### Requirement: Unsigned macOS and Windows guidance
Because releases are not signed with an Apple Developer ID or a Windows code-signing certificate, `README.md` MUST describe the macOS Gatekeeper and TCC steps and the Windows SmartScreen step for opening the downloaded artifacts.

#### Scenario: macOS user opens the downloaded app
- **WHEN** a reader installs the macOS release
- **THEN** the README explains removing `com.apple.quarantine` or allowing the app in Privacy & Security, granting Microphone, Accessibility and Input Monitoring permissions in System Settings, launching the app from Shortcuts with «Открыть приложение» or `open -na Murlyka.app`, assigning the hotkey through «Меню „Службы“» in System Settings → Keyboard → Keyboard Shortcuts → Services, and that ad-hoc updates may ask for Microphone, Accessibility and Input Monitoring again

#### Scenario: Windows user opens the downloaded archive
- **WHEN** a reader installs the Windows release
- **THEN** the README explains the SmartScreen «Windows protected your PC» prompt, «More info» → «Run anyway» or unblocking the archive, and that there is no installer

## ADDED Requirements

### Requirement: macOS setup guide
The repository MUST include `docs/macos.md` with screenshots of the Shortcuts setup and `docs/macos-setup.txt` as a plain-text version for agents; `README.md` MUST link both. `docs/macos.md` MUST cover install, Gatekeeper, first-run model download, permissions and re-grant after ad-hoc updates, the Shortcuts «Открыть приложение» action with «Меню „Службы“» and the `⌃⌥M` hotkey through Services, troubleshooting, and a live verification table with unverified items called out.

#### Scenario: macOS guide with screenshots
- **WHEN** a reader opens `docs/macos.md`
- **THEN** it shows screenshots of the Shortcuts «Открыть приложение» action, the «i» panel with «Меню „Службы“» and the Services hotkey, and links `docs/macos-setup.txt`

#### Scenario: text version for agents
- **WHEN** an agent reads `docs/macos-setup.txt`
- **THEN** it gets the install commands, the Shortcuts CLI limits (`run/list/view/sign` only), the GUI steps handed to the owner and the verification commands
