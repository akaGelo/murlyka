# Proposal

## Why

On macOS the v0.2.2 release window renders icons, buttons and artwork but no
text at all, and it shows the native titlebar with traffic-light buttons over
the popup. The app is unusable visually on macOS even though the same code
renders correctly on Linux and Windows.

## What Changes

- Enable GPUI's `font-kit` text system on macOS so installed system fonts are
  discovered and glyphs actually rasterize.
- Hide the native macOS titlebar (including close/minimize/zoom buttons) when
  the dictation window opens, matching the undecorated popup other platforms
  already get.
- Update the window specification with explicit macOS text and chrome
  requirements.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `window`: on macOS all interface text must render and the native titlebar
  with traffic-light buttons must stay hidden.

## Impact

- `Cargo.toml`: add the `font-kit` feature to `gpui_platform`.
- `crates/murlyka/src/window.rs`: call `set_native_titlebar_visibility(false)`
  on macOS when opening the window.
- `openspec/specs/window/spec.md`: macOS text rendering and hidden native
  titlebar requirement.
- No changes to session state, download, audio, ASR, insertion or Linux/Windows
  behaviour.
