# Мурлыка

Локальная диктовка на русском и английском для Linux, Windows и macOS: одна
нативная бинарная программа, которую запускает хоткей операционной системы.
Мурлыка слушает микрофон, показывает живой черновик в окне 408×468 и по
Enter вставляет готовый текст в окно, которое было в фокусе до запуска,
после чего завершает работу. Без настроек, трея, истории и облака.

<p align="center">
  <img src="docs/screenshots/welcome.png" width="230" alt="Знакомство">
  <img src="docs/screenshots/recording.png" width="230" alt="Запись: слушаю">
  <img src="docs/screenshots/download.png" width="230" alt="Загрузка модели">
  <img src="docs/screenshots/no-mic.png" width="230" alt="Не слышу микрофон">
</p>

Это настоящие кадры окна Мурлыки (408×468). Светлая тема «Тихий сад» и тёмная
«Тёплый вечер» выбираются по системной теме оформления.

Интерактивный макет со всеми состояниями окна и переключателем тёмной/светлой
темы: [`docs/mockup.html`](docs/mockup.html) — откройте файл в браузере. Это
макет для знакомства с интерфейсом, а не само приложение.

## Что это

- **Один бинарник, один запуск — одна диктовка.** Хоткей в ОС запускает
  `murlyka`; после вставки текста или отмены процесс завершается. Ни трея, ни
  фонового демона, ни глобальных перехватов клавиатуры.
- **Распознавание полностью локальное** на CPU: GigaAM-v4 ONNX
  `rnnt-streaming-640ms` (INT8, блоки 640 мс, русский и английский в одном
  потоке, без переключения языка). Пунктуация, регистр и цифры — от модели.
- **Живой черновик** обновляется по мере речи; слова можно стирать, а что не
  выговорить — напечатать прямо в черновике, не останавливая микрофон.
  Распознавание продолжается, и новая речь подмешивается в черновик после
  короткой паузы в наборе.
- **Одна активная сессия на пользователя:** повторный запуск во время сессии
  молча завершается с кодом 0 и ничего не меняет.
- **Одно окно 408×468** без рамки и украшений, всегда поверх остальных.
- **Нет истории, словарей, LLM-обработки, облака, настроек, трея, автозапуска,
  автообновления и телеметрии.**

## Управление и клавиши

| Клавиши | Действие |
| --- | --- |
| Enter | завершить диктовку и вставить текст (если черновик не пуст) |
| Esc | отменить сессию без вставки; если открыт список микрофонов или выбор способа вставки — сначала закрыть его |
| Backspace | стереть последний напечатанный символ вместе с пробелами после него; когда напечатанного в конце нет — удалить последнее слово черновика вместе со знаками |
| Печатные символы | напечатать любой печатный символ в конец черновика: буквы и цифры в русской и английской раскладках, пробел — пробел, Shift работает |
| `.,!?;:` | дописать знак в конец непустого черновика |

Клавиши работают в английской и русской раскладках. Пробел печатает пробел и не
завершает диктовку; Enter — единственная клавиша завершения, а на пустом
черновике он не завершает сессию, а показывает подсказку «пока пусто — скажи
что-нибудь…» (пробел на пустом черновике игнорируется). Повторный тот же знак в
конце черновика игнорируется. Пока вы печатаете, микрофон и распознавание
продолжают работать, но новые куски речи не меняют черновик до короткой паузы
в наборе; Enter применяет окончательный текст целиком. Удалённые и стёртые
фрагменты не возвращаются при следующих обновлениях черновика.

Чип микрофона в нижней части окна открывает список устройств «откуда слушать?»
с системными именами, отметками устройства по умолчанию и выбранного
микрофона. Выбор сохраняется в `config.toml`. В этом списке есть пункт
«Не вижу микрофон».

## Вставка на Wayland

