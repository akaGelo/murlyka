//! Wayland session detection and the xdg-desktop-portal RemoteDesktop client
//! used to paste into Wayland-native windows.

use std::ffi::OsStr;

#[cfg(any(target_os = "linux", test))]
use murlyka_core::insert::InsertError;
#[cfg(any(target_os = "linux", test))]
use murlyka_core::state::PasteShortcut;

/// evdev keycode of Left Ctrl.
#[cfg(any(target_os = "linux", test))]
const KEY_LEFTCTRL: i32 = 29;
/// evdev keycode of Left Shift.
#[cfg(any(target_os = "linux", test))]
const KEY_LEFTSHIFT: i32 = 42;
/// evdev keycode of the letter V.
#[cfg(any(target_os = "linux", test))]
const KEY_V: i32 = 47;

/// Returns whether `WAYLAND_DISPLAY` denotes a Wayland session.
#[must_use]
pub(crate) fn is_wayland_session_from(wayland_display: Option<&OsStr>) -> bool {
    wayland_display.is_some_and(|value| !value.is_empty())
}

/// Detects a Wayland session from the process environment.
#[must_use]
pub(crate) fn is_wayland_session() -> bool {
    is_wayland_session_from(std::env::var_os("WAYLAND_DISPLAY").as_deref())
}

/// One virtual-keyboard key notification sent to the portal.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KeyStep {
    /// evdev keycode.
    code: i32,
    /// `true` presses the key, `false` releases it.
    pressed: bool,
}

/// Returns the ordered key notifications for `shortcut`:
/// modifiers are pressed in order, V is pressed and released, and the
/// modifiers are released in reverse order.
#[cfg(any(target_os = "linux", test))]
#[must_use]
fn keycode_steps(shortcut: PasteShortcut) -> Vec<KeyStep> {
    let modifiers: &[i32] = match shortcut {
        PasteShortcut::CtrlV => &[KEY_LEFTCTRL],
        PasteShortcut::CtrlShiftV => &[KEY_LEFTCTRL, KEY_LEFTSHIFT],
    };
    let mut steps = Vec::with_capacity(modifiers.len() * 2 + 2);
    steps.extend(modifiers.iter().map(|&code| KeyStep {
        code,
        pressed: true,
    }));
    steps.push(KeyStep {
        code: KEY_V,
        pressed: true,
    });
    steps.push(KeyStep {
        code: KEY_V,
        pressed: false,
    });
    steps.extend(modifiers.iter().rev().map(|&code| KeyStep {
        code,
        pressed: false,
    }));
    steps
}

