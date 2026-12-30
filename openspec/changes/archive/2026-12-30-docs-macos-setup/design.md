# Design

## Context

See `proposal.md` and the `release` spec. The README macOS hotkey section
still describes the short script variant (`open -na Murlyka.app`); on the
owner's Mac mini the working setup was a Shortcuts command with the «Открыть
приложение» action, the «Меню „Службы“» toggle, and the chord assigned in
System Settings → Keyboard → Keyboard Shortcuts → Services (`pbs.plist`
`NSServicesStatus`, `key_equivalent = "~^m"` for `⌃⌥M`). The Shortcuts
«Добавить сочетание клавиш» recorder did not store the chord at all.

## Docs layout

- `docs/macos.md` — human guide with screenshots in
  `docs/screenshots/macos/`:
  1. install commands and Gatekeeper;
  2. first run model download and the three permissions (Microphone,
     Accessibility, Input Monitoring) with System Settings paths and re-grant
     after ad-hoc updates;
  3. Shortcuts hotkey: new shortcut → «Открыть приложение» → Murlyka →
     «i» → «Меню „Службы“» → «Службы» → `⌃⌥M`;
  4. troubleshooting (Services toggle, chord typing `µ`/`ь`, modifier-only
     chords, Automator alternative);
  5. live verification table for `v0.2.4` on macOS 26.6.2, Mac mini M4.
- `docs/macos-setup.txt` — plain text for agents: shell commands, the
  CLI limits (`shortcuts` only supports `run/list/view/sign`; editing
  `Shortcuts.sqlite` is ignored by the daemon), GUI steps handed to the owner,
  and verification commands.
- Screenshots: `01-shortcuts-open-app.png`, `02-shortcuts-info.png`,
  `03-services-hotkey.png` — cropped Shortcuts editor with the «Открыть
  приложение» action, the «i» panel with «Меню „Службы“» and the chord field,
  and the Services list with «Мурлыка» and `⌃⌥M`.

## Hotkey recommendation

`⌃⌥M` (Control+Option+M) — all Control+Option chords are free in Apple's
default shortcut list, M stands for Murlyka, and it is what was verified live.
`⌥Space` is the idiomatic dictation chord (Superwhisper default) but the
Shortcuts recorder does not accept Space; the guide mentions it as a Services
alternative only.

## Verification

Live on the Mac mini (Apple M4, macOS 26.6.2, arm64, `v0.2.4`): install from
the GitHub release with SHA256, `codesign`, `--version`, window text and no
native titlebar, download screen «Позже», model download (259 MB), microphone
capture and live draft, `⌃⌥M` hotkey launch via Shortcuts + Services. Paste via
Enter, Esc focus return and terminal paste remain to be verified.
