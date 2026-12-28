# Design

## Context

See `proposal.md` — Why. Today `release.yml` has a single `linux-x86_64` job on `ubuntu-24.04`: it builds the pinned sherpa-onnx fork (`ec02f3b084646ae816bf336cc45f5c224bf5ab17`) C API, runs `cargo build --release --locked --features sherpa`, packages with `scripts/package-linux.sh`, and creates/updates a GitHub Release directly. `README.md` documents macOS and Windows as build-from-source only. There is no Apple Developer ID and no Windows code-signing certificate.

The pinned sherpa fork already ships `onnxruntime` download descriptors for `osx-arm64`, `osx-x86_64`, `osx-universal2`, `win-x64` and `win-arm64`, all at ONNX Runtime 1.28.2. The `sherpa-onnx` Rust crate uses the `shared` feature, and `murlyka` already has macOS (`objc2-app-kit`) and Windows (`windows-sys`) code paths.

## Goals / Non-Goals

**Goals:**
- Publish Linux x86_64, macOS arm64, macOS x86_64 and Windows x86_64 archives from one `v*` tag.
- Make macOS a real `.app` bundle so Microphone/Accessibility/Input Monitoring attach to Мурлыка when launched by Shortcuts via `open -na Murlyka.app`.
- Keep all builds on native GitHub-hosted runners and one publishing step with one checksum file.
- Document plainly that macOS/Windows builds are ad-hoc/unsigned.

**Non-Goals:**
- Apple Developer ID, notarization, hardened runtime, Windows Authenticode or an installer (MSI/NSIS).
- Universal (fat) macOS binary, Linux arm64, Windows arm64.
- Homebrew cask/tap, Sparkle auto-update, DMG creation.
- Runtime code changes or GUI smoke tests inside CI.

## Decisions

### Runner matrix and targets

| Job | Runner | Target | Archive |
| --- | --- | --- | --- |
| `linux-x86_64` | `ubuntu-24.04` | `x86_64-unknown-linux-gnu` | `murlyka-x86_64-unknown-linux-gnu.tar.gz` |
| `macos-aarch64` | `macos-15` | `aarch64-apple-darwin` | `murlyka-aarch64-apple-darwin.zip` |
| `macos-x86_64` | `macos-15-intel` | `x86_64-apple-darwin` | `murlyka-x86_64-apple-darwin.zip` |
| `windows-x86_64` | `windows-2025` | `x86_64-pc-windows-msvc` | `murlyka-x86_64-pc-windows-msvc.zip` |

Rationale: native runners avoid cross-compiling the heavy C++ sherpa build and GPUI's Metal shaders. `macos-15` and `macos-15-intel` keep both Mac jobs on the same macOS major. `macos-15-intel` is the last GitHub-hosted Intel macOS image (GitHub documents it until August 2027, retirement November 2027); when it disappears, the Intel slice can move to a cross-compiled `x86_64-apple-darwin` build or a universal `arm64;x86_64` build from the arm64 runner. Alternatives rejected: universal build on day one (harder to validate, not needed for first release); `macos-26` (newer base, no benefit for the app).

`windows-2025` runners default to Visual Studio 2026 since June 2026, so the Windows job lets CMake pick the installed Visual Studio generator (`cmake -A x64`) instead of hard-coding `-G "Visual Studio 17 2022"`.

### macOS bundle and signing

- Staging layout: `Murlyka.app/Contents/MacOS/murlyka`, sherpa dylibs and `libonnxruntime.dylib` in `Contents/MacOS/` beside the binary (matching the existing `@loader_path` rpath), `Contents/Info.plist`, and `LICENSE`, `THIRD_PARTY.md`, `README.md`, `LICENSES/` in `Contents/Resources/`.
- `Info.plist`: stable `CFBundleIdentifier` (`com.akagelo.murlyka`), `CFBundleExecutable=murlyka`, `CFBundlePackageType=APPL`, `CFBundleName=Murlyka`, `CFBundleDisplayName=Мурлыка`, version from `cargo` metadata, `LSMinimumSystemVersion=12.0`, `LSUIElement=true` (no Dock icon, window overlays), `NSMicrophoneUsageDescription` in Russian. No special entitlements: the app is not sandboxed.
- Build: CMake flags as Linux but with `-DCMAKE_BUILD_RPATH='@loader_path'`; `RUSTFLAGS='-C link-arg=-Wl,-rpath,@loader_path'`. Dylibs are copied into the bundle before signing.
- Ad-hoc signing: `codesign --force --sign -` on each Mach-O in `Contents/MacOS` first, then on the bundle; verify with `codesign --verify --deep --strict`. `--deep` is avoided for signing (Apple discourages it) but acceptable for verification.
- Archive via `ditto -c -k --sequesterRsrc --keepParent Murlyka.app ...zip` to preserve bundle metadata.
- `.app` over a bare binary: TCC attributes audio/keyboard permissions to the responsible bundle, and Shortcuts' «Open App»/`open -na` gives Мурлыка a stable identity. A bare binary launched by a shell script inherits Shortcuts/Terminal as the responsible process. `.zip` over `.dmg`: no extra `hdiutil`/signing step and works for future Homebrew cask; users unzip and move to `/Applications` or `~/Applications`.
- Ad-hoc signatures change with each build, so macOS may re-prompt for Microphone/Accessibility/Input Monitoring after an update; this is documented rather than worked around.

