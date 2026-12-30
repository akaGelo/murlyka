# Spec Delta

## MODIFIED Requirements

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
