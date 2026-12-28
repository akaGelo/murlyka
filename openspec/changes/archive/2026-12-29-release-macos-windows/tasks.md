# Tasks

## 1. macOS bundle packaging

- [x] 1.1 Add `scripts/package-macos.sh`: stage `Murlyka.app/Contents/MacOS` with `murlyka`, `libsherpa-onnx-c-api.dylib` and `libonnxruntime.dylib`, generate `Info.plist` (stable `CFBundleIdentifier`, `NSMicrophoneUsageDescription`, `LSUIElement`, version), copy `LICENSE`, `THIRD_PARTY.md`, `README.md` and `LICENSES/` into `Contents/Resources`, ad-hoc sign dylibs then the bundle, verify with `codesign --verify --deep --strict`, `otool -L` for `@loader_path` rpaths and `--version` with `DYLD_LIBRARY_PATH` unset, and create the zip with `ditto`; verify `sh -n scripts/package-macos.sh` and that the script fails on missing dylibs or binary.

## 2. Windows archive packaging

- [x] 2.1 Add `scripts/package-windows.ps1`: stage `murlyka.exe`, `sherpa-onnx-c-api.dll`, `onnxruntime.dll`, `LICENSE`, `THIRD_PARTY.md`, `README.md` and `LICENSES/`, check `murlyka.exe --version` with the DLLs beside it, and create `murlyka-x86_64-pc-windows-msvc.zip` with `Compress-Archive`; verify the PowerShell parser accepts the script and that missing required files fail the script.

## 3. Release workflow

- [x] 3.1 Refactor `.github/workflows/release.yml` into separate build jobs: existing `linux-x86_64` on `ubuntu-24.04` (unchanged artifact name and Linux packaging), `macos-aarch64` on `macos-15`, `macos-x86_64` on `macos-15-intel`, `windows-x86_64` on `windows-2025`; each checks out the pinned sherpa fork commit, caches `sherpa-build` per OS/arch, builds `sherpa-onnx-c-api` with OS-specific CMake flags (macOS `CMAKE_BUILD_RPATH=@loader_path`, Windows default Visual Studio `-A x64` in `Release`), copies `libonnxruntime` next to the C API library, builds with `--release --locked --features sherpa` and the right `RUSTFLAGS`, packages with the matching script, and uploads artifacts with `actions/upload-artifact@v4`; verify the workflow file parses and the Linux job keeps producing the same tarball name.
- [x] 3.2 Add a tag-only `publish` job that `needs` all four build jobs, downloads artifacts into `dist/`, builds one sorted `SHA256SUMS` covering every archive and `scripts/install-linux.sh`, and creates or updates the GitHub Release with `--clobber`; add `workflow_dispatch` for build-only dry runs and verify the publish job is skipped when `github.ref` is not a `v*` tag.
- [x] 3.3 Verify the dry-run workflow on a branch with `workflow_dispatch`: all four build jobs succeed, macOS zip passes `codesign --verify --deep --strict`/`otool -L`/`--version`, Windows zip contains all three binaries and `--version` works, and no GitHub Release is created. **Done:** dry-run `52378677630` passed `linux-x86_64`, `macos-x86_64`, `windows-x86_64` with `publish` skipped; `macos-aarch64` passed in the earlier dry-run `52365524308` and its `Murlyka.app` was verified on the owner's Mac mini (`codesign --verify --deep --strict`, `otool` `@loader_path`, `--version` = `murlyka 0.2.0`), while reruns of the arm64 job in `52378677630` were cancelled by GitHub runner capacity before any steps ran.

## 4. README and user docs

- [x] 4.1 Update `README.md`: macOS and Windows release archives in the install section, unzip/move `Murlyka.app` to Applications, Gatekeeper `xattr -dr com.apple.quarantine` or Privacy & Security → Open Anyway, Shortcuts launching `open -na Murlyka.app`, TCC re-grant caveat for ad-hoc updates, Windows portable zip and SmartScreen «More info» → «Run anyway» / Unblock, no installer note; keep build-from-source instructions and verify every mentioned asset name matches the workflow outputs.
- [x] 4.2 Update the limitations/checklist and tested-platform notes in `README.md` to distinguish live-tested platforms from CI-only `--version` checks; verify the README has no leftover claim that macOS/Windows binaries are build-from-source only.

## 5. Gates

- [x] 5.1 Run `openspec validate --strict --all`, `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`; verify all pass without changes to Rust runtime code.

## Workflow follow-up

- Commit the change artifacts and implementation, open a PR, and merge after CI is green.
- Push the next `v*` tag and verify the published release assets, `SHA256SUMS`, and `install-linux.sh`.
- Archive the change and run `openspec validate --strict --all`.
