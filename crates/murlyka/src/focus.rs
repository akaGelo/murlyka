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
}

#[cfg(target_os = "linux")]
impl FocusReturn {
    /// Captures the currently focused X11 window, ignoring none, pointer root
    /// and errors.
    pub fn capture() -> Self {
        use x11rb::protocol::xproto::ConnectionExt;
        use x11rb::rust_connection::RustConnection;

        let saved = RustConnection::connect(None)
            .ok()
            .and_then(|(connection, _screen)| {
                connection
                    .get_input_focus()
                    .ok()?
                    .reply()
                    .ok()
                    .and_then(|reply| restorable_focus(reply.focus))
            });
        Self { saved }
    }

    /// Restores the saved window focus, falling back to pointer root when the
    /// saved window is gone or no focus was captured.
    pub fn restore(self) {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, InputFocus};
        use x11rb::rust_connection::RustConnection;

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

/// Remembers the Win32 window that had the foreground before the popup took it.
#[cfg(target_os = "windows")]
#[derive(Debug)]
pub struct FocusReturn {
    saved: Option<isize>,
}

#[cfg(target_os = "windows")]
impl FocusReturn {
    /// Captures the current foreground window, ignoring a null handle.
    pub fn capture() -> Self {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

        // SAFETY: GetForegroundWindow has no preconditions and returns a null
        // handle when no window is in the foreground.
        let hwnd = unsafe { GetForegroundWindow() };
        Self {
            saved: (!hwnd.is_null()).then_some(hwnd as isize),
        }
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
}

#[cfg(target_os = "macos")]
impl FocusReturn {
    /// Captures the process id of the frontmost application.
    pub fn capture() -> Self {
        use objc2_app_kit::NSWorkspace;

        let pid = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier());
        Self {
            pid: pid.filter(|pid| *pid >= 0),
        }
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
}
