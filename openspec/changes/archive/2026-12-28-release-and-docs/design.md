# Design

## Context

See `proposal.md` — Why. The repository is public (`akaGelo/murlyka`), `Cargo.toml` has `publish = false`, and the only working recognizer build uses the `ai-babai/sherpa-onnx` fork at `feature/gigaam-v4-streaming` commit `ec02f3b084646ae816bf336cc45f5c224bf5ab17` (root CMake, `BUILD_SHARED_LIBS=ON`, `SHERPA_ONNX_ENABLE_GPU=OFF`, C API on). The spike build produced `libsherpa-onnx-c-api.so` (RUNPATH `$ORIGIN:...`) depending on `libonnxruntime.so`; the Rust binary links only `libsherpa-onnx-c-api.so`. The agreed interactive mockup is a single self-contained HTML file with light/dark themes and state controls; previous Xvfb smoke captures show real windows can be screenshotted on a headless display. The owner chose MITNC-1.1 and asked for Russian docs, screenshots/mockup, gratitude to Sber/GigaAM and simple installs; cleanup and AUR are discussed after this change.

## Goals / Non-Goals

**Goals:**
- MITNC-1.1 `LICENSE` (official v1.1 text, copyright Oleg Vyukov), `license-file` in Cargo metadata, third-party notices and explicit thanks to Sber and the GigaAM team.
- Russian README with real window screenshots, the interactive mockup, install, build, hotkeys per OS, usage, privacy, limitations, permissions, checklist, license and credits.
- Reproducible Linux x86_64 GitHub Release on `v*` tags and a checksum-verified one-command Linux installer.
- Verify locally: release build + package with bundled libs runs standalone (`--version`), installer layout works, workflow syntax is committed and exercised by a tag.

**Non-Goals:**
- Windows/macOS binary release jobs (their sherpa fork libraries are not built/tested yet; README documents build from source and limitations).
- Auto-update, packages beyond GitHub Releases (AUR is discussed separately after this change).
- Bundling the 259 MB model in the archive (first run downloads and verifies it as before).
- Live speech demo video (screenshots + interactive mockup are the README visuals; a GIF/video can be added later).

## Decisions

### License and credits
- `LICENSE` is the official MITNC-1.1 text from `the-shop/mitnc` tag `v1.1` with `Copyright (c) 2026 Oleg Vyukov`; keep the SPDX line `LicenseRef-MITNC-1.1` and all sections intact. README explains source-available / not OSI open source and that dependencies keep their own licenses.
- `Cargo.toml` `[workspace.package]` sets `license-file = "LICENSE"` and removes any SPDX `license` field (verify `cargo metadata` shows the path for both crates; if workspace inheritance resolves relative to crate roots, use `../../LICENSE` or per-crate values).
- `LICENSES/Apache-2.0.txt` and `LICENSES/MIT.txt` with standard texts; `THIRD_PARTY.md` lists: GigaAM-v4 model (© Sber / SaluteDevices, MIT; explicit thanks to Sber and the GigaAM team), `ai-babai/sherpa-onnx` fork (Apache-2.0, pinned commit) and upstream k2-fsa/sherpa-onnx, GPUI / Zed (Apache-2.0), `arboard`/`enigo`/`gpui` and other Rust crates as listed by `Cargo.lock` (their licenses remain in effect), and the GigaAM ONNX conversion `ai-babai/gigaam-onnx`.

### README and visuals
- `README.md` in Russian, with visual block near the top: `docs/screenshots/welcome.png` (real welcome screen), `docs/screenshots/recording.png` (real record view, listening/wave), `docs/screenshots/no-mic.png` or download screen, each captured as a 408×468 window crop under Xvfb from the actual binary (no personal data, clean isolated config/model), and a link/open instruction for `docs/mockup.html` (copy of the agreed self-contained mockup with theme switch and states; verify no personal/internal references).
- Sections: что это; как выглядит; возможности/клавиши; установка из релиза (`curl …/scripts/install-linux.sh | sh` and manual tarball); первый запуск/модель (259 МБ, 13 файлов, SHA256, каталоги `~/.cache/murlyka`, `MURLYKA_MODEL_BASE_URL`); сборка из исходников (Rust 1.100.1, Linux packages, fork sherpa cmake + `SHERPA_ONNX_LIB_DIR`, `--features sherpa`; без feature UI работает без распознавания); настройка OS-хоткея (i3 `bindsym`, GNOME/KDE custom shortcut, Windows PowerToys, macOS Shortcuts) с примером `~/.local/bin/murlyka`; приватность; ограничения (X11/XWayland, терминалы Ctrl+Shift+V, macOS Accessibility/Input Monitoring + Mic, Windows UIPI, X11 clipboard без менеджера, системные шрифты); ручной чек-лист; лицензия; благодарности.
- Optional `docs/screenshots/` dark theme: only if genuinely capturable; otherwise the mockup shows dark theme and is labelled as mockup.

