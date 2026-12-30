//! OS clipboard and keyboard adapters for inserting the final text.

use std::path::PathBuf;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use murlyka_core::insert::{
    Clipboard, InsertError, POST_PASTE_WAIT, PRE_PASTE_WAIT, PasteKeys, prepare_text,
    restore_clipboard,
};
use murlyka_core::state::PasteShortcut as ConfigPasteShortcut;

#[cfg(target_os = "linux")]
use crate::config;
#[cfg(target_os = "linux")]
use crate::wayland::{PortalError, WaylandSession};

/// Keyboard shortcut used to paste the final text through `enigo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetShortcut {
    /// Ctrl+V on Linux/Windows, Cmd+V on macOS.
    Default,
    /// Ctrl+Shift+V for terminal targets on Linux/Windows; Cmd+V on macOS.
    Terminal,
}

impl TargetShortcut {
    fn for_target(terminal: bool) -> Self {
        if terminal {
            Self::Terminal
        } else {
            Self::Default
        }
    }

    /// Maps the configured Wayland shortcut onto the `enigo` fallback.
    fn from_config(shortcut: ConfigPasteShortcut) -> Self {
        match shortcut {
            ConfigPasteShortcut::CtrlV => Self::Default,
            ConfigPasteShortcut::CtrlShiftV => Self::Terminal,
        }
    }

    /// Modifiers held around the `v` key press, in press order.
    fn modifiers(self) -> &'static [Key] {
        #[cfg(target_os = "macos")]
        {
            // macOS terminals paste with Cmd+V like every other application.
            let _ = self;
            &[Key::Meta]
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Self::Default => &[Key::Control],
                Self::Terminal => &[Key::Control, Key::Shift],
            }
        }
    }
}

/// Everything insertion preparation needs to choose the input injector.
pub struct InsertionContext {
    /// The remembered target looks like a terminal (Linux X11 / Windows).
    pub terminal: bool,
    /// The session runs on Wayland; paste goes through the portal.
    pub wayland: bool,
    /// Configured Wayland paste shortcut.
    pub paste_shortcut: ConfigPasteShortcut,
    /// Stored portal restore token, if any.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "used only by the Linux portal injector")
    )]
    pub restore_token: Option<String>,
    /// Config directory for persisting a new portal restore token.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "used only by the Linux portal injector")
    )]
    pub config_dir: PathBuf,
}

/// Clipboard text, input injector and saved clipboard state captured before
/// the window hides.
pub struct PreparedInsertion {
    clipboard: ArboardClipboard,
    keys: Injector,
    previous: Option<String>,
    restore_on_drop: bool,
}

impl PreparedInsertion {
    /// Saves the current clipboard text, puts `text` on the clipboard and opens
    /// the input injector for the target.
    ///
    /// In a Wayland session the injector is the portal virtual keyboard unless
    /// the portal has no RemoteDesktop interface, in which case XTEST is used.
    /// When the injector cannot be created, the clipboard is left untouched.
    ///
    /// # Errors
    ///
    /// Returns [`InsertError::ClipboardUnavailable`] when the clipboard cannot
    /// be opened or read, [`InsertError::ClipboardWriteFailed`] when `text`
    /// cannot be placed on it, and [`InsertError::InputUnavailable`] when
    /// synthetic input is unavailable or the portal session is denied.
    pub fn prepare(text: &str, context: &InsertionContext) -> Result<Self, InsertError> {
        let keys = open_injector(context)?;
        let mut clipboard = ArboardClipboard::open()?;
        let previous = prepare_text(&mut clipboard, text)?;
        Ok(Self {
            clipboard,
            keys,
            previous,
            restore_on_drop: true,
        })
    }

    /// Runs the timed paste sequence on GPUI timers and restores the clipboard.
    ///
    /// The clipboard is restored even when the paste fails; the paste error is
    /// returned afterwards. A Wayland portal session is closed after the
    /// clipboard handover wait. Mirrors `murlyka_core::insert::finish_insertion`.
    pub async fn finish(mut self, executor: &gpui::BackgroundExecutor) -> Result<(), InsertError> {
        executor.timer(PRE_PASTE_WAIT).await;
        let paste = self.keys.send_paste();
        executor.timer(POST_PASTE_WAIT).await;
        let previous = self.previous.take();
        self.restore_on_drop = false;
        restore_clipboard(&mut self.clipboard, previous);
        // On X11 the clipboard belongs to this process; give a clipboard
        // manager time to take the restored text before the process exits.
        #[cfg(target_os = "linux")]
        executor
            .timer(murlyka_core::insert::CLIPBOARD_HANDOVER_WAIT)
            .await;
        self.keys.close();
        paste
    }
}

impl Drop for PreparedInsertion {
    fn drop(&mut self) {
        // Cancelling while preparation or paste is in flight must not leave
        // the transcript on the clipboard.
        if self.restore_on_drop {
            restore_clipboard(&mut self.clipboard, self.previous.take());
        }
    }
}

