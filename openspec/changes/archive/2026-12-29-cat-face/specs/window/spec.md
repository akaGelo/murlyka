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
- **THEN** the window shows the «черновик» label, an mm:ss timer, the animated cat face, the live draft or placeholder, the Backspace hint «Backspace — стереть · печатай, что не выговорить», the microphone chip and the Enter/Esc hints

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
- **THEN** the status chip shows «слушаю» in both phases and the empty-draft placeholder shows «скажи что-нибудь…» immediately, without any «просыпаюсь» copy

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

## ADDED Requirements

### Requirement: Recording cat face
The record view MUST show an animated «Слухач» cat face in place of the wave, drawn in the active theme palette and driven by the window animation ticker. On entering recording the face MUST wake up from drooped ears and closed eyes to perked ears and open eyes within about a second, without changing draft layout or scrolling.

#### Scenario: Wake-up on recording start
- **WHEN** the session enters `record.preparing` and the record screen appears
- **THEN** the cat face starts with drooped ears and closed eyes, then raises its ears and opens its eyes within about a second while the status already shows «слушаю» and the placeholder shows «скажи что-нибудь…»

#### Scenario: Draft stays usable with cat face
- **WHEN** a long draft overflows the record screen while the cat face is displayed
- **THEN** the draft still scrolls, follows the newest text and shows its scrollbar as before

#### Scenario: Theme palette
- **WHEN** the window uses the light «Тихий сад» or dark «Тёплый вечер» theme
- **THEN** the cat face uses the matching theme colors for fill, lines and inner ears

### Requirement: Cat face reacts to voice and silence
While listening, the face MUST react to the smoothed microphone voice level with ears, sound arcs, pupils and whiskers and stay alive with gentle breathing and occasional blinks or ear twitches. After about 0.8 seconds of level below the silence threshold it MUST switch to a pause pose (slowly scanning ears, side-glancing pupils, hidden arcs) and resume listening when speech returns.

#### Scenario: Listening reacts to voice
- **WHEN** the microphone voice level rises while the session is listening
- **THEN** the cat's ears perk, sound arcs appear or brighten and pupils and whiskers react to the level

#### Scenario: Idle listening stays alive
- **WHEN** the session is listening and no speech arrives
- **THEN** the cat face keeps gently breathing and occasionally blinks or twitches an ear

#### Scenario: Silence pauses the face
- **WHEN** the voice level stays below the silence threshold for about 0.8 seconds while listening
- **THEN** the cat face settles into the pause pose with slowly scanning ears, side-glancing pupils and hidden sound arcs

#### Scenario: Speech resumes listening
- **WHEN** the voice level rises above the resume threshold while the cat face is paused
- **THEN** the face returns to the listening pose and reacts to the voice again

### Requirement: Finalizing cat pose
While finalizing, the cat face MUST show a concentrating pose with narrowed eyes, forward ears and no sound arcs, with no reaction to microphone voice level.

#### Scenario: Finalizing pose
- **WHEN** the session enters `finalizing`
- **THEN** the cat face shows narrowed eyes, forward ears and hidden sound arcs
