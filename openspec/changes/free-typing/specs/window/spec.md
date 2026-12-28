# Spec Delta

## MODIFIED Requirements

### Requirement: Window frame and themes
The app MUST show one undecorated 408×468 logical-pixel always-above popup window with a header (brand «мурлыка» and status chip) and, where the state allows, a footer (microphone chip and key hints). It MUST provide «Тихий сад» (light) and «Тёплый вечер» (dark) themes chosen from the system appearance, with no settings screen, tray or second window.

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
- **THEN** the window shows the «черновик» label, an mm:ss timer, a wave, the live draft or placeholder, the Backspace hint «Backspace — стереть · печатай, что не выговорить», the microphone chip and the Enter/Esc hints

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
- **THEN** the window shows status «знакомимся», «знакомство», «Давай познакомимся», «Привет! Это Мурлыка — я слушаю тебя и бережно записываю каждое слово, а что не выговорить — можно напечатать: я не перестану слушать.», the key line «Enter — вставить · Esc — отмена» and «Попробовать»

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

### Requirement: Keyboard controls while recording
While recording, the window MUST map Enter to a finish request, Space to typing a space, Backspace to erasing the last typed character or recognized word, and any other printable character to appending it to the draft. Keys MUST work in English and Russian layouts with Shift; Control, Alt or platform shortcuts MUST be ignored. The window MUST NOT render a blinking cursor or caret; typed text appears at the draft end.

#### Scenario: Backspace deletes the last word in the live draft
- **WHEN** Backspace is pressed while recording with a non-empty draft ending with recognized speech
- **THEN** the last word disappears from the draft without ending the session

#### Scenario: Backspace erases typed characters
- **WHEN** Backspace is pressed while recording with typed text at the end of the draft
- **THEN** the last typed character disappears without ending the session

#### Scenario: Typed characters work in a Russian layout
- **WHEN** a printable letter key is pressed in a Russian keyboard layout while recording
- **THEN** that letter is appended to the draft

#### Scenario: Punctuation works in a Russian layout
- **WHEN** a `.,!?;:` key is pressed in a Russian keyboard layout with a non-empty draft
- **THEN** the sign is appended to the draft

#### Scenario: Space types a space
- **WHEN** Space is pressed while recording with a non-empty draft
- **THEN** a space is typed into the draft, the session stays recording and no finish is requested

#### Scenario: Enter finishes a non-empty draft
- **WHEN** Enter is pressed while recording with a non-empty draft
- **THEN** the session moves to `finalizing`

#### Scenario: No blinking cursor
- **WHEN** the recording screen shows typed text in the draft
- **THEN** the draft is plain text with no blinking cursor or caret

#### Scenario: Unknown key ignored
- **WHEN** a control key, a non-printable key or a key with Control, Alt or platform modifiers is pressed while recording
- **THEN** the draft and session state are unchanged

### Requirement: Empty draft hint
Enter with an empty draft MUST keep the session in the recording state and briefly show the hint «пока пусто — скажи что-нибудь…», after which the normal placeholder returns. Space with an empty draft MUST NOT finish or show the hint.

#### Scenario: Empty draft finish is blocked
- **WHEN** Enter is pressed while the live draft is empty
- **THEN** the session stays recording and the hint «пока пусто — скажи что-нибудь…» appears

#### Scenario: Space on empty draft changes nothing
- **WHEN** Space is pressed while the live draft is empty
- **THEN** the session stays recording, the normal placeholder remains and no empty-draft hint is shown

#### Scenario: Hint expires
- **WHEN** the hint time passes without a draft edit
- **THEN** the placeholder returns to the phase default
