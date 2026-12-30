# release Specification

## Purpose

Repository licensing and third-party credits, Russian user documentation with screenshots and the interactive mockup, and the Linux binary release pipeline with a checksum-verified installer.

## Requirements

### Requirement: License and third-party credits
The repository MUST include `LICENSE` with the MITNC-1.1 text and the owner's copyright, Cargo metadata MUST point to `license-file = "LICENSE"`, and `THIRD_PARTY.md` with license texts MUST credit Sber and the GigaAM team, the sherpa-onnx fork/upstream and GPUI. Release archives MUST include the license and third-party notices.

#### Scenario: License file present
- **WHEN** the repository is inspected at the root
- **THEN** `LICENSE` contains MITNC-1.1 with `SPDX-License-Identifier: LicenseRef-MITNC-1.1` and copyright Oleg Vyukov

#### Scenario: Credits include Sber and GigaAM
- **WHEN** a reader opens `THIRD_PARTY.md` or the README credits section
- **THEN** they see the thank-you to Sber and the GigaAM team, plus sherpa-onnx and GPUI attributions with their licenses

#### Scenario: Release archive carries notices
- **WHEN** any release archive (Linux, macOS or Windows) is unpacked
- **THEN** it contains `LICENSE`, `THIRD_PARTY.md` and the `LICENSES/` texts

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

### Requirement: Binary releases and Linux installer
Pushing a `v*` tag MUST trigger a workflow that builds the Linux x86_64 binary with the sherpa feature, publishes a `murlyka-x86_64-unknown-linux-gnu.tar.gz` archive, `SHA256SUMS` and the install script as GitHub Release assets. The install script MUST verify the checksum, install into `~/.local/lib/murlyka`, link `~/.local/bin/murlyka` and the installed binary MUST run without `LD_LIBRARY_PATH`.

#### Scenario: Release build on tag
- **WHEN** a `v*` tag is pushed
- **THEN** the workflow builds the pinned sherpa fork and release binary and publishes the tarball, checksum file and install script to the GitHub Release

#### Scenario: Installer verifies and installs
- **WHEN** the install script runs on Linux x86_64
- **THEN** it downloads the latest archive and checksums, verifies SHA256, installs the binary and libraries under `~/.local` and creates the launcher symlink

#### Scenario: Installed binary works standalone
- **WHEN** the installed binary runs without `LD_LIBRARY_PATH`
- **THEN** it finds the bundled sherpa libraries next to itself and `--version` prints the version

### Requirement: macOS release bundle
The tag workflow MUST build macOS arm64 and macOS x86_64 binaries with the pinned sherpa feature, package each as a zipped `Murlyka.app` with a fixed bundle identity and ad-hoc signing that keeps TCC grants across rebuilds, and publish both zipped app bundles.

#### Scenario: macOS bundles on tag
- **WHEN** a `v*` tag is pushed
- **THEN** the workflow builds the pinned sherpa fork and release binary for `aarch64-apple-darwin` and `x86_64-apple-darwin` and publishes both zipped app bundles

#### Scenario: macOS bundle is a valid app
- **WHEN** a macOS release zip is unpacked
- **THEN** `Murlyka.app/Contents/Info.plist` has `CFBundleIdentifier` equal to `com.github.akagelo.murlyka`, `NSMicrophoneUsageDescription`, `LSUIElement` and `CFBundleIconFile`, the bundle has `Contents/Resources/AppIcon.icns`, the sherpa dylibs resolve from the binary, `codesign --verify --strict` passes, `codesign -d -r-` reports the designated requirement `designated => identifier "com.github.akagelo.murlyka"`, and the binary `--version` prints the release version without `DYLD_LIBRARY_PATH`

#### Scenario: macOS bundle carries notices
- **WHEN** a macOS release zip is unpacked
- **THEN** the app bundle includes `LICENSE`, `THIRD_PARTY.md` and `LICENSES/`

### Requirement: Windows release archive
The tag workflow MUST build the Windows x86_64 binary with the pinned sherpa feature and publish a portable `murlyka-x86_64-pc-windows-msvc.zip` containing `murlyka.exe`, `sherpa-onnx-c-api.dll`, `onnxruntime.dll`, `LICENSE`, `THIRD_PARTY.md`, `README.md` and `LICENSES/`. The executable MUST embed the Murlyka application icon resource with ID 1 so the window, taskbar and shortcuts show it.

