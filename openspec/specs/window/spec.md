# window Specification

## Purpose

The single dictation window: frame, themes, screens and copy, keyboard controls, microphone picker and the session wiring that drives download, recording and recognition in the window.

## Requirements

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

### Requirement: Microphone chip and popover
The footer microphone chip MUST show the active input device label — the stored choice when that device exists, otherwise the system default. Pressing it MUST open the popover «откуда слушать?» with operating-system device names, disambiguated labels, default and selected markers, a close control and «Не вижу микрофон».

#### Scenario: Active device shown
- **WHEN** a stored microphone identifier matches an available device
- **THEN** the microphone chip shows that device's label

#### Scenario: Popover lists devices
- **WHEN** the microphone chip is pressed
- **THEN** the popover opens with the device labels, the default marker and the selected device marked

#### Scenario: "Не вижу микрофон" enters no-mic
- **WHEN** «Не вижу микрофон» is selected in the popover
- **THEN** the session enters `no-mic`

### Requirement: Microphone choice and retry
Choosing a device in the popover MUST persist its identifier as `microphone` in `config.toml` and restart capture: from `no-mic` it enters `record.preparing`, during recording it keeps the session state and draft, and a capture failure enters `no-mic`. «Повторить» in `no-mic` MUST restart capture and enter `record.preparing`.

#### Scenario: Chosen device is persisted and started
- **WHEN** a device is chosen in the popover
- **THEN** its identifier is saved to `config.toml` and capture restarts with that device

#### Scenario: Choosing a microphone during recording keeps the draft
- **WHEN** another device is chosen while the session is in a recording state
- **THEN** capture restarts with the new device and the current state and draft are kept

#### Scenario: No-mic choice enters preparing
- **WHEN** a device is chosen from the `no-mic` screen
- **THEN** the session enters `record.preparing` with that device

#### Scenario: Retry restarts capture
- **WHEN** «Повторить» is pressed on the `no-mic` screen
- **THEN** capture restarts with the stored or default device and the session enters `record.preparing`

### Requirement: Startup and download wiring
Launching the app MUST open the window in the lifecycle startup state instead of exiting. Model download MUST run in the background with progress and retry; verified completion MUST enter `welcome` or `record.preparing` according to `intro_seen`, and «Попробовать» MUST persist `intro_seen = true`.

#### Scenario: Startup opens the window
- **WHEN** the app starts with or without the model and with either intro flag value
- **THEN** the window opens in the matching startup state (`download`, `welcome` or `record.preparing`) instead of exiting immediately

#### Scenario: Download progress and retry
- **WHEN** the model is missing
- **THEN** download runs in the background, progress updates in the window, failure shows the retry screen and retrying restarts the download

#### Scenario: Welcome starts recording once
- **WHEN** «Попробовать» is pressed
- **THEN** `intro_seen = true` is persisted and the session enters `record.preparing`

### Requirement: Recording wiring
Entering `record.preparing` MUST start microphone capture immediately and load the model in parallel. Early audio MUST be buffered in memory and fed to recognition in capture order; partial text MUST update the live draft through `DraftEditor`; a model load failure MUST enter `error`, and retry MUST return to `download`.

#### Scenario: Capture starts while the model loads
- **WHEN** the session enters `record.preparing`
- **THEN** microphone capture starts before the model is ready and the model loads in parallel

#### Scenario: Early audio is recognized in order
- **WHEN** speech is captured before the model becomes ready
- **THEN** the buffered audio is fed to recognition before live audio and the draft shows its words

#### Scenario: Live draft updates
- **WHEN** the recognizer reports a new cumulative partial while listening
- **THEN** the live draft updates through `DraftEditor`

#### Scenario: Model load failure and retry
- **WHEN** the model fails to load
- **THEN** the session enters `error` and retry returns to `download`

### Requirement: Finishing, cancel and privacy
Finishing MUST stop capture, flush remaining audio through recognition, apply the final text, hide the window and exit the process successfully. Cancelling MUST close the window and exit successfully without inserting text. Audio and recognized text MUST NOT be written to disk or logs, and model memory MUST be released on exit.

#### Scenario: Finishing hides the window and exits
- **WHEN** the final text is ready after Enter or Space
- **THEN** the window hides and the process exits with success

