# Spec Delta

## MODIFIED Requirements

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
