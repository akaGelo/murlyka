# Spec Delta

## ADDED Requirements

### Requirement: macOS text rendering and native chrome
On macOS the window MUST render all interface labels, headings, statuses and button captions with readable glyphs, and MUST hide the native titlebar including its close/minimize/zoom traffic-light buttons.

#### Scenario: Text is visible on macOS
- **WHEN** the window opens and displays any screen on macOS
- **THEN** every text element specified for that screen is rendered visibly

#### Scenario: Native titlebar is hidden on macOS
- **WHEN** the window opens on macOS
- **THEN** the native titlebar and its traffic-light buttons are not shown
