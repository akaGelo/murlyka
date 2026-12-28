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
- **WHEN** the Linux release archive is unpacked
- **THEN** it contains `LICENSE`, `THIRD_PARTY.md` and the `LICENSES/` texts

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
