# Proposal

## Why

The app is functionally complete, but the public repository still has no README, no license, no third-party credits and no release pipeline: a new user cannot install it without building from scratch and configuring the sherpa fork, cannot see what the window looks like, and there is no installable binary. The owner chose MITNC-1.1 (source-available, not OSI) and asked for a Russian README with visuals and a thank-you to Sber and the GigaAM team, plus simple binary releases.

## What Changes

- Add `LICENSE` with the official MITNC-1.1 text (copyright Oleg Vyukov), point Cargo metadata to `license-file` instead of an SPDX `license`, and document that MITNC-1.1 is source-available, not OSI open source.
- Add `THIRD_PARTY.md` and `LICENSES/` (Apache-2.0, MIT) with credits: a thank-you to Sber and the GigaAM team, `ai-babai/sherpa-onnx` fork and upstream, GPUI/Zed, and key dependencies.
- Add a Russian `README.md`: what Мурлыка is, screenshots of the real window, the interactive mockup file (`docs/mockup.html`), first-run model download, install via the release script, build from source, OS hotkey setup (i3/GNOME/KDE, Windows PowerToys, macOS Shortcuts), keys, privacy, limitations, permissions, manual checklist, license and credits.
- Add `docs/mockup.html` (agreed interactive mockup with theme switcher) and real screenshots under `docs/screenshots/`, embedded in README.
- Add `scripts/package-linux.sh` (stages binary, `libsherpa-onnx-c-api.so`, `libonnxruntime.so`, docs, tarball and `SHA256SUMS`) and `scripts/install-linux.sh` (downloads latest release, verifies SHA256, installs to `~/.local/lib/murlyka` with a `~/.local/bin/murlyka` symlink).
- Add `.github/workflows/release.yml`: on `v*` tags build the pinned sherpa fork (`ec02f3b084646ae816bf336cc45f5c224bf5ab17`, target `sherpa-onnx-c-api`), build the release binary with `--features sherpa` and `$ORIGIN` rpath, package it and publish a GitHub Release with the tarball, checksums and install script.
- Add a `release` capability spec. Windows/macOS release binaries stay documented as build-from-source for now; Linux x86_64 is the shipped binary (covers the owner's machine and AUR plans).

## Capabilities

### New Capabilities
- `release`: repository license and third-party credits, Russian user documentation with visuals, Linux binary release workflow and install script.

### Modified Capabilities
None.

## Impact

- New files: `LICENSE`, `LICENSES/*`, `THIRD_PARTY.md`, `README.md`, `docs/mockup.html`, `docs/screenshots/*`, `scripts/{package-linux,install-linux}.sh`, `.github/workflows/release.yml`.
- `Cargo.toml` / crate manifests: `license-file` metadata (no runtime dependency changes).
- Binary release pipeline adds a release workflow; CI workflow unchanged.
