# lifecycle Specification

## Purpose

The ordered lifecycle of one dictation session: which window states exist, which transitions are allowed, and how a session ends.

## Requirements

### Requirement: Window states
A session MUST be in exactly one of: `download`, `welcome`, `record.preparing`, `record.listening`, `finalizing`, `inserting`, `no-mic`, `error`, `closed`. `inserting` is a hidden phase while the window is not visible; there MUST NOT be "inserted" or "closed" screens.

#### Scenario: Startup without model
- **WHEN** the app starts and the model is not present
- **THEN** the session enters `download`

#### Scenario: Startup with model and intro shown
- **WHEN** the app starts, the model is verified and the intro was already shown
- **THEN** the session enters `record.preparing`

#### Scenario: Startup with model and intro not shown
- **WHEN** the app starts, the model is verified and the intro was never shown
- **THEN** the session enters `welcome`

### Requirement: Download state
In `download` the window MUST show model download progress in megabytes and percent. A download or checksum failure MUST keep the session in `download` with an explanation and a retry action. Retrying MUST continue an interrupted file from the bytes already saved instead of starting over. Leaving `download` MUST require every model file downloaded and SHA256 verified.

#### Scenario: Progress shown
- **WHEN** model files are downloading
- **THEN** the window shows downloaded megabytes and percent

#### Scenario: Failure and retry
- **WHEN** the download or checksum verification fails
- **THEN** the session stays in `download` with an error and a retry action, and an interrupted download keeps its partial file

#### Scenario: Retry resumes the interrupted file
- **WHEN** the download is retried after a failure or the app is relaunched with a partial file present
- **THEN** the incomplete file continues from the bytes already saved and only the missing bytes are downloaded

#### Scenario: Server ignores the byte range
- **WHEN** the server responds with the whole file instead of the remaining bytes
- **THEN** the partial file is replaced and the file downloads from the start without duplicating data

#### Scenario: Partial file cannot be resumed
- **WHEN** a saved partial file is longer than expected or the completed file fails SHA256 verification
- **THEN** the partial file is discarded and the file downloads again from the start, either in the same attempt for an oversized partial or on the next retry after a checksum mismatch

#### Scenario: Verified download
- **WHEN** every model file is downloaded and its SHA256 matches
- **THEN** the session leaves `download`

### Requirement: Welcome shown once
After the first successful model download the session MUST enter `welcome` with the learner phrase and a "Попробовать" action. Pressing it MUST move the session to `record.preparing`. That the intro was shown MUST persist so later launches skip `welcome`.

#### Scenario: First run welcome
- **WHEN** the first download completes with verification
- **THEN** the session enters `welcome` with the learner phrase and the "Попробовать" action

#### Scenario: Try starts recording
- **WHEN** the user presses "Попробовать"
- **THEN** the session enters `record.preparing`

#### Scenario: Welcome is not repeated
- **WHEN** the app starts later with the intro flag stored
- **THEN** `welcome` is skipped

### Requirement: Preparing and listening
`record.preparing` MUST mean audio capture is already running while the model loads, and the window MUST present it as listening (status «слушаю»). When the model is ready the session MUST move to `record.listening`. A model load failure MUST move the session to `error`.

#### Scenario: Model becomes ready
- **WHEN** the model finishes loading during recording
- **THEN** the session moves from `record.preparing` to `record.listening`

#### Scenario: Model fails to load
- **WHEN** the model cannot be loaded
- **THEN** the session moves to `error` with an explanation and a retry action

### Requirement: Empty draft does not finish
Enter or Space MUST request finishing. When the live draft is empty the session MUST stay in the current recording state and show the hint «пока пусто — скажи что-нибудь…». When the draft is non-empty the session MUST move to `finalizing`.

#### Scenario: Empty draft guard
- **WHEN** Enter or Space is pressed while the live draft is empty
- **THEN** the session stays in the recording state and shows the hint

#### Scenario: Non-empty draft finishes
- **WHEN** Enter or Space is pressed while the live draft has text
- **THEN** the session moves to `finalizing`

### Requirement: Finalizing and insertion
In `finalizing` the window MUST show «собираю слова…» and wait for the final text with no timeout. Once the final text is ready the window MUST hide (`inserting`), the text MUST be inserted, and the session MUST end in `closed`. If insertion cannot be prepared (clipboard or input simulation unavailable), the window MUST stay visible showing the insertion failure explanation and a retry action; Esc MUST still cancel.

#### Scenario: Final text ready
- **WHEN** the final text is ready in `finalizing`
- **THEN** the window hides and the session inserts the text before closing

#### Scenario: No closed screen
- **WHEN** insertion completes
- **THEN** the session is `closed` without showing an "inserted" or "closed" screen

#### Scenario: Insertion cannot be prepared
- **WHEN** the final text is ready but insertion preparation fails
- **THEN** the window stays visible with the insertion failure message and retry action instead of hiding

#### Scenario: Retry after preparation failure
- **WHEN** retry is pressed on the insertion failure screen
- **THEN** insertion is attempted again with the same final text

### Requirement: Cancel with Esc
Esc in any non-closed state MUST cancel the session: the window closes, no text is inserted, and the session ends in `closed`.

#### Scenario: Cancel while recording
- **WHEN** Esc is pressed in `record.preparing` or `record.listening`
- **THEN** the session ends in `closed` and nothing is inserted

### Requirement: No microphone
When no input device or capture permission is available the session MUST enter `no-mic` with an explanation, microphone selection and a retry action. Choosing a microphone and retrying MUST return the session to `record.preparing`.

#### Scenario: Missing microphone
- **WHEN** recording cannot start because no microphone or permission is available
- **THEN** the session enters `no-mic`

#### Scenario: Retry after choosing a microphone
- **WHEN** the user selects a microphone and retries
- **THEN** the session enters `record.preparing`

### Requirement: Error state and retry
When the model or engine fails to load the session MUST enter `error` with an explanation and a retry action. Retrying MUST move the session to `download`, which re-checks the stored model and continues.

#### Scenario: Retry from error
- **WHEN** the user presses retry in `error`
- **THEN** the session enters `download`

### Requirement: Indefinite wait and session-bound model
Waiting for Enter or Space MUST NOT time out. The model MUST be loaded for the session and released when the process exits; no resource may outlive the process.

#### Scenario: No timeout
- **WHEN** the user waits in a recording state for an arbitrarily long time
- **THEN** the session remains in that state

#### Scenario: Exit releases the model
- **WHEN** the process exits from `closed`
- **THEN** model memory is released with the process and no background process remains
