//! Best-effort keyboard focus and focus restoration for the override-redirect
//! popup window.
//!
//! On X11 a `WindowKind::PopUp` window is override-redirect, so the window
//! manager never assigns it input focus. The helpers call `XSetInputFocus`
//! directly and restore the previously focused window when the popup closes.

/// X11 special focus value for the root window under the pointer.
#[cfg(target_os = "linux")]
const POINTER_ROOT_FOCUS: u32 = 1;

/// Remembers the X11 window that had input focus before the popup took it.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct FocusReturn {
    saved: Option<u32>,
    terminal: bool,
    restore_focus: bool,
}

#[cfg(target_os = "linux")]
impl FocusReturn {
    /// Captures the currently focused X11 window, ignoring none, pointer root
    /// and errors, and classifies its `WM_CLASS` best-effort.
    pub fn capture() -> Self {
        Self::capture_with_wayland_display(std::env::var_os("WAYLAND_DISPLAY").as_deref())
    }

    fn capture_with_wayland_display(wayland_display: Option<&std::ffi::OsStr>) -> Self {
        use x11rb::protocol::xproto::ConnectionExt;
        use x11rb::rust_connection::RustConnection;

        let restore_focus = restores_x11_focus(wayland_display);
        if !restore_focus {
            return Self {
                saved: None,
                terminal: false,
                restore_focus,
            };
        }
        let mut saved = None;
        let mut terminal = false;
        if let Ok((connection, _screen)) = RustConnection::connect(None) {
            saved = connection
                .get_input_focus()
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .and_then(|reply| restorable_focus(reply.focus));
            if let Some(xid) = saved {
                terminal = is_terminal_window(&connection, xid);
            }
        }
        Self {
            saved,
            terminal,
            restore_focus,
        }
    }

    /// Returns whether the remembered window looks like a terminal.
    pub fn is_terminal(&self) -> bool {
        self.terminal
    }

    /// Restores the saved window focus, falling back to pointer root when the
    /// saved window is gone or no focus was captured.
    ///
    /// In a Wayland session the compositor returns focus when the popup
    /// closes, so X11 focus is left untouched.
    pub fn restore(self) {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, InputFocus};
        use x11rb::rust_connection::RustConnection;

        if !self.restore_focus {
            return;
        }
        let Ok((connection, _screen)) = RustConnection::connect(None) else {
            return;
        };
        if let Some(saved) = self.saved {
            let restored = connection
                .set_input_focus(InputFocus::POINTER_ROOT, saved, x11rb::CURRENT_TIME)
                .is_ok_and(|cookie| cookie.check().is_ok());
            let _ = connection.flush();
            if restored {
                return;
            }
        }
        if let Ok(cookie) = connection.set_input_focus(
            InputFocus::POINTER_ROOT,
            POINTER_ROOT_FOCUS,
            x11rb::CURRENT_TIME,
        ) {
            let _ = cookie.check();
        }
        let _ = connection.flush();
    }
}

/// Filters X11 focus values that are not a real window to restore.
#[cfg(target_os = "linux")]
fn restorable_focus(focus: u32) -> Option<u32> {
    (focus != x11rb::NONE && focus != POINTER_ROOT_FOCUS).then_some(focus)
}

/// Whether the app saves and restores X11 focus: not in a Wayland session,
/// where the compositor returns focus when the popup closes.
#[cfg(target_os = "linux")]
fn restores_x11_focus(wayland_display: Option<&std::ffi::OsStr>) -> bool {
    !crate::wayland::is_wayland_session_from(wayland_display)
}

/// Best-effort check of an X11 window's `WM_CLASS` values for a terminal.
#[cfg(target_os = "linux")]
fn is_terminal_window(connection: &x11rb::rust_connection::RustConnection, window: u32) -> bool {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    let Some(reply) = connection
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    wm_class_is_terminal(&reply.value)
}

/// Checks the NUL-separated X11 `WM_CLASS` values for a terminal identifier.
#[cfg(target_os = "linux")]
fn wm_class_is_terminal(value: &[u8]) -> bool {
    use murlyka_core::insert::is_terminal_identifier;

    value
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .any(|part| is_terminal_identifier(&String::from_utf8_lossy(part)))
}

/// Remembers the Win32 window that had the foreground before the popup took it.
#[cfg(target_os = "windows")]
#[derive(Debug)]
pub struct FocusReturn {
    saved: Option<isize>,
    terminal: bool,
}

#[cfg(target_os = "windows")]
impl FocusReturn {
    /// Captures the current foreground window, ignoring a null handle, and
    /// classifies its window class name best-effort.
    pub fn capture() -> Self {
        use murlyka_core::insert::is_terminal_identifier;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

        // SAFETY: GetForegroundWindow has no preconditions and returns a null
        // handle when no window is in the foreground.
        let hwnd = unsafe { GetForegroundWindow() };
        let saved = (!hwnd.is_null()).then_some(hwnd as isize);
        let terminal = if saved.is_some() {
            let mut buffer = [0u16; 256];
            // SAFETY: `hwnd` is a non-null window handle returned above and
            // `buffer` is a valid writable array of `buffer.len()` UTF-16
            // code units; GetClassNameW writes at most that many units and
            // returns the length written, or a non-positive value on failure.
            let written = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
            let len = usize::try_from(written).map_or(0, |len| len.min(buffer.len()));
            len > 0 && is_terminal_identifier(&String::from_utf16_lossy(&buffer[..len]))
        } else {
            false
        };
        Self { saved, terminal }
    }

