# audio Specification

## Purpose

Microphone capture for a dictation session: device listing and choice, conversion to mono 16 kHz audio for recognition, early buffering and failure handling.

## Requirements

### Requirement: Capture in 16 kHz mono
Microphone audio MUST be converted to mono 16 kHz f32 PCM for recognition, regardless of the device's native sample rate, channel count or sample encoding. Capture MUST start as soon as the session enters `record.preparing`, before the model is ready.

#### Scenario: Any device format converts to 16 kHz mono
- **WHEN** capture starts on a device with any supported rate, channel count or encoding
- **THEN** the delivered samples are mono 16 kHz f32

#### Scenario: Recording starts while the model loads
- **WHEN** the session enters `record.preparing`
- **THEN** capture starts immediately while the model is still loading

### Requirement: Device list uses system names
The microphone list MUST show input device names exactly as the operating system reports them, without renaming. When several devices share a name or a device name is empty, every ambiguous entry MUST be distinguished with a minimal system identifier. The system default input device MUST be marked.

#### Scenario: Unique names shown as-is
- **WHEN** input devices have unique non-empty names
- **THEN** each entry shows the OS name unchanged

#### Scenario: Duplicate or empty names are disambiguated
- **WHEN** two devices share a name or a device name is empty
- **THEN** each affected entry includes its minimal system device identifier

#### Scenario: Default device marked
- **WHEN** the system has a default input device
- **THEN** its entry is marked as the default

### Requirement: Stored microphone choice
Capture MUST use the microphone identifier stored in `config.toml` when that device exists. When no choice is stored, or the stored device is not available, capture MUST use the system default input device.

#### Scenario: Stored device is used
- **WHEN** the stored microphone identifier matches an available input device
- **THEN** capture opens that device

#### Scenario: Missing or stale choice falls back
- **WHEN** no microphone is stored or the stored device is gone
- **THEN** capture opens the system default input device

### Requirement: Early audio is buffered
PCM captured before the recognizer is ready MUST be buffered in memory and delivered in order once it is ready, so the first words are not lost. Captured audio MUST NOT be written to disk.

#### Scenario: Early speech survives model load
- **WHEN** the user speaks while the model is loading
- **THEN** the buffered samples are delivered to the recognizer in order after it becomes ready

#### Scenario: No audio files on disk
- **WHEN** a recording session runs
- **THEN** no audio file is created on disk

### Requirement: Capture failures surface as no-mic
When no input device exists, capture permission is denied, or the stream cannot start, the app MUST report the `no-mic` condition with an explanation instead of crashing. Choosing a microphone and retrying MUST restart capture.

#### Scenario: No input device
- **WHEN** capture starts and the system has no input device
- **THEN** the session enters `no-mic`

#### Scenario: Permission or device error
- **WHEN** the stream cannot start because access is denied or the device is unavailable
- **THEN** the session enters `no-mic` and the app keeps running

#### Scenario: Retry after choosing a microphone
- **WHEN** the user selects a microphone and retries capture
- **THEN** capture starts again for the chosen device

### Requirement: Voice level for recording animation
Capture MUST compute a smoothed voice level from 0 for silence to 1 for loud speech from the same 16 kHz mono samples delivered to recognition and expose the current level in memory while recording. It MUST NOT open another capture stream, write level history or audio to disk, or log or send it over the network.

#### Scenario: Speech raises the level
- **WHEN** microphone samples contain speech above the silence threshold
- **THEN** the exposed voice level rises while speech continues

#### Scenario: Silence lowers the level
- **WHEN** captured samples are silent for a short time
- **THEN** the exposed voice level decays toward zero

#### Scenario: Single stream and no persistence
- **WHEN** the voice level is computed during recording
- **THEN** the same capture stream feeds recognition and no level history or audio is written to disk, logged or sent over the network

#### Scenario: Capture restart resets the level
- **WHEN** capture stops or restarts because of a microphone change
- **THEN** the exposed voice level resets so stale level cannot keep the face active
