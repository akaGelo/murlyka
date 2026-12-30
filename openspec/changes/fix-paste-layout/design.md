# Design

## Root cause

`enigo` 0.6.1 maps `Key::Unicode('v')` through the active keyboard layout on
macOS (`get_layoutdependent_keycode`) and Windows (`VkKeyScanExW`):

- macOS returns keycode 0 when no key produces `v`; on the Russian layout key
  9 (ANSI V) produces `м`, so the paste click landed on keycode 0 (ANSI A) and
  Cmd+A selected all text in Terminal and other apps. Confirmed on the Mac
  mini with a UCKeyTranslate probe (`v keycodes=[]`, key 9 → `м`, key 0 → `ф`)
  and a live Terminal paste.
- Windows fails the character lookup and falls back to a Unicode character
  event (`KEYEVENTF_UNICODE`), which is not a `VK_V` key press, so Ctrl+V does
  not paste. Not yet tested live on Windows; verified from `enigo` source.

## Change

`crates/murlyka/src/insert.rs`:

```rust
#[cfg(target_os = "macos")]
const MACOS_ANSI_V_KEYCODE: u32 = 9;
#[cfg(target_os = "windows")]
const WINDOWS_VK_V: u32 = 0x56;

fn paste_key() -> Key {
    #[cfg(target_os = "macos")]
    {
        Key::Other(MACOS_ANSI_V_KEYCODE)
    }
    #[cfg(target_os = "windows")]
    {
        Key::Other(WINDOWS_VK_V)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Key::Unicode('v')
    }
}
```

`run_paste_sequence` clicks `paste_key()` instead of `Key::Unicode('v')`.
On macOS `Key::Other(9)` maps directly to `CGKeyCode` 9 in `enigo`, and
macOS matches the Cmd+V menu shortcut by physical keycode, so it works under
the Russian layout. On Windows `Key::Other(0x56)` maps to `VIRTUAL_KEY(0x56)`
(`VK_V`), so Ctrl+V works under the Russian layout. Linux keeps
`Key::Unicode('v')` (X11 `v` keysym resolves to the V key across layout
groups).

## Trade-off

Latin regional layouts that move letters (for example Dvorak) are not covered:
keycode 9 is not the `v` key there, and Cmd/Ctrl+that key is a different
shortcut. Supporting them would require reading the active layout at runtime;
the common non-Latin case (Russian) is fixed first.

## Tests

- `paste_key_matches_platform` asserts `Key::Other(9)` on macOS,
  `Key::Other(0x56)` on Windows and `Key::Unicode('v')` elsewhere.
- Existing paste sequence tests use `paste_key()`.

## Verification

CI runs the platform tests on macOS and Windows; gates pass locally on Linux.
Live verification: macOS after installing the next release (paste into
Terminal and TextEdit under the Russian layout should insert text, not select
all); Windows live check is planned when a borrowed laptop is available.
