//! Best-effort keyboard focus for the override-redirect popup window.
//!
//! On X11 a `WindowKind::PopUp` window is override-redirect, so the window
//! manager never assigns it input focus. The helper calls `XSetInputFocus`
//! directly; every failure is ignored because focus is best-effort.

/// Gives the window X11 keyboard focus when the target is an X11 window.
#[cfg(target_os = "linux")]
pub fn give_keyboard_focus(window: &gpui::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, InputFocus};
    use x11rb::rust_connection::RustConnection;

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let xid = match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        RawWindowHandle::Xlib(handle) => match u32::try_from(handle.window) {
            Ok(xid) => xid,
            Err(_) => return,
        },
        _ => return,
    };
    let Ok((connection, _screen)) = RustConnection::connect(None) else {
        return;
    };
    let _ = connection.set_input_focus(InputFocus::NONE, xid, x11rb::CURRENT_TIME);
    let _ = connection.flush();
}

/// No-op on platforms whose window server assigns focus itself.
#[cfg(not(target_os = "linux"))]
pub fn give_keyboard_focus(_window: &gpui::Window) {}
