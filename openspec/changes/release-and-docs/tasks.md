# Tasks

## 1. License, credits and README

- [x] 1.1 Add `LICENSE` with the official MITNC-1.1 text (from the-shop/mitnc tag v1.1, copyright Oleg Vyukov, SPDX LicenseRef-MITNC-1.1), set `license-file` in Cargo manifests/workspace metadata and verify `cargo metadata`; add `LICENSES/Apache-2.0.txt`, `LICENSES/MIT.txt` and `THIRD_PARTY.md` crediting Sber and the GigaAM team, `ai-babai/sherpa-onnx` fork/upstream, GPUI/Zed and key Rust dependencies.
- [x] 1.2 Add Russian `README.md` with visual block, sections (what it is, keys, install from release, first-run model download, build from source including sherpa fork, OS hotkeys for i3/GNOME/KDE/Windows/macOS, privacy, limitations/permissions, manual checklist, license, credits to Sber/GigaAM) and links to release assets/install script.
- [x] 1.3 Copy the agreed self-contained mockup to `docs/mockup.html` (verify no personal/internal references) and capture clean 408×468 real-window screenshots under Xvfb into `docs/screenshots/` (welcome, recording/listening, plus download or no-mic); embed them in README. Optional GIF/demo only if quick and clean.

## 2. Packaging, installer and release workflow

- [x] 2.1 Add `scripts/package-linux.sh` staging `dist/murlyka-x86_64-unknown-linux-gnu/` (binary, `libsherpa-onnx-c-api.so`, `libonnxruntime.so`, `LICENSE`, `THIRD_PARTY.md`, `LICENSES/`, `README.md`), verifying standalone `--version` with rpath `$ORIGIN`, creating `.tar.gz` and `SHA256SUMS`.
- [x] 2.2 Add `scripts/install-linux.sh` downloading the latest release tarball and `SHA256SUMS`, checking SHA256, installing into `${MURLYKA_INSTALL_PREFIX:-$HOME/.local}/lib/murlyka` with a `bin/murlyka` symlink and printing `--version`; support a local mirror/base URL override for testing.
- [x] 2.3 Add `.github/workflows/release.yml` on `v*` tags: build pinned sherpa fork (`sherpa-onnx-c-api` target), build `--release --locked --features sherpa` with `$ORIGIN` rpath, run the package script, publish tarball, SHA256SUMS and install script via `gh release create/upload` with `contents: write`.
- [x] 2.4 Verify locally: build release with sherpa (`SHERPA_ONNX_LIB_DIR` from the local fork build), package, unpack into a clean dir and run `./murlyka --version` without `LD_LIBRARY_PATH`; test install script against a local release mirror; run gates (`cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `openspec validate --strict --all`).

## 3. Coordinator

- [ ] 3.1 PR CI green (check matrix, openspec, deny), squash-merge, archive the change.
- [ ] 3.2 Push tag `v0.1.0`, watch the release workflow, verify the published assets and test the published install script; report status and then discuss cleanup + AUR.
