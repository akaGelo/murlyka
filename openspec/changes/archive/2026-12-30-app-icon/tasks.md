# Tasks

## 1. Icon artwork and rasters

- [x] 1.1 Create `crates/murlyka/assets/app-icon.svg` (1024×1024: accent `#6e8f5c` rounded square with the open-eyed cat-face layers from `cat-face-*.svg`, light palette, no shadow/arcs) and verify the SVG renders with the expected colors and proportions.
- [x] 1.2 Export `crates/murlyka/assets/app-icon-1024.png`, `app-icon-256.png` and `app-icon.ico` (16, 24, 32, 48, 64, 128, 256 px) and verify with `file` / `icotool -l` plus a 16/32/48 px visual preview that the face stays readable.

## 2. Linux X11 window icon

- [x] 2.1 Add workspace dependency `image = { version = "0.25.10", default-features = false, features = ["png"] }` and set `WindowOptions.icon` in `crates/murlyka/src/window.rs` from embedded `assets/app-icon-256.png`; add a unit test that the embedded PNG decodes to a 256×256 RGBA image and verify with `cargo test -p murlyka`.

## 3. Windows executable icon

- [x] 3.1 Add `crates/murlyka/build.rs` (gated by `CARGO_CFG_TARGET_OS=windows`) using workspace `winresource` in `[build-dependencies]` to embed `assets/app-icon.ico` as icon resource ID 1; verify `cargo check --all-targets` on Linux, `icotool -l` lists 16–256 px entries, and the build script compiles on the host.

## 4. macOS bundle icon

- [x] 4.1 Update `scripts/package-macos.sh`: require `sips` and `iconutil`, build `AppIcon.iconset` from `assets/app-icon-1024.png`, generate `Contents/Resources/AppIcon.icns`, add `CFBundleIconFile=AppIcon` to `Info.plist`, and verify both in `verify_app`; verify with `sh -n scripts/package-macos.sh` and a grep check of the plist key and icon checks.
- [x] 4.2 Update the macOS section of `README.md` to state that `Murlyka.app` has the cat-face icon in Finder/Applications while the Dock icon stays hidden (`LSUIElement`), and verify the text matches the packaging script behaviour.

## 5. Docs, gates and local install

- [x] 5.1 Mention the embedded Windows icon in the Windows section of `README.md` and verify `README.md` stays consistent with the release spec.
- [x] 5.2 Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` and `openspec validate --strict --all` and verify all pass.
- [x] 5.3 Build the Linux release binary with `--features sherpa` and `-C link-arg=-Wl,-rpath,$ORIGIN`, install it over `~/.local/lib/murlyka/murlyka` (backing up the previous binary), and verify `~/.local/bin/murlyka --version` runs and `xprop` reports `_NET_WM_ICON` (when launched on X11).

## Workflow follow-up

- Archive this change after implementation is accepted.
- The next release dry-run verifies the macOS `AppIcon.icns` bundle and the Windows exe icon resource on GitHub runners.
