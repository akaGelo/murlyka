# Proposal

## Why

The macOS release is now tested live, and the real setup differs from the
README: the hotkey is made in Shortcuts with the «Открыть приложение» action,
the «Меню „Службы“» toggle is required, the Shortcuts «Добавить сочетание
клавиш» field may not record the chord, and macOS asks for Microphone,
Accessibility and Input Monitoring permissions on first use. Readers and agents
installing the app need a tested macOS guide with screenshots and a plain-text
version.

## What Changes

- Add `docs/macos.md`: detailed macOS guide — install, first-run model and
  permissions, Shortcuts «Открыть приложение» hotkey with screenshots,
  troubleshooting, and what was verified live on the Mac mini.
- Add `docs/macos-setup.txt`: concise text-only version for agents — shell
  commands, GUI steps for the owner, and verification commands.
- `README.md`: link both docs, update the macOS hotkey section to the tested
  Shortcuts «Открыть приложение» + «Службы» path with recommended `⌃⌥M` and
  the `open -na` shell alternative, describe permission prompts, and update the
  platform verification and manual checklist.
- `release` spec: updated README and macOS guidance requirements with the
  guide links, Shortcuts launch and permissions re-grant.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `release`: Russian README with visuals links the macOS guide; unsigned macOS
  guidance covers Shortcuts «Открыть приложение» / `open -na`, the Services
  hotkey and TCC re-grant; a macOS setup guide requirement is added.

## Impact

- `docs/macos.md`, `docs/macos-setup.txt`, `docs/screenshots/macos/*`.
- `README.md` macOS install and hotkey sections, platform verification table
  and manual checklist.
- `openspec/specs/release/spec.md` via the change delta.
- No app code or runtime behaviour changes.
