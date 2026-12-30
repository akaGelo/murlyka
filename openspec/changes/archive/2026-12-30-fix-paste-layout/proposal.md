# Proposal

## Why

Under a non-Latin keyboard layout (for example Russian) insertion broke on
macOS: `enigo` resolves `Key::Unicode('v')` through the active layout and,
finding no `v`, falls back to keycode 0 (the A key), so the target app
selected all text instead of pasting. Reproduced on the owner's Mac mini with
the Russian layout. On Windows `enigo` has the same layout lookup
(`VkKeyScanExW`): with Russian layout it fails and sends a Unicode character
instead of `VK_V`, so Ctrl+V is not recognised as paste.

## What Changes

- Send the paste key as a physical key code layout independently: macOS uses
  the ANSI V keycode (`Key::Other(9)`), Windows uses `VK_V`
  (`Key::Other(0x56)`), Linux keeps `Key::Unicode('v')` (X11 keysym).
- Add unit tests for the platform paste key and keep the existing paste
  sequence tests using the shared key helper.
- Add an `insert` spec requirement that the paste shortcut is layout
  independent for non-Latin layouts on macOS and Windows.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `insert`: new requirement that macOS and Windows send the physical V key so
  paste works under non-Latin keyboard layouts.

## Impact

- `crates/murlyka/src/insert.rs`: `paste_key()` helper with macOS/Windows
  keycodes, updated tests.
- `openspec/specs/insert/spec.md`: layout-independent paste requirement.
- No changes to lifecycle, clipboard ordering, Wayland or Linux behavior.