#### Scenario: Cancel exits without inserting
- **WHEN** Esc cancels the session
- **THEN** the window closes, the process exits with success and no text is inserted

#### Scenario: Nothing persisted and no stray network
- **WHEN** a recording session with recognition runs
- **THEN** no audio or transcript is written to disk or logs and no network request is made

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

### Requirement: Reliable initial focus
The app MUST keep requesting X11 keyboard focus for the popup on each tick until X11 accepts the request after the window is mapped, and MUST NOT take focus again once it has been acquired.

#### Scenario: Focus retried until the window is mapped
- **WHEN** the first focus request fails because the popup is not mapped yet
- **THEN** the app retries on later ticks and the popup gets keyboard focus once mapped

#### Scenario: Focus is not stolen back
- **WHEN** the popup already acquired focus and the user clicks another window
- **THEN** the app does not move focus back to itself on subsequent ticks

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

### Requirement: Draft follows the latest text
While recording, when the draft overflows the visible area and the view is at the end, draft updates MUST scroll the draft smoothly so the newest lines stay visible. Manual wheel scrolling up MUST pause following until the user scrolls back to the end; an empty draft MUST reset the scroll to the top.

#### Scenario: Growing draft keeps the end visible
- **WHEN** the live draft grows past the draft viewport while the view is at the end
- **THEN** the view scrolls smoothly so the newest lines remain visible

#### Scenario: Deletion keeps the end visible
- **WHEN** Backspace shortens an overflowing draft while the view is at the end
- **THEN** the view follows the new end of the draft

#### Scenario: Manual scroll pauses following
- **WHEN** the user scrolls the draft up with the mouse wheel and a new partial arrives
- **THEN** the earlier text stays in place and the view does not jump to the end

#### Scenario: Returning to the end resumes following
- **WHEN** the user scrolls the draft back to the end and the draft updates again
- **THEN** the view follows the newest lines again

#### Scenario: Empty draft resets to top
- **WHEN** the draft becomes empty
- **THEN** the draft scroll position is at the top

### Requirement: Draft overflow affordance
When the draft overflows the visible area, the record view MUST show a thin scrollbar at the right edge of the draft that reflects the current scroll position, and MUST keep bottom padding so the last line is not flush against or clipped by the Backspace hint. The scrollbar MUST be hidden when the draft fits.

#### Scenario: Scrollbar appears on overflow
- **WHEN** the draft is taller than the draft viewport
- **THEN** a thin scrollbar appears at the right edge of the draft and moves with scrolling

#### Scenario: Scrollbar hidden when draft fits
- **WHEN** the draft is shorter than the draft viewport
- **THEN** no scrollbar is shown

#### Scenario: Last line clears the Backspace hint
- **WHEN** the end of an overflowing draft is visible
- **THEN** the last line is fully visible with a gap above the Backspace hint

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

### Requirement: macOS text rendering and native chrome
On macOS the window MUST render all interface labels, headings, statuses and button captions with readable glyphs, and MUST hide the native titlebar including its close/minimize/zoom traffic-light buttons.

#### Scenario: Text is visible on macOS
- **WHEN** the window opens and displays any screen on macOS
- **THEN** every text element specified for that screen is rendered visibly

#### Scenario: Native titlebar is hidden on macOS
- **WHEN** the window opens on macOS
- **THEN** the native titlebar and its traffic-light buttons are not shown

### Requirement: Later exit action
The download progress screen and the download/model error screen MUST show a secondary «Позже» action. Activating it MUST close the app without inserting text or changing configuration, using the same cancellation path as Esc. Esc MUST keep working on those screens.

#### Scenario: Later on download progress
- **WHEN** the session is downloading the model and the download is not in error
- **THEN** the window shows a secondary «Позже» button, and clicking it closes the app

#### Scenario: Later on download failure or model error
- **WHEN** the session is in `download` with a failure or in `error`
- **THEN** the window shows «Позже» next to «Попробовать снова», and clicking it closes the app without inserting text or changing configuration

### Requirement: X11 window icon
On Linux the window MUST provide the Murlyka application icon to the X11 window manager as its window icon.

#### Scenario: Window opens on X11
- **WHEN** the window opens on Linux X11 or XWayland
- **THEN** the X11 window carries the Murlyka icon in `_NET_WM_ICON`
