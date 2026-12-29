# Spec Delta

## ADDED Requirements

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