#### Scenario: Windows archive on tag
- **WHEN** a `v*` tag is pushed
- **THEN** the workflow builds the pinned sherpa fork and release binary for `x86_64-pc-windows-msvc` and publishes the portable zip

#### Scenario: Windows binary works standalone
- **WHEN** the Windows archive is unpacked
- **THEN** `murlyka.exe --version` prints the release version with the bundled DLLs beside the executable and without extra `PATH` entries

#### Scenario: Windows executable carries the icon
- **WHEN** the Windows archive is unpacked and `murlyka.exe` runs
- **THEN** the window and taskbar show the Murlyka icon embedded in the executable resource with ID 1

### Requirement: Unified release publishing
Release archives MUST be built in separate jobs and published once after all build jobs succeed, with one `SHA256SUMS` covering every archive and the Linux install script; rerunning a release for an existing tag MUST replace assets without failing.

#### Scenario: All platforms in one release
- **WHEN** a `v*` tag is pushed and all build jobs succeed
- **THEN** the GitHub Release contains the Linux x86_64 tarball, both macOS zips, the Windows zip, one `SHA256SUMS` with entries for each archive, and `install-linux.sh`

#### Scenario: Release rerun is idempotent
- **WHEN** the release workflow is rerun for a tag whose GitHub Release already exists
- **THEN** the existing assets are replaced with the newly built ones and the workflow succeeds

### Requirement: Unsigned macOS and Windows guidance
Because releases are not signed with an Apple Developer ID or a Windows code-signing certificate, `README.md` MUST describe the macOS Gatekeeper and TCC steps and the Windows SmartScreen step for opening the downloaded artifacts.

#### Scenario: macOS user opens the downloaded app
- **WHEN** a reader installs the macOS release
- **THEN** the README explains removing `com.apple.quarantine` or allowing the app in Privacy & Security, granting Microphone, Accessibility and Input Monitoring permissions in System Settings, launching the app from Shortcuts with «Открыть приложение» or `open -na Murlyka.app`, assigning the hotkey through «Меню „Службы“» in System Settings → Keyboard → Keyboard Shortcuts → Services, and that TCC grants persist across updates because the app keeps the `com.github.akagelo.murlyka` identity with an identifier-based designated requirement, with a one-time re-grant after switching from older ad-hoc builds

#### Scenario: Windows user opens the downloaded archive
- **WHEN** a reader installs the Windows release
- **THEN** the README explains the SmartScreen «Windows protected your PC» prompt, «More info» → «Run anyway» or unblocking the archive, and that there is no installer

### Requirement: macOS setup guide
The repository MUST include `docs/macos.md` with screenshots of the Shortcuts setup and `docs/macos-setup.txt` as a plain-text version for agents; `README.md` MUST link both. `docs/macos.md` MUST cover install, permissions, the Shortcuts hotkey setup, troubleshooting and a live verification table.

#### Scenario: macOS guide with screenshots
- **WHEN** a reader opens `docs/macos.md`
- **THEN** it shows screenshots of the Shortcuts «Открыть приложение» action, the «i» panel with «Меню „Службы“» and the Services hotkey, and links `docs/macos-setup.txt`

#### Scenario: macOS guide covers install and permissions
- **WHEN** a reader opens `docs/macos.md`
- **THEN** it covers Gatekeeper, first-run model download, Microphone, Accessibility and Input Monitoring permissions, and that TCC grants persist across updates with the stable `com.github.akagelo.murlyka` identity, with a one-time re-grant after switching from older builds

#### Scenario: macOS guide covers hotkey and verification
- **WHEN** a reader opens `docs/macos.md`
- **THEN** it documents the Shortcuts «Открыть приложение» action with «Меню „Службы“», the `⌃⌥M` hotkey through Services, troubleshooting, and a live verification table with unverified items called out

#### Scenario: text version for agents
- **WHEN** an agent reads `docs/macos-setup.txt`
- **THEN** it gets the install commands, the Shortcuts CLI limits (`run/list/view/sign` only), the GUI steps handed to the owner and the verification commands
