# Proposal

## Why

Only Linux x86_64 has a prebuilt release binary; macOS (Apple Silicon and Intel) and Windows users still have to build the pinned sherpa-onnx fork and Мурлыка from source. The owner has no Apple Developer ID and no Windows code-signing certificate, so the macOS and Windows artifacts will be ad-hoc signed or unsigned and the documentation must set honest Gatekeeper/SmartScreen expectations.

## What Changes

- Extend `.github/workflows/release.yml` to build and publish, on a `v*` tag, macOS arm64 (`aarch64-apple-darwin`), macOS x86_64 (`x86_64-apple-darwin`) and Windows x86_64 (`x86_64-pc-windows-msvc`) beside the existing Linux x86_64 build, all with the pinned sherpa-onnx fork commit and `--features sherpa`.
- Package macOS as a `Murlyka.app` bundle (stable bundle id, `Info.plist` with `NSMicrophoneUsageDescription` and `LSUIElement`, bundled dylibs with `@loader_path` rpath) ad-hoc signed and zipped.
- Package Windows as a portable ZIP with `murlyka.exe`, `sherpa-onnx-c-api.dll`, `onnxruntime.dll` and the license/credits files; no installer.
- Build jobs upload artifacts and a single publish job creates or updates the GitHub Release with all target archives, one shared `SHA256SUMS` and `install-linux.sh`, avoiding concurrent release creation.
- Update `README.md`: binary install for macOS/Windows, launching `Murlyka.app` from Shortcuts with `open -na`, removing the quarantine attribute, SmartScreen "Run anyway", and the caveat that ad-hoc releases may ask for Microphone/Accessibility/Input Monitoring again after an update.
- Linux arm64 and Windows arm64 are out of scope for this change: Linux arm64 has no live test device, and Windows x86_64 runs under emulation on Windows on ARM.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release`: tag-triggered releases cover macOS arm64, macOS x86_64 and Windows x86_64 beside Linux x86_64; macOS `.app` bundle and Windows portable archive requirements; README documents unsigned macOS/Windows installation and permission caveats.

## Impact

- `.github/workflows/release.yml`: build matrix, per-target packaging, artifact handoff and one publishing job.
- New packaging scripts for macOS and Windows; `scripts/package-linux.sh` and `scripts/install-linux.sh` stay the Linux path.
- `README.md`: install, first run, permissions and limitations for macOS and Windows.
- `openspec/specs/release/spec.md` via the change delta spec.
- No application runtime code changes are expected; Rust code and pinned dependencies stay as-is.
