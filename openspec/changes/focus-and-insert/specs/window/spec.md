# Spec Delta

## MODIFIED Requirements

### Requirement: Screens mirror session states
The window MUST show exactly the screen matching the session state with the agreed copy, and MUST NOT show "inserted" or "closed" screens; when the session inserts or closes, the window hides, except that an insertion preparation failure keeps the window visible with the insertion failure screen.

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

### Requirement: Focus returns on close
Before the dictation window takes input focus the app MUST remember the previously focused window on X11, Windows and macOS, and MUST return focus to it when the window closes, hides or inserts text, so the keyboard keeps working after Esc, finish or an exit. If the window is gone, focus MUST fall back to a usable state (pointer root on X11).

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