fn open_injector(context: &InsertionContext) -> Result<Injector, InsertError> {
    #[cfg(target_os = "linux")]
    if context.wayland {
        match connect_wayland(context) {
            Ok(keys) => return Ok(Injector::Wayland(keys)),
            Err(PortalError::InterfaceUnavailable) => {
                // Without RemoteDesktop, enigo/XTEST still reaches XWayland
                // applications.
            }
            Err(error) => {
                eprintln!("murlyka: inserting text: Wayland portal: {error}");
                return Err(InsertError::InputUnavailable);
            }
        }
    }
    let inner = Enigo::new(&Settings::default()).map_err(|_| InsertError::InputUnavailable)?;
    let shortcut = if cfg!(target_os = "linux") && context.wayland {
        TargetShortcut::from_config(context.paste_shortcut)
    } else {
        TargetShortcut::for_target(context.terminal)
    };
    Ok(Injector::Enigo(Box::new(EnigoKeys { inner, shortcut })))
}

#[cfg(target_os = "linux")]
fn connect_wayland(context: &InsertionContext) -> Result<WaylandKeys, PortalError> {
    let config_dir = context.config_dir.clone();
    let session = WaylandSession::connect(context.restore_token.as_deref(), move |token| {
        if let Err(error) = config::set_wayland_restore_token(&config_dir, Some(token)) {
            eprintln!("murlyka: saving config: {error:#}");
        }
    })?;
    Ok(WaylandKeys {
        session,
        shortcut: context.paste_shortcut,
    })
}

#[cfg(target_os = "linux")]
struct WaylandKeys {
    session: WaylandSession,
    shortcut: ConfigPasteShortcut,
}

enum Injector {
    Enigo(Box<EnigoKeys>),
    #[cfg(target_os = "linux")]
    Wayland(WaylandKeys),
}

impl Injector {
    fn send_paste(&mut self) -> Result<(), InsertError> {
        match self {
            Self::Enigo(keys) => PasteKeys::send_paste(keys.as_mut()),
            #[cfg(target_os = "linux")]
            Self::Wayland(keys) => keys.session.paste(keys.shortcut),
        }
    }

    fn close(&self) {
        match self {
            Self::Enigo(_) => {}
            #[cfg(target_os = "linux")]
            Self::Wayland(keys) => keys.session.close(),
        }
    }
}

struct ArboardClipboard {
    inner: arboard::Clipboard,
}

impl ArboardClipboard {
    fn open() -> Result<Self, InsertError> {
        let inner = arboard::Clipboard::new().map_err(|_| InsertError::ClipboardUnavailable)?;
        Ok(Self { inner })
    }
}

/// Maps a clipboard text read to the text saved before insertion.
///
/// A clipboard holding non-text data (for example a screenshot image) makes
/// arboard fail with an unknown-type error on X11 instead of
/// `ContentNotAvailable`; any read failure means there was no text to save, so
/// insertion still proceeds and a real clipboard outage surfaces on write.
fn previous_text(reading: Result<String, arboard::Error>) -> Option<String> {
    match reading {
        Ok(text) if text.is_empty() => None,
        Ok(text) => Some(text),
        Err(_) => None,
    }
}

impl Clipboard for ArboardClipboard {
    fn read_text(&mut self) -> Result<Option<String>, InsertError> {
        Ok(previous_text(self.inner.get_text()))
    }

    fn write_text(&mut self, text: &str) -> Result<(), InsertError> {
        self.inner
            .set_text(text.to_owned())
            .map_err(|_| InsertError::ClipboardWriteFailed)
    }

    fn clear(&mut self) -> Result<(), InsertError> {
        self.inner
            .clear()
            .map_err(|_| InsertError::ClipboardUnavailable)
    }
}

struct EnigoKeys {
    inner: Enigo,
    shortcut: TargetShortcut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Press(Key),
    Click(Key),
    Release(Key),
}

/// macOS ANSI V keycode (`kVK_ANSI_V`).
#[cfg(target_os = "macos")]
const MACOS_ANSI_V_KEYCODE: u32 = 9;
/// Windows virtual-key code for V (`VK_V`).
#[cfg(target_os = "windows")]
const WINDOWS_VK_V: u32 = 0x56;

/// The V key sent with the paste modifiers.
///
/// `enigo` resolves `Key::Unicode('v')` through the active keyboard layout on
/// macOS and Windows. Under a Russian layout macOS silently falls back to
/// keycode 0 (A), turning Cmd+V into Cmd+A, and Windows fails
/// `VkKeyScanExW` and sends a Unicode character instead of `VK_V`, so Ctrl+V
/// does not paste. The physical keycodes are layout independent and still
/// match the standard paste shortcut.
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