В Wayland-сессии (когда задан `WAYLAND_DISPLAY`) Мурлыка вставляет текст через
виртуальную клавиатуру xdg-desktop-portal `RemoteDesktop`: запрашивает
постоянную сессию (`persist_mode = 2`), отправляет `Ctrl+V` или `Ctrl+Shift+V`
через `NotifyKeyboardKeycode` и закрывает сессию перед выходом. При первом
запуске система один раз показывает диалог «Allow Remote Control?» — пока он
открыт, окно остаётся на экране «собираю слова…»; после подтверждения
полученный токен сохраняется в `config.toml` в ключ `wayland_restore_token`,
и следующие запуски вставляют без диалога. При отказе в доступе показывается
экран «Не получилось вставить» с кнопкой «Попробовать снова». Если в системе
нет интерфейса `RemoteDesktop` (например, xdg-desktop-portal без него),
Мурлыка откатывается к прежней вставке через XTEST.

В Wayland-сессии в нижней части окна рядом с чипом микрофона появляется чип
способа вставки — «Ctrl+V» или «Ctrl+Shift+V». Нажатие открывает поповер
«КАК ВСТАВЛЯТЬ» с двумя пунктами: «Ctrl+V — окна» (по умолчанию, для
обычных приложений) и «Ctrl+Shift+V — терминалы» (для терминалов вроде ptyxis
и xfce4-terminal, в том числе для Claude Code внутри них). Выбор сразу
сохраняется в
`config.toml`:

```toml
paste_shortcut = "ctrl_v"        # или "ctrl_shift_v"
wayland_restore_token = "…"      # появляется после первого разрешения
```

На X11/i3, Windows и macOS `paste_shortcut` игнорируется: там терминалы
по-прежнему определяются автоматически по классу окна, а чипа способа вставки
нет.

## Установка

### Linux x86_64

