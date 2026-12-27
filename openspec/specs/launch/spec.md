# launch Specification

## Purpose

Starting `murlyka` from an OS-level hotkey: one native binary per OS, one active session per user, and one dictation per process.

## Requirements

### Requirement: Single binary started by an OS hotkey
`murlyka` MUST ship as a single native binary per OS. A dictation session MUST be started by a hotkey configured in the operating system; the application MUST NOT register global keyboard hooks and MUST NOT run a tray icon or background daemon.

#### Scenario: Hotkey launches one session
- **WHEN** the user presses the OS hotkey bound to `murlyka`
- **THEN** one `murlyka` process starts and owns a single dictation session

#### Scenario: No background presence after exit
- **WHEN** the dictation session ends
- **THEN** the process exits and no tray icon, daemon or hotkey registration remains

### Requirement: One active instance per user
At most one `murlyka` process per operating-system user MUST hold a session. A second launch while a session is active MUST exit immediately with a success status and MUST NOT modify the active session, its window or the clipboard.

#### Scenario: Second launch exits
- **WHEN** a session is active and `murlyka` is launched again
- **THEN** the new process exits immediately with status 0 and the active session continues unchanged

#### Scenario: Lock released after exit
- **WHEN** the active session process exits
- **THEN** the next launch acquires the instance lock and starts a new session

### Requirement: One dictation per process
Each `murlyka` launch MUST serve exactly one dictation session. When the session ends, by insertion or cancellation, the process MUST terminate.

#### Scenario: Finish leads to exit
- **WHEN** the user finishes dictation and insertion completes
- **THEN** the process exits with success

#### Scenario: Cancel leads to exit
- **WHEN** the user cancels the session
- **THEN** the process exits without inserting text

### Requirement: Version output
`murlyka --version` MUST print the application version and exit successfully. It MUST NOT open a window, take the instance lock or require any user directory.

#### Scenario: Version flag
- **WHEN** `murlyka --version` is run, even while another session is active
- **THEN** it prints the version and exits with status 0
