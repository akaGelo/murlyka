# Proposal

## Why

У приложения нет своей иконки: `Murlyka.app` собирается без `AppIcon.icns` и `CFBundleIconFile`, поэтому Finder и «Программы» показывают заглушку, а у `murlyka.exe` нет ресурса иконки — окно, панель задач и ярлык получают стандартную иконку Windows. На Linux окно на X11 тоже без иконки: `WindowOptions.icon` не заполняется. Мордочка «Слухача» на акцентном зелёном сделает Murlyka узнаваемой на всех трёх платформах.

## What Changes

- Мастер-иконка: мордочка «Слухача» (слои `cat-face-*.svg`, открытые глаза) на скруглённом квадрате `#6e8f5c`; из неё готовятся PNG, `.ico` и `.icns`.
- macOS: `package-macos.sh` собирает `AppIcon.icns` из PNG, кладёт в `Contents/Resources`, `Info.plist` получает `CFBundleIconFile=AppIcon`; `LSUIElement` остаётся, Dock по-прежнему скрыт.
- Windows: `build.rs` для цели Windows встраивает `app-icon.ico` ресурсом иконки с ID 1, который читает GPUI.
- Linux: `WindowOptions.icon` получает встроенный PNG — иконка окна на X11/XWayland.
- README и спеки `release` и `window` отражают иконку.

## Capabilities

### New Capabilities

Нет.

### Modified Capabilities

- `release`: macOS release bundle несёт `AppIcon.icns` и `CFBundleIconFile`, Windows exe несёт встроенный ресурс иконки.
- `window`: X11-окно задаёт иконку через `WindowOptions.icon`.

## Impact

- `crates/murlyka/assets/` — мастер-иконка и растры.
- `scripts/package-macos.sh` — сборка `.icns`, `Info.plist`, проверки бандла.
- `crates/murlyka/build.rs`, `crates/murlyka/Cargo.toml` — `winresource` (windows build-dependency), `image` для PNG.
- `crates/murlyka/src/window.rs` — `WindowOptions.icon`.
- `README.md`, `openspec/specs/release/spec.md`, `openspec/specs/window/spec.md`.