    /// Returns whether the remembered window looks like a terminal.
    pub fn is_terminal(&self) -> bool {
        self.terminal
    }

    /// Restores the saved window if it still exists; a vanished target is ignored.
    pub fn restore(self) {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};

        let Some(saved) = self.saved else {
            return;
        };
        let hwnd = saved as HWND;
        // SAFETY: Both calls accept any window handle and report failure for a
        // destroyed window without dereferencing it.
        unsafe {
            if IsWindow(hwnd) != 0 {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

/// Remembers the macOS application that was frontmost before the popup.
#[cfg(target_os = "macos")]
#[derive(Debug)]
pub struct FocusReturn {
    pid: Option<i32>,
    terminal: bool,
}

#[cfg(target_os = "macos")]
impl FocusReturn {
    /// Captures the process id of the frontmost application and classifies its
    /// bundle identifier and localized name best-effort.
    pub fn capture() -> Self {
        use murlyka_core::insert::is_terminal_identifier;
        use objc2_app_kit::NSWorkspace;

        let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return Self {
                pid: None,
                terminal: false,
            };
        };
        let pid = app.processIdentifier();
        let terminal = [
            app.bundleIdentifier().map(|value| value.to_string()),
            app.localizedName().map(|value| value.to_string()),
        ]
        .into_iter()
        .flatten()
        .any(|identifier| is_terminal_identifier(&identifier));
        Self {
            pid: (pid >= 0).then_some(pid),
            terminal,
        }
    }

    /// Returns whether the remembered application looks like a terminal.
    pub fn is_terminal(&self) -> bool {
        self.terminal
    }

    /// Reactivates the saved application if it is still running.
    pub fn restore(self) {
        use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

        let Some(pid) = self.pid else {
            return;
        };
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            let _ = app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}

/// Remembers focus on platforms whose window server restores it itself.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
#[derive(Debug)]
pub struct FocusReturn;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
impl FocusReturn {
    /// No-op capture for platforms without a focus adapter.
    pub fn capture() -> Self {
        Self
    }

    /// No-op restore for platforms without a focus adapter.
    pub fn restore(self) {}

    /// Unknown targets keep the default paste shortcut.
    pub fn is_terminal(&self) -> bool {
        false
    }
}

/// Gives the window X11 keyboard focus when the target is an X11 window.
///
/// Returns `true` when focus was accepted or the window is not an X11 window;
/// returns `false` when X11 rejected the request, for example because the
/// window is not mapped yet.
#[cfg(target_os = "linux")]
pub fn give_keyboard_focus(window: &gpui::Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, InputFocus};
    use x11rb::rust_connection::RustConnection;

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return true;
    };
    let xid = match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        RawWindowHandle::Xlib(handle) => match u32::try_from(handle.window) {
            Ok(xid) => xid,
            Err(_) => return true,
        },
        _ => return true,
    };
    let Ok((connection, _screen)) = RustConnection::connect(None) else {
        return false;
    };
    let accepted = connection
        .set_input_focus(InputFocus::POINTER_ROOT, xid, x11rb::CURRENT_TIME)
        .is_ok_and(|cookie| cookie.check().is_ok());
    let _ = connection.flush();
    accepted
}

/// No-op on platforms whose window server assigns focus itself.
#[cfg(not(target_os = "linux"))]
pub fn give_keyboard_focus(_window: &gpui::Window) -> bool {
    true
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn restorable_focus_ignores_none_and_pointer_root() {
        assert_eq!(restorable_focus(0), None);
        assert_eq!(restorable_focus(POINTER_ROOT_FOCUS), None);
        assert_eq!(restorable_focus(6291468), Some(6291468));
    }

    #[test]
    fn wayland_session_skips_x11_focus_restore() {
        let wayland = std::ffi::OsStr::new("wayland-0");
        assert!(!restores_x11_focus(Some(wayland)));
        assert!(restores_x11_focus(None));
        assert!(restores_x11_focus(Some(std::ffi::OsStr::new(""))));
    }

    #[test]
    fn wayland_capture_saves_no_window_and_no_terminal() {
        let focus =
            FocusReturn::capture_with_wayland_display(Some(std::ffi::OsStr::new("wayland-0")));
        assert!(!focus.restore_focus);
        assert_eq!(focus.saved, None);
        assert!(!focus.is_terminal());
    }

    #[test]
    fn wm_class_is_terminal_matches_nul_separated_identifiers() {
        assert!(wm_class_is_terminal(b"herdr-app\0Herdr\0"));
        assert!(wm_class_is_terminal(b"kitty\0kitty\0"));
        assert!(wm_class_is_terminal(b"herdr-app\0H\xff\0"));
        assert!(!wm_class_is_terminal(b"gedit\0Gedit\0"));
        assert!(!wm_class_is_terminal(b""));
    }
}