fn run_paste_sequence(
    modifiers: &[Key],
    mut send: impl FnMut(KeyAction) -> bool,
) -> Result<(), InsertError> {
    let mut pressed = 0;
    let mut failed = false;
    for &modifier in modifiers {
        if !send(KeyAction::Press(modifier)) {
            failed = true;
            break;
        }
        pressed += 1;
    }
    if !failed && !send(KeyAction::Click(paste_key())) {
        failed = true;
    }
    for &modifier in modifiers[..pressed].iter().rev() {
        if !send(KeyAction::Release(modifier)) {
            failed = true;
        }
    }
    if failed {
        Err(InsertError::PasteFailed)
    } else {
        Ok(())
    }
}

impl PasteKeys for EnigoKeys {
    fn send_paste(&mut self) -> Result<(), InsertError> {
        run_paste_sequence(self.shortcut.modifiers(), |action| match action {
            KeyAction::Press(key) => self.inner.key(key, Direction::Press).is_ok(),
            KeyAction::Click(key) => self.inner.key(key, Direction::Click).is_ok(),
            KeyAction::Release(key) => self.inner.key(key, Direction::Release).is_ok(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_text_keeps_clipboard_text() {
        assert_eq!(
            previous_text(Ok("старое".to_owned())).as_deref(),
            Some("старое")
        );
        assert_eq!(previous_text(Ok(String::new())), None);
    }

    #[test]
    fn previous_text_treats_read_errors_as_no_text() {
        assert_eq!(
            previous_text(Err(arboard::Error::ContentNotAvailable)),
            None
        );
        assert_eq!(previous_text(Err(arboard::Error::ConversionFailure)), None);
        let non_text = arboard::Error::Unknown {
            description: "incorrect type received from clipboard".to_owned(),
        };
        assert_eq!(previous_text(Err(non_text)), None);
    }

    #[test]
    fn terminal_shortcut_adds_shift_outside_macos() {
        #[cfg(target_os = "macos")]
        {
            assert_eq!(
                TargetShortcut::for_target(true).modifiers(),
                &[Key::Meta][..]
            );
            assert_eq!(
                TargetShortcut::for_target(false).modifiers(),
                &[Key::Meta][..]
            );
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert_eq!(
                TargetShortcut::for_target(true).modifiers(),
                &[Key::Control, Key::Shift][..]
            );
            assert_eq!(
                TargetShortcut::for_target(false).modifiers(),
                &[Key::Control][..]
            );
        }
    }

    #[test]
    fn configured_wayland_shortcut_maps_to_target_shortcut() {
        assert_eq!(
            TargetShortcut::from_config(ConfigPasteShortcut::CtrlV),
            TargetShortcut::Default
        );
        assert_eq!(
            TargetShortcut::from_config(ConfigPasteShortcut::CtrlShiftV),
            TargetShortcut::Terminal
        );
    }

    fn run_failing(
        modifiers: &[Key],
        should_fail: impl Fn(KeyAction) -> bool,
    ) -> (Result<(), InsertError>, Vec<KeyAction>) {
        let mut log = Vec::new();
        let result = run_paste_sequence(modifiers, |action| {
            log.push(action);
            !should_fail(action)
        });
        (result, log)
    }

    #[test]
    fn paste_key_matches_platform() {
        #[cfg(target_os = "macos")]
        assert_eq!(paste_key(), Key::Other(MACOS_ANSI_V_KEYCODE));
        #[cfg(target_os = "windows")]
        assert_eq!(paste_key(), Key::Other(WINDOWS_VK_V));
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert_eq!(paste_key(), Key::Unicode('v'));
    }

    #[test]
    fn ctrl_press_failure_stops_before_click() {
        use KeyAction::{Click, Press};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |action| {
            action == Press(Key::Control)
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(log, vec![Press(Key::Control)]);
        assert!(!log.contains(&Click(paste_key())));
    }

    #[test]
    fn shift_press_failure_still_releases_ctrl() {
        use KeyAction::{Press, Release};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |action| {
            action == Press(Key::Shift)
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                Press(Key::Control),
                Press(Key::Shift),
                Release(Key::Control),
            ]
        );
    }

    #[test]
    fn click_failure_releases_modifiers_in_reverse_order() {
        use KeyAction::{Click, Press, Release};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |action| {
            action == Click(paste_key())
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                Press(Key::Control),
                Press(Key::Shift),
                Click(paste_key()),
                Release(Key::Shift),
                Release(Key::Control),
            ]
        );
    }

    #[test]
    fn release_failure_still_releases_remaining_modifiers() {
        use KeyAction::{Click, Press, Release};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |action| {
            action == Release(Key::Shift)
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                Press(Key::Control),
                Press(Key::Shift),
                Click(paste_key()),
                Release(Key::Shift),
                Release(Key::Control),
            ]
        );
    }

    #[test]
    fn terminal_sequence_succeeds() {
        use KeyAction::{Click, Press, Release};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |_| false);
        assert_eq!(result, Ok(()));
        assert_eq!(
            log,
            vec![
                Press(Key::Control),
                Press(Key::Shift),
                Click(paste_key()),
                Release(Key::Shift),
                Release(Key::Control),
            ]
        );
    }
}
