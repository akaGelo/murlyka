# Design

## Context

`scripts/package-macos.sh` собирает `Murlyka.app` и подписывает его ad-hoc
(`codesign --force --sign -`) с bundle id `com.akagelo.murlyka`. У ad-hoc
подписи без явного требования designated requirement (DR) вычисляется как
`cdhash H"..."`, а macOS TCC хранит в записи о разрешении `csreq` — требование,
которому должен соответствовать процесс. Каждая пересборка меняет cdhash, и
сохранённые разрешения Микрофон/Универсальный доступ/Мониторинг ввода
перестают действовать. Домен `akagelo.com` у владельца отсутствует, поэтому
bundle id тоже нужно сменить на `com.github.akagelo.murlyka`.

## Goals / Non-Goals

**Goals:**
- Стабильная идентичность приложения между обновлениями без Apple Developer ID.
- Bundle id на основе личного GitHub владельца.
- Автоматическая проверка DR при упаковке.

**Non-Goals:**
- Нотаризация и снятие ограничений Gatekeeper (остаётся ad-hoc, `xattr`).
- Self-signed сертификат в keychain и его раздача/хранение в CI.
- Миграция TCC-записей старых сборок (macOS не позволяет; будет разовая
  перевыдача).

## Decisions

- **Bundle id** — `com.github.akagelo.murlyka`: владелец не владеет доменом,
  а `github.com/akagelo` есть. Меняется в `Info.plist`, `check_plist_value`,
  README и `docs/macos*.{md,txt}`; в архивных change-документах старый id не
  трогаем.
- **DR pin** — при подписи main-бинарника и бандла передаём
  `--identifier com.github.akagelo.murlyka` и
  `--requirements '=designated => identifier "com.github.akagelo.murlyka"'`.
  Требование по идентификатору не зависит от содержимого бинаря, поэтому TCC
  видит одну и ту же идентичность после пересборок. Dylibs остаются с обычной
  ad-hoc подписью — TCC их не проверяет.
- **Проверка** — `verify_app` запускает `codesign -d -r- "$app"` и требует
  строку `designated => identifier "com.github.akagelo.murlyka"`; cdhash-only
  требование валит упаковку.
- **Разовая перевыдача** — старые записи TCC привязаны к прежнему bundle id и
  cdhash, поэтому после перехода на новую сборку разрешения нужно выдать один
  раз заново, удалив старую запись `Murlyka`; дальше обновления их сохраняют.
  Кэш модели (`~/Library/Caches/murlyka`) и конфиг
  (`~/Library/Application Support/murlyka`) от bundle id не зависят — данные
  не теряются.
- **Компромисс безопасности** — DR без сертификата: любой бинарь с тем же
  `com.github.akagelo.murlyka` удовлетворит TCC-запись. Для открытой
  не-песочной утилиты без Developer ID это приемлемо; строгий вариант —
  self-signed Code Signing сертификат, но его надо хранить и он не доверен у
  пользователей.

## Risks / Trade-offs

- **Синтаксис `--requirements` и поведение TCC нужно подтвердить на macOS** →
  `verify_app` проверяет DR в dry-run; до релиза прогнать `package-macos.sh` на
  Mac mini или в macOS-джобе.
- **TCC может держать старую запись и игнорировать новую** → в инструкции
  удалять старую запись `Murlyka` и добавлять приложение заново.
- **Смена bundle id меняет идентичность для TCC** → неизбежная разовая
  перевыдача; данные модели/конфига не затрагиваются.
