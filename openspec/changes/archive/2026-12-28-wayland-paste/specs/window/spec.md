# Spec Delta

## ADDED Requirements

### Requirement: Paste shortcut chip in Wayland sessions
In a Wayland session the footer MUST show a paste-shortcut chip next to the microphone chip with the current «Ctrl+V» or «Ctrl+Shift+V» shortcut. Pressing it MUST open the popover «КАК ВСТАВЛЯТЬ» with «Ctrl+V — окна» and «Ctrl+Shift+V — терминалы»; choosing an option MUST persist `paste_shortcut`, close the popover and update the chip. The chip MUST NOT appear outside Wayland sessions or on the failure screen, and only one popover is open at a time.

#### Scenario: Chip shows current shortcut
- **WHEN** the footer is visible in a Wayland session
- **THEN** the chip next to the microphone chip shows «Ctrl+V» by default or «Ctrl+Shift+V» when `paste_shortcut = "ctrl_shift_v"`

#### Scenario: Choosing a shortcut persists it
- **WHEN** «Ctrl+Shift+V — терминалы» is chosen in the popover
- **THEN** `paste_shortcut = "ctrl_shift_v"` is saved to `config.toml`, the popover closes and the chip shows «Ctrl+Shift+V»

#### Scenario: Chip hidden outside Wayland
- **WHEN** the session is X11, Windows or macOS
- **THEN** the footer shows no paste-shortcut chip and only the microphone chip and key hints

## MODIFIED Requirements

### Requirement: Window frame and themes
The app MUST show one undecorated 408×468 logical-pixel always-above popup window with a header (brand «мурлыка» and status chip) and, where the state allows, a footer (microphone chip, the paste-shortcut chip in Wayland sessions and key hints). It MUST provide «Тихий сад» (light) and «Тёплый вечер» (dark) themes chosen from the system appearance, with no settings screen, tray or second window.

#### Scenario: Light system appearance
- **WHEN** the window opens with the system reporting a light appearance
- **THEN** it uses the light «Тихий сад» palette

#### Scenario: Dark system appearance
- **WHEN** the window opens with the system reporting a dark appearance
- **THEN** it uses the dark «Тёплый вечер» palette

#### Scenario: Window geometry
- **WHEN** the window opens
- **THEN** its logical content size is 408×468 and it is not tiled or decorated

#### Scenario: Record view content
- **WHEN** the session is recording
- **THEN** the window shows the «черновик» label, an mm:ss timer, a wave, the live draft or placeholder, the Backspace hint, the microphone chip and the Enter/Space/Esc hints

### Requirement: Esc behavior
Esc MUST close the open popover — microphone or paste shortcut — first when one is open. Otherwise Esc MUST cancel the session from every non-closed screen, closing the window without inserting text.

#### Scenario: Esc closes the microphone popover first
- **WHEN** the microphone popover is open and Esc is pressed
- **THEN** the popover closes and the session continues

#### Scenario: Esc closes the paste shortcut popover first
- **WHEN** the paste shortcut popover is open and Esc is pressed
- **THEN** the popover closes and the session continues

#### Scenario: Esc cancels the session
- **WHEN** Esc is pressed with no popover open in any non-closed state
- **THEN** the session cancels and the window closes without inserting text

### Requirement: Focus returns on close
Before the dictation window takes input focus the app MUST remember the previously focused window on X11, Windows and macOS, and MUST return focus to it when the window closes, hides or inserts text, so the keyboard keeps working after Esc, finish or an exit. If the window is gone, focus MUST fall back to a usable state (pointer root on X11). In a Wayland session the app MUST NOT call X11 focus restore; the compositor returns focus when the popup closes.

#### Scenario: Esc returns focus
- **WHEN** Esc cancels the session while the murlyka window holds X11 focus
- **THEN** the previously focused window has input focus again and receives subsequent keys

#### Scenario: Finish returns focus
- **WHEN** the recording finishes and the window hides
- **THEN** input focus returns to the previously focused window

#### Scenario: Abrupt window loss leaves usable focus
- **WHEN** the murlyka window disappears while it holds X11 focus without a graceful restore
- **THEN** X11 reverts focus to pointer root instead of no window, so a window under the pointer receives keys

#### Scenario: Other platforms use native focus
- **WHEN** the window opens over a focused application on Windows or macOS and later closes or inserts text
- **THEN** the foreground window or frontmost application is remembered before showing and reactivated with native APIs before pasting, and the X11 helper is not used there

#### Scenario: Wayland relies on the compositor
- **WHEN** the window closes, hides or inserts text in a Wayland session
- **THEN** the app does not call `XSetInputFocus` and the compositor returns focus to the previously focused window

### Requirement: Screens mirror session states
The window MUST show exactly the screen matching the session state with the agreed copy, and MUST NOT show "inserted" or "closed" screens; when the session inserts or closes, the window hides, except that while insertion preparation is in flight the window stays on the finalizing screen until preparation succeeds, and an insertion preparation failure keeps the window visible with the insertion failure screen.

#### Scenario: Download screen
- **WHEN** the session is in `download`
- **THEN** the window shows «первый запуск», «Учусь слушать», «Скачиваю слух для распознавания: модель GigaAM-v4, 259 МБ. Один раз — дальше всё локально.», a progress bar, downloaded megabytes and percent, and the note «можно не смотреть — я мурлыкну, когда буду готова»

#### Scenario: Download failure screen
- **WHEN** the download or verification fails
- **THEN** the window shows status «осечка», «Слух не скачался», «Не удалось загрузить модель GigaAM-v4. Проверь соединение — и попробуем ещё раз.» and «Попробовать снова»

#### Scenario: Welcome screen
- **WHEN** the session is in `welcome`
- **THEN** the window shows status «знакомимся», «знакомство», «Давай познакомимся», «Привет! Это Мурлыка — я слушаю тебя и бережно записываю каждое слово, а лишнее можно стереть с помощью Backspace.», the key line and «Попробовать»

#### Scenario: Preparing and listening statuses
- **WHEN** the session enters `record.preparing` and then `record.listening`
- **THEN** the status chip shows «просыпаюсь» and then «слушаю», and the empty-draft placeholder changes from «просыпаюсь…» to «скажи что-нибудь…»

#### Scenario: Finalizing screen
- **WHEN** the session enters `finalizing`
- **THEN** the status chip shows «собираю слова…» and the key hints are hidden

#### Scenario: No-mic screen
- **WHEN** the session enters `no-mic`
- **THEN** the window shows status «тишина», «Не слышу микрофон», «Проверь доступ в системе или выбери другой микрофон — я подожду.», «Выбрать микрофон», «Повторить» and the Esc hint

#### Scenario: Error screen
- **WHEN** the session enters `error`
- **THEN** the window shows status «осечка», «Слух не скачался», «Не удалось загрузить модель GigaAM-v4. Проверь соединение — и попробуем ещё раз.» and «Попробовать снова»

#### Scenario: Insertion failure screen
- **WHEN** the final text is ready but insertion preparation fails
- **THEN** the window stays visible with status «осечка», «Не получилось вставить», «Проверь доступ к буферу обмена и разрешение на управление вводом (Accessibility / Input Monitoring на macOS) — и попробуем ещё раз.», «Попробовать снова» and an Esc hint

#### Scenario: No inserted or closed screen
- **WHEN** insertion was prepared successfully or the session is closed
- **THEN** the window hides or closes and no inserted or closed screen is shown
