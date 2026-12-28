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

/// Remembers focus on platforms whose window server restores it itself.
#[cfg(not(target_os = "linux"))]
#[derive(Debug)]
pub struct FocusReturn;

#[cfg(not(target_os = "linux"))]
impl FocusReturn {
    /// No-op capture for non-X11 platforms.
    pub fn capture() -> Self {
        Self
    }

    /// No-op restore for non-X11 platforms.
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
