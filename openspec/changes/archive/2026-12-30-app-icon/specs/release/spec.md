# Spec Delta

## MODIFIED Requirements

### Requirement: macOS release bundle
The tag workflow MUST build macOS arm64 and macOS x86_64 binaries with the pinned sherpa feature, package each as a zipped `Murlyka.app` with an `Info.plist` carrying a stable bundle id, `NSMicrophoneUsageDescription`, `LSUIElement` and `CFBundleIconFile`, an `AppIcon.icns` in `Contents/Resources`, bundle the sherpa dylibs beside the binary, ad-hoc sign the app, and publish `murlyka-aarch64-apple-darwin.zip` and `murlyka-x86_64-apple-darwin.zip`.

#### Scenario: macOS bundles on tag
- **WHEN** a `v*` tag is pushed
- **THEN** the workflow builds the pinned sherpa fork and release binary for `aarch64-apple-darwin` and `x86_64-apple-darwin` and publishes both zipped app bundles

#### Scenario: macOS bundle is a valid app
- **WHEN** a macOS release zip is unpacked
- **THEN** `Murlyka.app/Contents/Info.plist` has a stable `CFBundleIdentifier`, `NSMicrophoneUsageDescription`, `LSUIElement` and `CFBundleIconFile`, the bundle has `Contents/Resources/AppIcon.icns`, the sherpa dylibs resolve from the binary, `codesign --verify --strict` passes, and the binary `--version` prints the release version without `DYLD_LIBRARY_PATH`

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
