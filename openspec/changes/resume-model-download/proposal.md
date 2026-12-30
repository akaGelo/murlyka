# Proposal

## Why

Model files download from a single pinned Hugging Face URL, and connections in
Russia get cut after roughly 13 MB. Today a failed attempt deletes the `.part`
file, so pressing «Попробовать снова» or relaunching starts the 241 MB file
from zero and the download can never finish.

## What Changes

- Keep `<name>.part` files on download failures and app restarts; resume each
  file with an HTTP `Range` request from the bytes already saved.
- Delete a `.part` file only when it cannot be resumed (longer than the
  expected size, or a checksum mismatch); if the server ignores `Range` and
  answers `200`, truncate the `.part` file and write from the start.
- Count the bytes already present in `.part` in the progress shown to the user
  and keep progress monotonic while appending.
- Verify size and SHA256 of the complete file before renaming it into place,
  as before.
- Update the lifecycle spec: retrying continues an interrupted download rather
  than restarting it.

Out of scope: mirrors and alternate hosts, automatic retry loops or backoff,
parallel range requests, UI changes, new settings or persisted state.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `lifecycle`: a failed download keeps its partial file, and retrying (or the
  next launch) continues from the saved bytes.

## Impact

- `crates/murlyka/src/model_store.rs`: keep `.part` files, add `Range`
  requests and handle `206`/`200`/`416` responses.
- `openspec/specs/lifecycle/spec.md`: download retry requirement and scenario.
- No changes to the window state machine, UI, URL list, verification rules or
  configuration.