/// Sends the ordered key notifications, releasing already-pressed keys
/// best-effort on any failure, and maps a failed sequence to
/// [`InsertError::PasteFailed`].
#[cfg(any(target_os = "linux", test))]
fn run_key_sequence(
    steps: &[KeyStep],
    mut notify: impl FnMut(i32, bool) -> bool,
) -> Result<(), InsertError> {
    let mut pressed: Vec<i32> = Vec::new();
    let mut failed = false;
    for &KeyStep {
        code,
        pressed: down,
    } in steps
    {
        if !notify(code, down) {
            failed = true;
            if down {
                break;
            }
            continue;
        }
        if down {
            pressed.push(code);
        } else {
            pressed.retain(|held| *held != code);
        }
    }
    for code in pressed.into_iter().rev() {
        let _ = notify(code, false);
    }
    if failed {
        Err(InsertError::PasteFailed)
    } else {
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod portal {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::Duration;

    use murlyka_core::insert::InsertError;
    use murlyka_core::state::PasteShortcut;
    use zbus::MatchRule;
    use zbus::blocking::connection::Builder as ConnectionBuilder;
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::message::Type as MessageType;
    use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

    use super::{keycode_steps, run_key_sequence};

    const PORTAL_DEST: &str = "org.freedesktop.portal.Desktop";
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
    const REMOTE_DESKTOP_IFACE: &str = "org.freedesktop.portal.RemoteDesktop";
    const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";
    const SESSION_IFACE: &str = "org.freedesktop.portal.Session";
    const INTROSPECT_IFACE: &str = "org.freedesktop.DBus.Introspectable";
    /// `RemoteDesktop.DeviceType` keyboard bit.
    const KEYBOARD_DEVICE_TYPE: u32 = 1;
    /// `RemoteDesktop.PersistMode` persistent restore token.
    const PERSIST_MODE_FOREVER: u32 = 2;

    /// Why a RemoteDesktop portal session could not be prepared or used.
    #[derive(Debug, thiserror::Error)]
    pub enum PortalError {
        /// The session's portal does not expose the RemoteDesktop interface.
        #[error("RemoteDesktop portal interface is unavailable")]
        InterfaceUnavailable,
        /// The portal declined the session or returned an invalid response.
        #[error("RemoteDesktop session was declined or failed")]
        SessionFailed,
        /// The portal answered a request with a non-zero response code.
        #[error("RemoteDesktop request failed with response code {0}")]
        ResponseFailed(u32),
        /// A D-Bus or protocol error.
        #[error("RemoteDesktop portal: {0}")]
        Portal(#[from] zbus::Error),
    }

    /// Persistent RemoteDesktop keyboard session of the portal.
    pub struct WaylandSession {
        connection: Connection,
        session_path: OwnedObjectPath,
        closed: AtomicBool,
    }

    impl WaylandSession {
        /// Creates a keyboard session, reusing `restore_token` when present.
        ///
        /// Waits for the portal consent dialog when it is shown. Calls
        /// `on_restore_token` with the token returned by `Start` only when it
        /// differs from `restore_token`; the token is never logged.
        ///
        /// # Errors
        ///
        /// Returns [`PortalError::InterfaceUnavailable`] when the portal has no
        /// RemoteDesktop interface, and [`PortalError::SessionFailed`] or
        /// [`PortalError::Portal`] when the session cannot be started.
        pub fn connect(
            restore_token: Option<&str>,
            on_restore_token: impl FnOnce(&str),
        ) -> Result<Self, PortalError> {
            let connection = ConnectionBuilder::session()?
                .method_timeout(Duration::from_secs(10))
                .build()?;
            if !portal_has_remote_desktop(&connection)? {
                return Err(PortalError::InterfaceUnavailable);
            }
            let sender = connection
                .unique_name()
                .map(|name| name.as_str().to_owned())
                .ok_or(PortalError::SessionFailed)?;
            let session_path = create_session(&connection, &sender)?;
            let started = select_devices(&connection, &sender, &session_path, restore_token)
                .and_then(|()| {
                    start(
                        &connection,
                        &sender,
                        &session_path,
                        restore_token,
                        on_restore_token,
                    )
                });
            if let Err(error) = started {
                close_session(&connection, &session_path);
                return Err(error);
            }
            Ok(Self {
                connection,
                session_path,
                closed: AtomicBool::new(false),
            })
        }

        /// Sends the paste shortcut through the portal virtual keyboard.
        ///
        /// Any D-Bus error maps to [`InsertError::PasteFailed`]; modifiers that
        /// were already pressed are released best-effort.
        pub fn paste(&self, shortcut: PasteShortcut) -> Result<(), InsertError> {
            let steps = keycode_steps(shortcut);
            run_key_sequence(&steps, |code, pressed| {
                self.notify_key(code, pressed).is_ok()
            })
        }

        /// Closes the portal session so the restore token stays valid.
        pub fn close(&self) {
            if self.closed.swap(true, Ordering::Relaxed) {
                return;
            }
            close_session(&self.connection, &self.session_path);
        }

        fn notify_key(&self, keycode: i32, pressed: bool) -> zbus::Result<()> {
            let path = ObjectPath::from(&self.session_path);
            let options: HashMap<&str, Value<'_>> = HashMap::new();
            let state = if pressed { 1_u32 } else { 0_u32 };
            self.connection.call_method(
                Some(PORTAL_DEST),
                PORTAL_PATH,
                Some(REMOTE_DESKTOP_IFACE),
                "NotifyKeyboardKeycode",
                &(path, options, keycode, state),
            )?;
            Ok(())
        }
    }

    impl Drop for WaylandSession {
        fn drop(&mut self) {
            self.close();
        }
    }

    fn portal_has_remote_desktop(connection: &Connection) -> Result<bool, PortalError> {
        let reply = match connection.call_method(
            Some(PORTAL_DEST),
            PORTAL_PATH,
            Some(INTROSPECT_IFACE),
            "Introspect",
            &(),
        ) {
            Ok(reply) => reply,
            // A portal that cannot even be introspected is unavailable; the
            // caller falls back to XTEST like for a portal without RemoteDesktop.
            Err(_) => return Ok(false),
        };
        let xml: String = reply.body().deserialize()?;
        Ok(introspect_has_remote_desktop(&xml))
    }

    fn introspect_has_remote_desktop(xml: &str) -> bool {
        xml.contains(&format!("name=\"{REMOTE_DESKTOP_IFACE}\""))
    }

    fn create_session(
        connection: &Connection,
        sender: &str,
    ) -> Result<OwnedObjectPath, PortalError> {
        let token = unique_token("create");
        let session_token = unique_token("session");
        let expected_path = request_path(sender, &token);
        let signals = subscribe_response(connection, &expected_path)?;
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token.as_str()));
        options.insert("session_handle_token", Value::from(session_token.as_str()));
        let reply = connection.call_method(
            Some(PORTAL_DEST),
            PORTAL_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "CreateSession",
            &(options),
        )?;
        let returned: OwnedObjectPath = reply.body().deserialize()?;
        if returned.as_str() != expected_path.as_str() {
            return Err(PortalError::SessionFailed);
        }
        let (response, results) = wait_response(signals)?;
        if response != 0 {
            return Err(PortalError::ResponseFailed(response));
        }
        let handle = results
            .get("session_handle")
            .and_then(string_value)
            .ok_or(PortalError::SessionFailed)?;
        OwnedObjectPath::try_from(handle).map_err(|_| PortalError::SessionFailed)
    }

    fn select_devices(
        connection: &Connection,
        sender: &str,
        session_path: &OwnedObjectPath,
        restore_token: Option<&str>,
    ) -> Result<(), PortalError> {
        let token = unique_token("select");
        let expected_path = request_path(sender, &token);
        let signals = subscribe_response(connection, &expected_path)?;
        let path = ObjectPath::from(session_path);
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token.as_str()));
        options.insert("types", Value::from(KEYBOARD_DEVICE_TYPE));
        options.insert("persist_mode", Value::from(PERSIST_MODE_FOREVER));
        if let Some(restore_token) = restore_token {
            options.insert("restore_token", Value::from(restore_token));
        }
        let reply = connection.call_method(
            Some(PORTAL_DEST),
            PORTAL_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "SelectDevices",
            &(path, options),
        )?;
        let returned: OwnedObjectPath = reply.body().deserialize()?;
        if returned.as_str() != expected_path.as_str() {
            return Err(PortalError::SessionFailed);
        }
        let (response, _results) = wait_response(signals)?;
        if response != 0 {
            return Err(PortalError::ResponseFailed(response));
        }
        Ok(())
    }

    fn start(
        connection: &Connection,
        sender: &str,
        session_path: &OwnedObjectPath,
        restore_token: Option<&str>,
        on_restore_token: impl FnOnce(&str),
    ) -> Result<(), PortalError> {
        let token = unique_token("start");
        let expected_path = request_path(sender, &token);
        let signals = subscribe_response(connection, &expected_path)?;
        let path = ObjectPath::from(session_path);
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token.as_str()));
        let reply = connection.call_method(
            Some(PORTAL_DEST),
            PORTAL_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "Start",
            &(path, "", options),
        )?;
        let returned: OwnedObjectPath = reply.body().deserialize()?;
        if returned.as_str() != expected_path.as_str() {
            return Err(PortalError::SessionFailed);
        }
        let (response, results) = wait_response(signals)?;
        if response != 0 {
            return Err(PortalError::ResponseFailed(response));
        }
        if let Some(devices) = results.get("devices").and_then(u32_value)
            && devices & KEYBOARD_DEVICE_TYPE == 0
        {
            return Err(PortalError::SessionFailed);
        }
        if let Some(new_token) = results.get("restore_token").and_then(string_value)
            && Some(new_token.as_str()) != restore_token
        {
            on_restore_token(&new_token);
        }
        Ok(())
    }

    fn subscribe_response(
        connection: &Connection,
        request_path: &str,
    ) -> Result<MessageIterator, PortalError> {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface(REQUEST_IFACE)?
            .member("Response")?
            .path(request_path)?
            .build();
        Ok(MessageIterator::for_match_rule(rule, connection, Some(4))?)
    }

    fn wait_response(
        mut signals: MessageIterator,
    ) -> Result<(u32, HashMap<String, OwnedValue>), PortalError> {
        let message = match signals.next() {
            Some(Ok(message)) => message,
            Some(Err(error)) => return Err(PortalError::Portal(error)),
            None => return Err(PortalError::SessionFailed),
        };
        let body = message.body();
        let (response, results): (u32, HashMap<String, OwnedValue>) =
            body.deserialize().map_err(PortalError::Portal)?;
        Ok((response, results))
    }

    fn close_session(connection: &Connection, session_path: &OwnedObjectPath) {
        let _ = connection.call_method(
            Some(PORTAL_DEST),
            session_path.as_str(),
            Some(SESSION_IFACE),
            "Close",
            &(),
        );
    }

    fn string_value(value: &OwnedValue) -> Option<String> {
        value.downcast_ref::<&str>().ok().map(str::to_owned)
    }

    fn u32_value(value: &OwnedValue) -> Option<u32> {
        value.downcast_ref::<u32>().ok()
    }

    fn request_path(sender: &str, token: &str) -> String {
        let sender = sender.strip_prefix(':').unwrap_or(sender).replace('.', "_");
        format!("/org/freedesktop/portal/desktop/request/{sender}/{token}")
    }

    fn unique_token(prefix: &str) -> String {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};

        static NEXT: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let nonce = RandomState::new().build_hasher().finish();
        format!(
            "murlyka_{prefix}_{}_{sequence}_{nonce:x}",
            std::process::id()
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn request_path_strips_dot_and_colon_from_sender() {
            assert_eq!(
                request_path(":1.42", "murlyka_create_7_0"),
                "/org/freedesktop/portal/desktop/request/1_42/murlyka_create_7_0"
            );
        }

        #[test]
        fn introspection_detects_remote_desktop_interface() {
            let xml = r#"<node>
                <interface name="org.freedesktop.portal.RemoteDesktop">
                  <method name="CreateSession"/>
                </interface>
            </node>"#;
            assert!(introspect_has_remote_desktop(xml));
            assert!(!introspect_has_remote_desktop(
                r#"<node><interface name="org.freedesktop.portal.ScreenCast"/></node>"#
            ));
            assert!(!introspect_has_remote_desktop(
                r#"<node><interface name="org.freedesktop.portal.RemoteDesktop.Session"/></node>"#
            ));
        }
    }
}

