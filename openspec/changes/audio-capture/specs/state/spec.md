# Spec Delta

## ADDED Requirements

### Requirement: Selected microphone persisted
`config.toml` MUST support an optional `microphone` key holding the chosen input device identifier. The key MUST default to absent (system default microphone), and files without it MUST load unchanged.

#### Scenario: Microphone choice survives reload
- **WHEN** the config is saved with a `microphone` identifier and loaded again
- **THEN** the loaded state has the same microphone identifier

#### Scenario: Old config without the key
- **WHEN** the config file has no `microphone` key
- **THEN** the loaded state has no stored microphone and the system default is used
