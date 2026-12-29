# Proposal

## Why

On the first-run download screen and on the download/model error screen the
window shows no visible way to leave: the error screen offers only
«Попробовать снова», and neither screen shows the Esc hint. A user who does
not want to wait for the model or cannot fix the connection feels trapped in
the popup.

## What Changes

- Add a secondary «Позже» exit button to the download progress screen.
- Add the same secondary «Позже» button next to «Попробовать снова» on the
  download-failure and model-error screen.
- Clicking «Позже» closes the app without inserting text or changing config,
  using the same cancellation path as Esc.
- Update the window specification, the interactive mockup and the manual
  checklist.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `window`: download, download-failure and error screens expose a secondary
  «Позже» exit action and its behaviour.

## Impact

- `crates/murlyka/src/window.rs`: render the button and route its click through
  the existing Escape/cancel path.
- `docs/mockup.html` and `README.md`: show the button on the download/error
  screens and document it in the manual checklist.
- `openspec/specs/window/spec.md`: requirement and scenarios for «Позже».
- No changes to the lifecycle state machine, downloader, audio, ASR, insertion
  or configuration format; no new persisted state.
