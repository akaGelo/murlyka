//! OS clipboard and keyboard adapters for inserting the final text.

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use murlyka_core::insert::{
    Clipboard, InsertError, POST_PASTE_WAIT, PRE_PASTE_WAIT, PasteKeys, prepare_text,
    restore_clipboard,
};

/// Keyboard shortcut used to paste the final text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteShortcut {
    /// Ctrl+V on Linux/Windows, Cmd+V on macOS.
    Default,
    /// Ctrl+Shift+V for terminal targets on Linux/Windows; Cmd+V on macOS.
    Terminal,
}

impl PasteShortcut {
    fn for_target(terminal: bool) -> Self {
        if terminal {
            Self::Terminal
        } else {
            Self::Default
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

/// Clipboard text, input injector and saved clipboard state captured before
/// the window hides.
pub struct PreparedInsertion {
    clipboard: ArboardClipboard,
    keys: EnigoKeys,
    previous: Option<String>,
}

impl PreparedInsertion {
    /// Saves the current clipboard text, puts `text` on the clipboard and opens
    /// the input injector for the target kind.
    ///
    /// `terminal` selects Ctrl+Shift+V on Linux/Windows; other targets keep
    /// Ctrl+V and macOS always uses Cmd+V.
    ///
    /// Runs on the foreground thread while the window is still visible so any
    /// failure can be shown instead of hiding the window. When the injector
    /// cannot be created, the saved clipboard text is restored before the error
    /// is returned.
    ///
    /// # Errors
    ///
    /// Returns [`InsertError::ClipboardUnavailable`] when the clipboard cannot
    /// be opened or read, [`InsertError::ClipboardWriteFailed`] when `text`
    /// cannot be placed on it, and [`InsertError::InputUnavailable`] when
    /// synthetic input is unavailable.
    pub fn prepare(text: &str, terminal: bool) -> Result<Self, InsertError> {
        let mut clipboard = ArboardClipboard::open()?;
        let previous = prepare_text(&mut clipboard, text)?;
        let keys = match Enigo::new(&Settings::default()) {
            Ok(inner) => EnigoKeys {
                inner,
                shortcut: PasteShortcut::for_target(terminal),
            },
            Err(_) => {
                restore_clipboard(&mut clipboard, previous);
                return Err(InsertError::InputUnavailable);
            }
        };
        Ok(Self {
            clipboard,
            keys,
            previous,
        })
    }

    /// Runs the timed paste sequence on GPUI timers and restores the clipboard.
    ///
    /// The clipboard is restored even when the paste fails; the paste error is
    /// returned afterwards. Mirrors `murlyka_core::insert::finish_insertion`.
    pub async fn finish(mut self, executor: &gpui::BackgroundExecutor) -> Result<(), InsertError> {
        executor.timer(PRE_PASTE_WAIT).await;
        let paste = self.keys.send_paste();
        executor.timer(POST_PASTE_WAIT).await;
        let previous = self.previous.take();
        restore_clipboard(&mut self.clipboard, previous);
        // On X11 the clipboard belongs to this process; give a clipboard
        // manager time to take the restored text before the process exits.
        #[cfg(target_os = "linux")]
        executor
            .timer(murlyka_core::insert::CLIPBOARD_HANDOVER_WAIT)
            .await;
        paste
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
    shortcut: PasteShortcut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Press(Key),
    Click(Key),
    Release(Key),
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
    if !failed && !send(KeyAction::Click(Key::Unicode('v'))) {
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
                PasteShortcut::for_target(true).modifiers(),
                &[Key::Meta][..]
            );
            assert_eq!(
                PasteShortcut::for_target(false).modifiers(),
                &[Key::Meta][..]
            );
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert_eq!(
                PasteShortcut::for_target(true).modifiers(),
                &[Key::Control, Key::Shift][..]
            );
            assert_eq!(
                PasteShortcut::for_target(false).modifiers(),
                &[Key::Control][..]
            );
        }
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
    fn ctrl_press_failure_stops_before_click() {
        use KeyAction::{Click, Press};
        let (result, log) = run_failing(&[Key::Control, Key::Shift], |action| {
            action == Press(Key::Control)
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(log, vec![Press(Key::Control)]);
        assert!(!log.contains(&Click(Key::Unicode('v'))));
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
            action == Click(Key::Unicode('v'))
        });
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(
            log,
            vec![
                Press(Key::Control),
                Press(Key::Shift),
                Click(Key::Unicode('v')),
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
                Click(Key::Unicode('v')),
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
                Click(Key::Unicode('v')),
                Release(Key::Shift),
                Release(Key::Control),
            ]
        );
    }
}
