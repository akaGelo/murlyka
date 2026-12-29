# Design

## Context

See `proposal.md` and the `window` spec. The app already opens a 408×468 GPUI
window with `WindowDecorations::Client` and a transparent titlebar, but macOS
did not render text and still showed the native traffic lights.

## Root cause

1. `gpui_platform` 0.3.0 selects the macOS text backend at compile time. Without
   the `font-kit` feature, `gpui_platform_macos` uses `NoopTextSystem`: layout
   and metrics succeed, but font discovery sees no installed families and every
   glyph rasterizes empty. The build is silent, so this looks like a renderer
   bug. Adding `features = ["x11", "font-kit"]` enables the real CoreText/font-kit
   backend; `x11` remains a no-op on macOS (upstream issue #144).
2. GPUI's macOS backend always includes `NSWindowStyleMask::Titled`, so the
   standard traffic-light buttons stay visible even with a transparent
   full-size content view. The macOS-only
   `Window::set_native_titlebar_visibility(false)` hides the native titlebar
   container.

## Changes

- `Cargo.toml`: enable `gpui_platform` feature `font-kit` alongside `x11`.
- `crates/murlyka/src/window.rs`: call `window.set_native_titlebar_visibility(false)`
  under `#[cfg(target_os = "macos")]` in the `open_window` closure.

## Alternatives

- Enable `runtime_shaders` in the repository: not needed for production (CI
  macOS runners compile Metal shaders) and only a local workaround for a Mac
  without the Metal Toolchain.
- Move traffic lights off-screen with `set_traffic_light_position`: keeps the
  native titlebar and drag area; hiding the titlebar container is the supported
  API for custom chrome.

## Verification

Built locally on the owner's arm64 Mac mini with Rust 1.100.1 (debug build with
`sherpa` dylibs from the v0.2.2 archive and temporary `runtime_shaders` only in
the Mac build copy). Owner visually confirmed on the Mac that text is present
and the traffic-light buttons are gone; microphone recording then produced
recognized draft text. Linux gates run on the source workstation.
