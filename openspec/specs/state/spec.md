# state Specification

## Purpose

Persistent per-user state across launches in a single TOML file: its OS location, defaults, safe atomic writes and the one-time intro flag.

## Requirements

### Requirement: Config file location
User state MUST be stored in `<config_dir>/config.toml`: `$XDG_CONFIG_HOME/murlyka/config.toml` or `~/.config/murlyka/config.toml` on Linux, `~/Library/Application Support/murlyka/config.toml` on macOS and `%APPDATA%\murlyka\config.toml` on Windows.

#### Scenario: Per-OS config path
- **WHEN** the config path is resolved on Linux, macOS or Windows
- **THEN** it is the respective OS config directory followed by `config.toml`

### Requirement: TOML format and defaults
The config MUST be TOML without secrets. A missing config file MUST behave as defaults with `intro_seen = false`. A malformed config file MUST produce a clear error and MUST NOT be silently overwritten.

#### Scenario: Missing file uses defaults
- **WHEN** no config file exists
- **THEN** the loaded state has `intro_seen = false`

#### Scenario: Malformed file is an error
- **WHEN** the config file is not valid TOML
- **THEN** loading fails with an error and the existing file remains untouched

### Requirement: Atomic writes
Every config write MUST go through a temporary file in the same directory followed by a rename. An interrupted write MUST NOT corrupt or truncate an existing config.

#### Scenario: Write replaces the file atomically
- **WHEN** the config is saved
- **THEN** the old file is replaced by a complete valid TOML file and no temporary file remains

### Requirement: Intro flag persisted once
`intro_seen` MUST be persisted as true once the user leaves the welcome screen via "Попробовать", so later launches skip `welcome`. While `intro_seen` is false and the model is present, the session starts in `welcome`.

#### Scenario: Flag survives reload
- **WHEN** the config is saved with `intro_seen = true` and loaded again
- **THEN** the loaded state has `intro_seen = true`

### Requirement: Selected microphone persisted
`config.toml` MUST support an optional `microphone` key holding the chosen input device identifier. The key MUST default to absent (system default microphone), and files without it MUST load unchanged.

#### Scenario: Microphone choice survives reload
- **WHEN** the config is saved with a `microphone` identifier and loaded again
- **THEN** the loaded state has the same microphone identifier

#### Scenario: Old config without the key
- **WHEN** the config file has no `microphone` key
- **THEN** the loaded state has no stored microphone and the system default is used
