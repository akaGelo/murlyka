# Design

## Context

Сейчас у Murlyka нет иконки приложения. Окно рисует мордочку «Слухача» из 20 отдельных SVG-слоёв (`crates/murlyka/assets/cat-face-*.svg`, viewBox `0 0 160 118`), которые тонируются темой и встраиваются через `assets.rs`; собранной иконки и растров в репозитории нет. `scripts/package-macos.sh` создаёт `Murlyka.app` без `AppIcon.icns` и без `CFBundleIconFile`. Windows-архив содержит `murlyka.exe` без ресурса иконки.

GPUI 0.3.0 даёт три разных механизма: `WindowOptions.icon` (`Arc<image::RgbaImage>`) работает только на X11; на Windows платформа берёт `HICON` из ресурса exe с ID 1 (`LoadImageW(module, 1, IMAGE_ICON)`) и ставит его классу окна; на macOS иконку приложения задаёт только бандл (`Info.plist` + `.icns`). В дереве уже есть `image 0.25.10` (через gpui), а `sips` и `iconutil` есть на macOS-раннерах.

## Goals / Non-Goals

**Goals:**
- Одна мастер-иконка «Слухача» и её растры для macOS, Windows и X11.
- Детерминированная сборка без новых инструментов на CI-раннерах.
- Проверки иконки в `package-macos.sh` и юнит-тест встроенного PNG.

**Non-Goals:**
- Значок в Dock на macOS (`LSUIElement` остаётся, Dock скрыт).
- `.desktop`, hicolor-иконки и установщик для Linux.
- Тёмный/тинтованный вариант иконки, анимация, подпись macOS/Windows.

## Decisions

- **Рисунок**: `crates/murlyka/assets/app-icon.svg` 1024×1024 — скруглённый квадрат `#6e8f5c` (акцент «Тихого сада») с мордочкой «Слухача» из слоёв `cat-face-*` (светлая палитра: fill `#f3ead6`, line `#68795e`, ear `#e7c6b2`, surface `#fffaf0`), открытые глаза; без тени и дуг звука. Мастер — источник для растров, в бинарь не встраивается.
- **Коммитим готовые растры** (`app-icon-1024.png`, `app-icon-256.png`, `app-icon.ico` 16–256 px), а не генерируем в CI: на Linux-раннере нет SVG-растеризатора, а добавление ImageMagick/rsvg в workflow лишнее. `.icns` собирается в `package-macos.sh` из `app-icon-1024.png` через `sips` + `iconutil` (обе утилиты есть в macOS); альтернатива — коммитить `.icns`, но на Linux его нечем корректно собрать без лишних инструментов.
- **Windows**: `crates/murlyka/build.rs` проверяет `CARGO_CFG_TARGET_OS=windows` (работает и при кросс-сборке, в отличие от `cfg(windows)` хоста) и с `winresource` встраивает `set_icon("assets/app-icon.ico")` ресурсом ID 1; `winresource` — обычная `[build-dependencies]` через workspace. Альтернатива — ручной `.rc` и `rc.exe`, но `winresource` стандартный и работает на windows-2025 раннере.
- **Linux**: в `window.rs` `WindowOptions.icon` из `include_bytes!("../assets/app-icon-256.png")`, декодирование через `image = { version = "0.25.10", default-features = false, features = ["png"] }` (та же версия уже в `Cargo.lock`, дубля нет). Ошибка декодирования встроенного PNG → `None`, но тест проверяет, что PNG декодируется в 256×256 RGBA. Wayland GPUI иконку окна не поддерживает — параметр только для X11/XWayland.
- **macOS**: `package-macos.sh` создаёт `AppIcon.iconset` через `sips` (16–512 @1x/@2x), собирает `AppIcon.icns` через `iconutil -c icns`, кладёт в `Contents/Resources`, добавляет `CFBundleIconFile=AppIcon` в `Info.plist`; `verify_app` проверяет наличие файла и ключа.

## Risks / Trade-offs

- **Мелкие детали мордочки пропадают на 16 px** → проверить превью в 16/32/48 px; при необходимости утолщить контур в мастере, не меняя слои в окне.
- **macOS 26 может применять системную маску к .icns** → иконка нарисована скруглённым квадратом с полями, как требуют старые и новые macOS; проверить на живом Mac при следующем релизе.
- **`winresource` собирается как build-зависимость на всех ОС** → проверка `CARGO_CFG_TARGET_OS` не даёт ему запускаться вне Windows, версия закреплена; лицензии проверит `cargo deny check` в CI.
- **`Finder` кеширует старую иконку** → после переустановки `.app` проверить в «Программах»/Finder; при необходимости `touch`/перезапуск Finder.