#[cfg(target_os = "linux")]
pub use portal::{PortalError, WaylandSession};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_session_detected_from_non_empty_display() {
        assert!(!is_wayland_session_from(None));
        assert!(!is_wayland_session_from(Some(OsStr::new(""))));
        assert!(is_wayland_session_from(Some(OsStr::new("wayland-0"))));
    }

    #[test]
    fn ctrl_v_presses_ctrl_around_v() {
        assert_eq!(
            keycode_steps(PasteShortcut::CtrlV),
            vec![
                KeyStep {
                    code: 29,
                    pressed: true,
                },
                KeyStep {
                    code: 47,
                    pressed: true,
                },
                KeyStep {
                    code: 47,
                    pressed: false,
                },
                KeyStep {
                    code: 29,
                    pressed: false,
                },
            ]
        );
    }

    #[test]
    fn ctrl_shift_v_presses_modifiers_and_releases_in_reverse() {
        assert_eq!(
            keycode_steps(PasteShortcut::CtrlShiftV),
            vec![
                KeyStep {
                    code: 29,
                    pressed: true,
                },
                KeyStep {
                    code: 42,
                    pressed: true,
                },
                KeyStep {
                    code: 47,
                    pressed: true,
                },
                KeyStep {
                    code: 47,
                    pressed: false,
                },
                KeyStep {
                    code: 42,
                    pressed: false,
                },
                KeyStep {
                    code: 29,
                    pressed: false,
                },
            ]
        );
    }

    fn run_failing(
        shortcut: PasteShortcut,
        should_fail: impl Fn(i32, bool) -> bool,
    ) -> (Result<(), InsertError>, Vec<(i32, bool)>) {
        let mut log = Vec::new();
        let steps = keycode_steps(shortcut);
        let result = run_key_sequence(&steps, |code, pressed| {
            log.push((code, pressed));
            !should_fail(code, pressed)
        });
        (result, log)
    }

    #[test]
    fn ctrl_press_failure_stops_before_v() {
        let (result, log) = run_failing(PasteShortcut::CtrlV, |code, pressed| {
            code == KEY_LEFTCTRL && pressed
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(log, vec![(KEY_LEFTCTRL, true)]);
    }

    #[test]
    fn shift_press_failure_still_releases_ctrl() {
        let (result, log) = run_failing(PasteShortcut::CtrlShiftV, |code, pressed| {
            code == KEY_LEFTSHIFT && pressed
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                (KEY_LEFTCTRL, true),
                (KEY_LEFTSHIFT, true),
                (KEY_LEFTCTRL, false),
            ]
        );
    }

    #[test]
    fn v_press_failure_releases_modifiers_in_reverse_order() {
        let (result, log) = run_failing(PasteShortcut::CtrlShiftV, |code, pressed| {
            code == KEY_V && pressed
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                (KEY_LEFTCTRL, true),
                (KEY_LEFTSHIFT, true),
                (KEY_V, true),
                (KEY_LEFTSHIFT, false),
                (KEY_LEFTCTRL, false),
            ]
        );
    }

    #[test]
    fn release_failure_still_releases_remaining_modifiers() {
        let (result, log) = run_failing(PasteShortcut::CtrlShiftV, |code, pressed| {
            code == KEY_LEFTSHIFT && !pressed
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                (KEY_LEFTCTRL, true),
                (KEY_LEFTSHIFT, true),
                (KEY_V, true),
                (KEY_V, false),
                (KEY_LEFTSHIFT, false),
                (KEY_LEFTCTRL, false),
                (KEY_LEFTSHIFT, false),
            ]
        );
    }

    #[test]
    fn ctrl_shift_v_sequence_succeeds() {
        let (result, log) = run_failing(PasteShortcut::CtrlShiftV, |_code, _pressed| false);
        assert_eq!(result, Ok(()));
        assert_eq!(
            log,
            vec![
                (KEY_LEFTCTRL, true),
                (KEY_LEFTSHIFT, true),
                (KEY_V, true),
                (KEY_V, false),
                (KEY_LEFTSHIFT, false),
                (KEY_LEFTCTRL, false),
            ]
        );
    }
}
