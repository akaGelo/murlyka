# Proposal

## Why

Сейчас `Murlyka.app` подписан ad-hoc без явного designated requirement: macOS привязывает TCC-разрешения (Микрофон, Универсальный доступ, Мониторинг ввода) к `cdhash` конкретной сборки, поэтому после каждого обновления их приходится выдавать заново. Домен `akagelo.com` у владельца не заведён, поэтому bundle id `com.akagelo.murlyka` заменяется на GitHub-based `com.github.akagelo.murlyka`. Оба исправления не требуют платного Apple Developer ID.

## What Changes

- `CFBundleIdentifier` в `scripts/package-macos.sh` и документации меняется на `com.github.akagelo.murlyka`.
- `scripts/package-macos.sh` подписывает main-бинарник и бандл ad-hoc с явным designated requirement `identifier "com.github.akagelo.murlyka"` (вместо cdhash-only), чтобы TCC-разрешения переживали пересборки и обновления.
- `verify_app` проверяет `codesign -d -r-`: требование должно быть `designated => identifier "com.github.akagelo.murlyka"`.
- README и `docs/macos.md`/`docs/macos-setup.txt` описывают постоянную идентичность и разовую перевыдачу разрешений после перехода со старых сборок.

## Capabilities

### New Capabilities

Нет.

### Modified Capabilities

- `release`: macOS-бандл получает bundle id `com.github.akagelo.murlyka` и ad-hoc подпись с identifier-based designated requirement; документация отражает сохранение TCC-разрешений между обновлениями.

## Impact

- `scripts/package-macos.sh`: `Info.plist`, подпись, проверка designated requirement.
- `README.md`, `docs/macos.md`, `docs/macos-setup.txt`.
- `openspec/specs/release/spec.md`.