### Packaging and installer (`scripts/`)
- `package-linux.sh`: inputs `target/release/murlyka`, `SHERPA_ONNX_LIB_DIR` (or arg), repo docs; stage `dist/murlyka-x86_64-unknown-linux-gnu/` with `murlyka`, `libsherpa-onnx-c-api.so`, `libonnxruntime.so`, `LICENSE`, `THIRD_PARTY.md`, `LICENSES/`, `README.md`; verify `readelf -d`/run `"$stage/murlyka" --version` with libs next to it; create `dist/murlyka-x86_64-unknown-linux-gnu.tar.gz` and `dist/SHA256SUMS` (`sha256sum` format). No patchelf dependency: binary is built with `RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN"` so `$ORIGIN` finds libs in the same directory; the sherpa C API library already uses `$ORIGIN` in its runpath for `libonnxruntime.so` (verify; if a fresh fork build lacks `$ORIGIN`, pass `-DCMAKE_BUILD_RPATH=$ORIGIN`/`-DCMAKE_INSTALL_RPATH=$ORIGIN` or ensure `onnxruntime` is resolved from the same dir).
- `install-linux.sh`: POSIX sh, `set -eu`, downloads `https://github.com/akaGelo/murlyka/releases/latest/download/murlyka-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS` with curl, verifies the matching line with `sha256sum -c`, extracts into `$MURLYKA_INSTALL_PREFIX` (default `$HOME/.local`): `lib/murlyka/{murlyka,*.so,LICENSE,THIRD_PARTY.md,LICENSES,README.md}` and symlink `bin/murlyka -> ../lib/murlyka/murlyka`, prints version; fails cleanly on wrong arch/checksum.

### Release workflow (`.github/workflows/release.yml`)
- Trigger `push.tags: ["v*"]`, `permissions: contents: write`.
- One `linux-x86_64` job on `ubuntu-latest`: checkout; apt install `pkg-config libasound2-dev libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev cmake build-essential`; Rust 1.100.1 toolchain; clone `https://github.com/ai-babai/sherpa-onnx.git`, checkout pinned `ec02f3b084646ae816bf336cc45f5c224bf5ab17`; cmake configure with release/shared/C-API options mirroring the spike (`-DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_C_API=ON -DSHERPA_ONNX_ENABLE_PYTHON=OFF -DSHERPA_ONNX_ENABLE_TESTS=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_GPU=OFF -DSHERPA_ONNX_ENABLE_TTS=ON -DSHERPA_ONNX_ENABLE_SPEAKER_DIARIZATION=ON`, `-DCMAKE_BUILD_RPATH=$ORIGIN`) and `cmake --build … --target sherpa-onnx-c-api -j"$(nproc)"`; optionally cache the build dir under a key with the commit hash.
- Build: `SHERPA_ONNX_LIB_DIR=<build>/lib RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN" cargo build --release --locked --features sherpa`; run `scripts/package-linux.sh`; upload `dist/murlyka-x86_64-unknown-linux-gnu.tar.gz`, `dist/SHA256SUMS`, `scripts/install-linux.sh` with `gh release create "$GITHUB_REF_NAME" … --generate-notes` (or `gh release upload --clobber` if the release exists) using `GH_TOKEN: ${{ github.token }}`.
- Verify locally before pushing the tag: build release with existing spike libs and rpath, run package script, unpack tarball in a clean temp dir, run `./murlyka --version` without `LD_LIBRARY_PATH`, verify `ldd` resolves sherpa/onnxruntime from the same directory; test install script against a local `file://`/local HTTP mirror or a fake release directory; validate workflow YAML syntax (e.g. parse with Ruby/Python yaml if available, or inspect). The actual workflow is exercised when the coordinator pushes tag `v0.1.0` after merge.

## Risks / Trade-offs

- [Release workflow builds the sherpa fork from source] → Pin the commit, mirror spike CMake flags, cache if slow; verify target `sherpa-onnx-c-api` locally against the fork source if feasible; if the target-only build misses symbols, drop `SHERPA_ONNX_ENABLE_BINARY=OFF` or build all.
- [Binary rpath / libonnxruntime lookup] → Verify `$ORIGIN` on both the murlyka binary and `libsherpa-onnx-c-api.so`; otherwise use `-DCMAKE_BUILD_RPATH=\$ORIGIN` or apt-install `patchelf` in the release job only.
- [Screenshots may expose personal desktop content] → Capture only the 408×468 murlyka window under a clean Xvfb display with isolated config/model; never capture the live display :0.
- [MITNC-1.1 is not OSI open source] → README and THIRD_PARTY state this plainly; repository license file is authoritative; third-party licenses are kept in `LICENSES/`.
- [Windows/macOS lack binary releases for now] → README explains build-from-source and current runtime caveats; release notes mark Linux x86_64 as the available asset.

## Open Questions

None blocking. Deferred: Windows/macOS release builds, live demo video, AUR packaging/cleanup (next discussion).
