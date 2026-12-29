# Spec Delta

## MODIFIED Requirements

### Requirement: Preparing and listening
`record.preparing` MUST mean audio capture is already running while the model loads, and the window MUST present it as listening (status «слушаю»). When the model is ready the session MUST move to `record.listening`. A model load failure MUST move the session to `error`.

#### Scenario: Model becomes ready
- **WHEN** the model finishes loading during recording
- **THEN** the session moves from `record.preparing` to `record.listening`

#### Scenario: Model fails to load
- **WHEN** the model cannot be loaded
- **THEN** the session moves to `error` with an explanation and a retry action