Готовая сборка публикуется в GitHub Releases: [последний релиз](https://github.com/akaGelo/murlyka/releases/latest).
Устанавливается одной командой:

```sh
curl -fsSL https://raw.githubusercontent.com/akaGelo/murlyka/main/scripts/install-linux.sh | sh
```

Скрипт проверяет, что ОС — Linux x86_64, скачивает
`murlyka-x86_64-unknown-linux-gnu.tar.gz` и `SHA256SUMS`, сверяет SHA256,
распаковывает всё в `~/.local/lib/murlyka/` и создаёт симлинк
`~/.local/bin/murlyka -> ../lib/murlyka/murlyka`. В конце печатается
установленная версия (`murlyka 0.2.6`). Если `~/.local/bin` нет в `PATH`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Другой каталог установки задаётся переменной `MURLYKA_INSTALL_PREFIX`
(например, `curl … | MURLYKA_INSTALL_PREFIX="$HOME/.local" sh`), а адрес
зеркала релиза для локальной проверки — `MURLYKA_RELEASE_BASE`. Готовый
бинарник собран на Ubuntu 24.04 и рассчитан на Linux x86_64 с glibc 2.39+.

Ручная установка из архива релиза:

```sh
curl -fsSLO https://github.com/akaGelo/murlyka/releases/latest/download/murlyka-x86_64-unknown-linux-gnu.tar.gz
curl -fsSLO https://github.com/akaGelo/murlyka/releases/latest/download/SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf murlyka-x86_64-unknown-linux-gnu.tar.gz
./murlyka-x86_64-unknown-linux-gnu/murlyka --version
```

`SHA256SUMS` содержит контрольные суммы всех архивов релиза и
`install-linux.sh`; `--ignore-missing` проверяет только скачанный Linux-архив.

В архиве лежат `murlyka`, `libsherpa-onnx-c-api.so`, `libonnxruntime.so`,
`LICENSE`, `THIRD_PARTY.md`, `LICENSES/` и этот `README.md`. Бинарник ищет
библиотеки рядом с собой (`$ORIGIN`), поэтому запускать его можно без
`LD_LIBRARY_PATH`, пока он лежит в одном каталоге с `.so`; отдельно от
библиотек `murlyka` не запускайте.

### macOS

Готовые архивы для Apple Silicon и Intel лежат в [последнем релизе](https://github.com/akaGelo/murlyka/releases/latest):
`murlyka-aarch64-apple-darwin.zip` (arm64) и `murlyka-x86_64-apple-darwin.zip`
(x86_64). Архитектуру можно посмотреть командой `uname -m`: `arm64` — Apple
Silicon, `x86_64` — Intel.

```sh
unzip murlyka-aarch64-apple-darwin.zip
mv Murlyka.app /Applications/
xattr -dr com.apple.quarantine /Applications/Murlyka.app
open -na /Applications/Murlyka.app
```

Приложение собрано как `Murlyka.app` с постоянным идентификатором
`com.github.akagelo.murlyka` и подписано ad-hoc (без Apple Developer ID и
нотаризации), поэтому Gatekeeper при первом запуске не пропустит его. Снять
карантин можно командой `xattr -dr com.apple.quarantine` выше, а можно открыть
«Системные настройки» → «Конфиденциальность и безопасность» и нажать «Всё равно
открыть» (Open Anyway). При первом запуске macOS запросит разрешения по мере
использования: **Микрофон** (при первой записи) и **Универсальный доступ**
(Accessibility, при первой вставке); macOS может также показать **Мониторинг
ввода** (Input Monitoring), но на проверенном Mac он не понадобился. Если
запрос был отклонён, включите `Murlyka` в «Системные настройки» →
«Конфиденциальность и безопасность» → соответствующий раздел.
У `Murlyka.app` в Finder и «Программах» иконка-мордочка «Слухача», а в Dock
приложение по-прежнему не показывается: Мурлыка — фоновое приложение
(`LSUIElement`).

Подробная инструкция по установке, разрешениям и хоткею со скриншотами —
[`docs/macos.md`](docs/macos.md), её текстовая версия для агентов —
[`docs/macos-setup.txt`](docs/macos-setup.txt).

Подпись закреплена за идентификатором приложения (designated requirement по
`com.github.akagelo.murlyka`), поэтому выданные разрешения сохраняются при
обновлениях. Один раз выдать их заново понадобится после перехода со старых
сборок: удалите старую запись `Murlyka` в списке разрешений и добавьте
приложение заново. Версия без `DYLD_LIBRARY_PATH` проверяется так:

```sh
/Applications/Murlyka.app/Contents/MacOS/murlyka --version
```

### Windows x86_64

Скачайте `murlyka-x86_64-pc-windows-msvc.zip` из [последнего релиза](https://github.com/akaGelo/murlyka/releases/latest)
и распакуйте. Установщика нет: это переносная папка
`murlyka-x86_64-pc-windows-msvc` с `murlyka.exe`, `sherpa-onnx-c-api.dll`,
`onnxruntime.dll`, `LICENSE`, `THIRD_PARTY.md`, `LICENSES/` и этим `README.md`.
Запускайте `murlyka.exe` из папки, не отделяя от DLL. Иконка-мордочка
«Слухача» встроена в `murlyka.exe` и видна у окна, в панели задач и у ярлыка.

Если архив скачан из интернета, SmartScreen может показать «Windows защитила
ваш компьютер» (Windows protected your PC): нажмите «Подробнее» (More info) →
«Выполнить в любом случае» (Run anyway). Метку интернета можно снять заранее:
откройте свойства архива или `murlyka.exe` → «Разблокировать» (Unblock) либо
выполните в PowerShell:

```powershell
Unblock-File .\murlyka-x86_64-pc-windows-msvc.zip
```

Проверка версии:

```powershell
.\murlyka-x86_64-pc-windows-msvc\murlyka.exe --version
```

На чистой Windows может понадобиться Microsoft Visual C++ Redistributable
2015–2022 (x64): без него возможна ошибка об отсутствии `VCRUNTIME140.dll` или
`VCRUNTIME140_1.dll`.

## Первый запуск и скачивание модели

При первом запуске Мурлыка сама скачивает модель распознавания:

- **GigaAM-v4 ONNX `rnnt-streaming-640ms`**, INT8, ревизия
  `b383b237364db47ff2e0682cde51be5396c97b7b` из
  [`ai-babai/gigaam-v4-onnx`](https://huggingface.co/ai-babai/gigaam-v4-onnx);
- **13 файлов, 259 064 265 байт (~259 МБ)**; каждый файл проверяется по
  закреплённому SHA256, скачивание идёт в `.part` и переименовывается только
  после проверки;
- прогресс показывается в окне в мегабайтах и процентах; на экране загрузки и
  на экране ошибки «Слух не скачался» (рядом с «Попробовать снова») есть
  кнопка «Позже» — она закрывает окно без вставки текста и без изменения
  конфига.

Где хранятся файлы:

| Что | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Модель | `~/.cache/murlyka/models/gigaam-v4-rnnt-streaming-640ms-b383b237/` (`$XDG_CACHE_HOME/murlyka`) | `~/Library/Caches/murlyka/models/…` | `%LOCALAPPDATA%\murlyka\cache\models\…` |
| Конфиг | `~/.config/murlyka/config.toml` (`$XDG_CONFIG_HOME/murlyka`) | `~/Library/Application Support/murlyka/config.toml` | `%APPDATA%\murlyka\config.toml` |

После успешной загрузки один раз показывается экран знакомства с кнопкой
«Попробовать». После нажатия «Попробовать» в `config.toml` сохраняется
`intro_seen = true`, и дальше запуск сразу переходит к записи; если закрыть
знакомство по Esc, оно появится при следующем запуске. Выбранный микрофон
хранится там же в ключе `microphone`.

Для зеркала или локального теста базовый URL модели можно переопределить
переменной `MURLYKA_MODEL_BASE_URL` (например,
`MURLYKA_MODEL_BASE_URL=http://127.0.0.1:8000 murlyka`). Когда модель уже
скачана и проверена, сеть для неё не используется.

## Сборка из исходников

Нужен Rust **1.100.1** — версия закреплена в `rust-toolchain.toml`, `rustup`
подхватит её сам. На Linux также нужны системные пакеты:

```sh
sudo apt-get install pkg-config libasound2-dev libfontconfig1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev cmake build-essential
```

Сборка по умолчанию (`cargo build --release`) собирает окно и логику **без
распознавания**: зависимость `sherpa-onnx` включается необязательной фичей
`sherpa`. Для настоящей диктовки нужна фича `--features sherpa` и библиотека
`libsherpa-onnx-c-api.so` из форка
[`ai-babai/sherpa-onnx`](https://github.com/ai-babai/sherpa-onnx), собранная
CMake на закреплённом коммите
`ec02f3b084646ae816bf336cc45f5c224bf5ab17` (ветка
`feature/gigaam-v4-streaming`):

```sh
git clone https://github.com/ai-babai/sherpa-onnx.git
cd sherpa-onnx
git checkout ec02f3b084646ae816bf336cc45f5c224bf5ab17
cmake -B build \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=ON \
  -DSHERPA_ONNX_ENABLE_BINARY=OFF \
  -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_PYTHON=OFF \
  -DSHERPA_ONNX_ENABLE_TESTS=OFF \
  -DSHERPA_ONNX_ENABLE_CHECK=OFF \
  -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF \
  -DSHERPA_ONNX_ENABLE_JNI=OFF \
  -DSHERPA_ONNX_ENABLE_GPU=OFF \
  -DSHERPA_ONNX_ENABLE_TTS=ON \
  -DSHERPA_ONNX_ENABLE_SPEAKER_DIARIZATION=ON \
  -DCMAKE_BUILD_RPATH='$ORIGIN'
cmake --build build --target sherpa-onnx-c-api -j"$(nproc)"
cp build/_deps/onnxruntime-src/lib/libonnxruntime.so build/lib/
```

Последняя строка кладёт `libonnxruntime.so` рядом с `libsherpa-onnx-c-api.so`,
чтобы `scripts/package-linux.sh` забрал обе библиотеки в архив.

Затем в каталоге репозитория Мурлыки (рядом с `sherpa-onnx`):

```sh
SHERPA_ONNX_LIB_DIR="$PWD/../sherpa-onnx/build/lib" \
  RUSTFLAGS='-C link-arg=-Wl,-rpath,$ORIGIN' \
  cargo build --release --locked --features sherpa
```

Готовый бинарник — `target/release/murlyka`; с rpath `$ORIGIN` он находит
библиотеки, если они скопированы рядом с ним. Для отладочной сборки или
запуска прямо из `target/` нужен `LD_LIBRARY_PATH` на каталог с библиотеками:

```sh
# отладочная сборка с распознаванием и запуск:
SHERPA_ONNX_LIB_DIR="$PWD/../sherpa-onnx/build/lib" \
  cargo build --features sherpa
LD_LIBRARY_PATH="$PWD/../sherpa-onnx/build/lib" ./target/debug/murlyka
```

Релизный архив собирается скриптом `scripts/package-linux.sh`: он кладёт
`murlyka`, `libsherpa-onnx-c-api.so` и `libonnxruntime.so` в один каталог,
проверяет запуск `--version` без `LD_LIBRARY_PATH` и создаёт
`dist/murlyka-x86_64-unknown-linux-gnu.tar.gz` и `dist/SHA256SUMS`:

```sh
SHERPA_ONNX_LIB_DIR="$PWD/../sherpa-onnx/build/lib" scripts/package-linux.sh
```

Для сборки на macOS нужны те же флаги CMake, но с
`-DCMAKE_BUILD_RPATH='@loader_path'`, а `libonnxruntime.dylib` кладётся рядом с
`libsherpa-onnx-c-api.dylib`:

```sh
git clone https://github.com/ai-babai/sherpa-onnx.git
cd sherpa-onnx
git checkout ec02f3b084646ae816bf336cc45f5c224bf5ab17
cmake -B build \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=ON \
  -DSHERPA_ONNX_ENABLE_BINARY=OFF \
  -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_PYTHON=OFF \
  -DSHERPA_ONNX_ENABLE_TESTS=OFF \
  -DSHERPA_ONNX_ENABLE_CHECK=OFF \
  -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF \
  -DSHERPA_ONNX_ENABLE_JNI=OFF \
  -DSHERPA_ONNX_ENABLE_GPU=OFF \
  -DSHERPA_ONNX_ENABLE_TTS=ON \
  -DSHERPA_ONNX_ENABLE_SPEAKER_DIARIZATION=ON \
  -DCMAKE_BUILD_RPATH='@loader_path'
cmake --build build --target sherpa-onnx-c-api --parallel 4
cp build/_deps/onnxruntime-src/lib/libonnxruntime.dylib build/lib/
```

Затем в каталоге Мурлыки:

```sh
SHERPA_ONNX_LIB_DIR="$PWD/../sherpa-onnx/build/lib" \
  RUSTFLAGS='-C link-arg=-Wl,-rpath,@loader_path' \
  cargo build --release --locked --features sherpa
SHERPA_ONNX_LIB_DIR="$PWD/../sherpa-onnx/build/lib" scripts/package-macos.sh
```

Для сборки на Windows CMake запускается с `-A x64` и `--config Release`;
`sherpa-onnx-c-api.lib`, `onnxruntime.lib` и `onnxruntime.dll` должны лежать в
`sherpa-build\bin\Release` рядом с `sherpa-onnx-c-api.dll` — эта папка
передаётся в `SHERPA_ONNX_LIB_DIR`:

```powershell
cmake -S sherpa-src -B sherpa-build -A x64 `
  -DCMAKE_BUILD_TYPE=Release `
  -DBUILD_SHARED_LIBS=ON `
  -DSHERPA_ONNX_ENABLE_BINARY=OFF `
  -DSHERPA_ONNX_ENABLE_C_API=ON `
  -DSHERPA_ONNX_ENABLE_PYTHON=OFF `
  -DSHERPA_ONNX_ENABLE_TESTS=OFF `
  -DSHERPA_ONNX_ENABLE_CHECK=OFF `
  -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF `
  -DSHERPA_ONNX_ENABLE_JNI=OFF `
  -DSHERPA_ONNX_ENABLE_GPU=OFF `
  -DSHERPA_ONNX_ENABLE_TTS=ON `
  -DSHERPA_ONNX_ENABLE_SPEAKER_DIARIZATION=ON
cmake --build sherpa-build --config Release --target sherpa-onnx-c-api --parallel 4
$bin = "sherpa-build\bin\Release"
Copy-Item sherpa-build\lib\Release\sherpa-onnx-c-api.lib $bin
Copy-Item sherpa-build\_deps\onnxruntime-src\lib\onnxruntime.lib $bin
Copy-Item sherpa-build\_deps\onnxruntime-src\lib\onnxruntime.dll $bin
$env:SHERPA_ONNX_LIB_DIR = (Resolve-Path $bin)
cargo build --release --locked --features sherpa
pwsh -NoProfile -File scripts/package-windows.ps1
```

Релизные архивы собирают скрипты `scripts/package-macos.sh` и
`scripts/package-windows.ps1`; они же проверяют `--version` и `codesign`/rpath
macOS.

## Настройка хоткея в ОС

Мурлыка не регистрирует глобальные горячие клавиши: хоткей назначается
средствами операционной системы и запускает бинарник
`~/.local/bin/murlyka` (или путь к собранному `murlyka`). Если средство
настройки не раскрывает `~` или `$HOME`, укажите полный путь к бинарнику.

**i3** (`~/.config/i3/config`, затем `i3-msg reload`):

```
bindsym $mod+d exec --no-startup-id ~/.local/bin/murlyka
```

**GNOME:** Settings → Keyboard → View and Customize Shortcuts → Custom
Shortcuts → `+`; имя `Murlyka`, команда `~/.local/bin/murlyka`, выберите
сочетание (например, `Super+D`).

**KDE Plasma:** System Settings → Keyboard → Shortcuts → Custom → Add New →
Command or Action; имя `Murlyka`, команда `~/.local/bin/murlyka`, назначьте
сочетание.

**Windows:** распакуйте `murlyka-x86_64-pc-windows-msvc.zip` и создайте ярлык
на `murlyka.exe` в папке `murlyka-x86_64-pc-windows-msvc`; в свойствах ярлыка
(Properties → Shortcut → Shortcut key) назначьте сочетание клавиш. В PowerToys
Keyboard Manager (Remap a shortcut) можно переназначить свободное сочетание на
запуск этого ярлыка. Не переносите `murlyka.exe` отдельно от DLL.

**macOS:** приложение «Быстрые команды» (Shortcuts) → новая быстрая команда →
действие «Открыть приложение» (Open App) → выберите `Murlyka` → кнопка «i» →
включите «Меню „Службы“» (Use as Quick Action / Services). Сочетание клавиш
назначьте в «Системные настройки» → «Клавиатура» → «Сочетания клавиш» →
«Службы» (Services) → «Мурлыка»; рекомендуется `⌃⌥M` (Control+Option+M,
на PC-клавиатуре Ctrl+Alt+M) — поле «Добавить сочетание клавиш» в Shortcuts
пробел не принимает, а сочетание может не записать. Вместо «Открыть
приложение» можно выполнить скрипт оболочки `open -na /Applications/Murlyka.app`.
Оба способа дают Мурлыке постоянную идентичность `com.github.akagelo.murlyka`,
поэтому разрешения **Микрофон**, **Универсальный доступ** (Accessibility) и
**Мониторинг ввода** (Input Monitoring) выдаются самому приложению. Без
доступа к микрофону покажется экран «Не слышу микрофон» с кнопкой
«Повторить»; без Accessibility/Input Monitoring вставка не сработает и
покажется экран «Не получилось вставить» с повтором. Разрешения сохраняются
при обновлениях; один раз выдать их заново нужно после перехода со старых
сборок (удалите старую запись `Murlyka` из списка). Подробно со скриншотами —
[`docs/macos.md`](docs/macos.md), текстовая версия для агентов —
[`docs/macos-setup.txt`](docs/macos-setup.txt).

## Приватность

- Аудио и распознанный текст **не записываются на диск и не попадают в
  логи**; история нигде не хранится.
- Единственный сетевой запрос — однократное скачивание модели с закреплённой
  ревизии; после загрузки распознавание идёт офлайн на CPU.
- Нет телеметрии, облака и внешних сервисов.
- Текст для вставки на короткое время кладётся в буфер обмена и затем
  возвращается (или очищается, если до этого текста не было); процесс ждёт
  восстановления буфера до завершения.

## Ограничения и разрешения

- **Платформы:** релизные архивы есть для Linux x86_64, macOS arm64/x86_64 и
  Windows x86_64. Linux arm64, Windows arm64 и универсальный macOS-бинарник не
  выпускаются; Windows x86_64 на ARM запускается в эмуляции.
- **Подпись:** macOS-приложение подписано ad-hoc без Developer ID и
  нотаризации, но с постоянным `com.github.akagelo.murlyka` и designated
  requirement по идентификатору, поэтому TCC-разрешения переживают обновления;
  Windows-архив не подписан и не содержит установщика.
- **Linux, окно:** интерфейс работает через X11/XWayland, нативного
  Wayland-оверлея нет. В Wayland-сессии окно открывается через XWayland, а
  вставка идёт через портал `RemoteDesktop` с разовым диалогом «Allow Remote
  Control?» и ключами `paste_shortcut` (`ctrl_v` / `ctrl_shift_v`) и
  `wayland_restore_token`; способ вставки показывает чип «Ctrl+V» /
  «Ctrl+Shift+V» рядом с чипом микрофона. Нативные терминалы требуют
  «Ctrl+Shift+V — терминалы» в поповере чипа, фокус после закрытия окна
  возвращает композитор. Если у портала нет `RemoteDesktop`, вставка идёт
  через XTEST в XWayland-окна.
- **Терминалы:** на Linux и Windows для известных терминалов (Herdr App,
  kitty, xterm, Alacritty, WezTerm, foot, GNOME Terminal, Konsole, Windows
  Terminal, mintty) вставляется `Ctrl+Shift+V` вместо `Ctrl+V`; на macOS —
  `Cmd+V`. В Wayland-сессии терминал автоматически не определить — выбери
  «Ctrl+Shift+V — терминалы» в чипе или `paste_shortcut = "ctrl_shift_v"`.
  Некоторые терминалы отклоняют синтетический ввод.
- **macOS:** нужны разрешения на микрофон, Accessibility и Input Monitoring.
  Без микрофона появляется экран «Не слышу микрофон» с повтором; без
  Accessibility/Input Monitoring — экран «Не получилось вставить» с повтором.
- **Windows:** UIPI не даёт вставлять текст в окна, запущенные от
  администратора: вставка в такое окно не сработает, ошибка уйдёт в stderr,
  процесс завершится без падения.
- **Буфер обмена на голом X11:** восстановленный текст сохраняется после
  выхода Мурлыки только при наличии менеджера буфера обмена; без него
  владелец буфера — процесс, и после его завершения буфер может опустеть.
- **Шрифты системные:** приложение не несёт своих шрифтов и рисует
  системными — внешний вид зависит от установленных шрифтов.
- **Одна сессия:** повторный запуск во время активной диктовки ничего не
  делает и завершается с кодом 0.
- **Сеть:** первый запуск требует интернет для скачивания ~259 МБ модели.

## Проверка на платформах

- **Linux x86_64:** проверено вживую — диктовка, вставка, установка скриптом.
- **macOS (arm64, x86_64):** релизный workflow (`workflow_dispatch` и теги)
  собирает `Murlyka.app` и проверяет ad-hoc подпись (`codesign`), designated
  requirement по `com.github.akagelo.murlyka`, `@loader_path` (`otool`) и
  `--version`. На Mac mini (macOS 26.6.2, arm64,
  `v0.2.4`–`v0.2.6`) проверены вживую установка из релиза и SHA256, окно с
  текстом без нативной шапки, экран загрузки и кнопка «Позже», скачивание
  модели, захват микрофона и живой черновик, запуск по хоткею `⌃⌥M` через
  «Быстрые команды», вставка по Enter в TextEdit и в Terminal под русской
  раскладкой, Esc с возвратом фокуса, иконка-мордочка в Finder и «Программах»
  (подробнее — [`docs/macos.md`](docs/macos.md)).
- **Windows x86_64:** релизный workflow собирает архив и при сборке проверяет
  `murlyka.exe --version`; живой GUI-прогон пока не проводился.

## Ручной чек-лист

Пункты ниже проверены вживую на Linux; на macOS проверены установка, загрузка
модели с «Позже», микрофон, черновик, хоткей через «Быстрые команды» и вставка
по Enter в TextEdit и Terminal (подробнее — [`docs/macos.md`](docs/macos.md));
на Windows — только сборка и `--version`.

1. `murlyka --version` печатает `murlyka 0.2.6` и не требует `LD_LIBRARY_PATH`.
2. Первый запуск без модели показывает загрузку в МБ и процентах и кнопку
   «Позже» (закрывает окно без вставки и без изменения конфига); при ошибке
   скачивания экран «Слух не скачался» показывает «Попробовать снова» и
   «Позже». После успешной загрузки — «Знакомство» и кнопку «Попробовать».
3. Хоткей открывает окно 408×468; статус сразу «слушаю», placeholder —
   «скажи что-нибудь…», мордочка просыпается примерно за секунду и дальше
   реагирует на голос ушами, дугами звука, зрачками и усами; после ~0,8 с
   тишины она переходит в паузу (уши медленно сканируют, зрачки смотрят в
   сторону), а при Enter показывает сосредоточенную мордочку «собираю
   слова…»; таймер идёт.
4. Скажите фразу: черновик обновляется; Backspace стирает последнее слово;
   `.,!?;:` дописывают знак; в русской раскладке тоже. Напечатайте слово или
   пробел — оно появится в конце черновика, не останавливая запись; после
   паузы подмешается новая речь, а Backspace сначала стирает напечатанное.
   Длинный черновик прокручивается, следует за новым текстом и показывает
   полосу прокрутки под мордочкой.
5. Enter: окно скрывается, текст появляется в прежнем окне, буфер
   обмена восстановлен.
6. Esc: окно закрывается без вставки, фокус возвращается в прежнее окно.
7. Диктовка в терминал (Herdr App, kitty и т. п.) вставляет через
   `Ctrl+Shift+V`.
8. Чип микрофона показывает устройства ОС, выбор сохраняется в
   `config.toml`; «Не вижу микрофон» открывает экран «Не слышу микрофон», а
   «Повторить» возвращает к записи.
9. После сессии в `~/.cache/murlyka` и логах нет аудио и текста; при
   готовой модели нет сетевых запросов.
10. Повторный запуск во время активной сессии молча завершается с кодом 0.
11. `docs/mockup.html` открывается в браузере и переключает темы и состояния.
12. GNOME Wayland: при первой вставке появляется диалог «Allow Remote
    Control?», токен сохраняется в `wayland_restore_token`, а второй запуск
    вставляет без диалога. В футере виден чип «Ctrl+V»/«Ctrl+Shift+V»:
    «Ctrl+Shift+V — терминалы» вставляет в ptyxis и Claude Code, «Ctrl+V —
    окна» — в zenity. Esc возвращает фокус в прежнее Wayland-окно, выбор в
    чипе сохраняется в `paste_shortcut`.
13. macOS: после `unzip` и переноса `Murlyka.app` в `/Applications`
    `codesign --verify --deep --strict /Applications/Murlyka.app` проходит,
    `/Applications/Murlyka.app/Contents/MacOS/murlyka --version` работает без
    `DYLD_LIBRARY_PATH`, а вызов `open -na Murlyka.app` из Shortcuts открывает
    окно.
14. Windows: после распаковки
    `murlyka-x86_64-pc-windows-msvc\murlyka.exe --version` печатает
    `murlyka 0.2.6`; при первом запуске SmartScreen обходится через
    «Подробнее» → «Выполнить в любом случае».

## Лицензия

Мурлыка распространяется по лицензии **MIT + No Capture License 1.1
(MITNC-1.1)** — см. [`LICENSE`](LICENSE). Это **source-available**, а не
OSI-совместимая открытая лицензия: условия использования и исключения
описаны в тексте лицензии. Сторонние компоненты и модель сохраняют свои
лицензии (в основном MIT и Apache-2.0); их перечень — в
[`THIRD_PARTY.md`](THIRD_PARTY.md), тексты — в [`LICENSES/`](LICENSES/).

## Благодарности

- **Сберу и команде GigaAM** — за открытую модель GigaAM-v4 (MIT), на которой
  строится всё распознавание: [salute-developers/GigaAM](https://github.com/salute-developers/GigaAM),
  ONNX-конвертация [ai-babai/gigaam-onnx](https://github.com/ai-babai/gigaam-onnx).
- **sherpa-onnx**: форк [ai-babai/sherpa-onnx](https://github.com/ai-babai/sherpa-onnx)
  (Apache-2.0, коммит `ec02f3b084646ae816bf336cc45f5c224bf5ab17`) и
  апстрим [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx),
  а также ONNX Runtime (MIT).
- **GPUI / Zed Industries** (Apache-2.0) — UI-фреймворк.
- Всем Rust-крейтам из `Cargo.lock`, сохраняющим свои лицензии.