### Windows archive

- CMake with the pinned fork's `onnxruntime-win-x64` descriptor in `Release`; copy `sherpa-onnx-c-api.dll`, `onnxruntime.dll` and `murlyka.exe` into one staging directory. Windows resolves DLLs from the executable directory, so no rpath/`PATH` change is needed at runtime.
- Package with a PowerShell script using `Compress-Archive` (native on runners; avoids relying on `zip` in Git Bash). Include `LICENSE`, `THIRD_PARTY.md`, `README.md`, `LICENSES/`.
- Portable ZIP only: an unsigned installer would add UAC/NSIS complexity without removing SmartScreen warnings.
- Windows ARM64 is skipped; Windows on ARM runs the x64 build under emulation, and the sherpa/GPUI Windows ARM64 paths lack live verification.

### Workflow structure and publishing

- One workflow with a `build` matrix (or four explicit jobs) that uploads `dist/` with `actions/upload-artifact@v4`, and a `publish` job with `needs:` all four build jobs.
- Build jobs share a cache key including runner OS and target (`sherpa-capi-<os>-<arch>-ec02f3b`); macOS arm64 runners have 3 CPUs/7 GB, so CMake builds with `-j2` there.
- `publish` downloads all artifacts into `dist/`, assembles one `SHA256SUMS` over every archive and `scripts/install-linux.sh` (the Linux installer greps its own archive line, so extra entries are harmless), and creates or updates the release with `gh release view … || gh release create …` plus `--clobber` uploads. This removes the concurrent `gh release create` race between jobs and keeps `SHA256SUMS` single-file as README promises.
- Add `workflow_dispatch` that runs the build matrix without publishing (`if: startsWith(github.ref, 'refs/tags/v')` on `publish`), so packaging can be tested on a branch before a tag.
- Job timeout 90 minutes for macOS/Windows C++ builds; verify `--version` in each job after packaging (with `DYLD_LIBRARY_PATH` unset on macOS).

### README

Update the install section for macOS and Windows archives, keep build-from-source as fallback, explain macOS Gatekeeper (`xattr -dr com.apple.quarantine` or Privacy & Security → Open Anyway), Shortcuts launching `open -na Murlyka.app`, TCC re-grant after ad-hoc updates, and Windows SmartScreen («More info» → «Run anyway» / Unblock). Add a tested-platforms note reflecting actual verification (Linux live, macOS live once smoke-tested; Windows only CI `--version`).

## Risks / Trade-offs

- [Ad-hoc macOS signature resets TCC permissions on each update] → Document the re-grant; revisit Developer ID ($99/year) if it becomes annoying.
- [`macos-15-intel` runner retired in 2027] → Intel job is isolated; later replace with cross-compiled `x86_64-apple-darwin` or universal build from `macos-15`/`macos-26`.
- [Windows CMake generator/Visual Studio 2026 drift or missing DLLs] → Let CMake choose the default generator, copy DLLs before `--version`, and verify in the job that all three DLL/exe files exist; dry-run via `workflow_dispatch`.
- [macOS arm64 7 GB runner OOM on sherpa-onnx C++] → `-j2`, cache `sherpa-build`, 90-minute timeout.
- [No live Windows/macOS GUI verification in CI] → CI checks `--version` and bundle structure; owner smoke-tests macOS via SSH/GUI, Windows remains compile/`--version` only until a machine is available.
- [Unsigned artifacts trip Gatekeeper/SmartScreen] → README steps; no silent `xattr` stripping in an installer.

## Migration Plan

No stored data or config changes. After merge, pushing the next `v*` tag publishes the new assets alongside Linux; rerunning the workflow replaces assets in place. Rollback is reverting the workflow/scripts/README change; old Linux release artifacts remain valid.
