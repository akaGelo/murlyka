# Spec Delta

## ADDED Requirements

### Requirement: Later exit action
The download progress screen and the download/model error screen MUST show a secondary «Позже» action. Activating it MUST close the app without inserting text or changing configuration, using the same cancellation path as Esc. Esc MUST keep working on those screens.

#### Scenario: Later on download progress
- **WHEN** the session is downloading the model and the download is not in error
- **THEN** the window shows a secondary «Позже» button, and clicking it closes the app

#### Scenario: Later on download failure or model error
- **WHEN** the session is in `download` with a failure or in `error`
- **THEN** the window shows «Позже» next to «Попробовать снова», and clicking it closes the app without inserting text or changing configuration
