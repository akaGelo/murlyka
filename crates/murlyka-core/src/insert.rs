//! Pure insertion policy: clipboard backup, paste timing and clipboard restore.

use std::time::Duration;

/// Time to wait after putting the transcript on the clipboard before pasting.
pub const PRE_PASTE_WAIT: Duration = Duration::from_millis(120);
/// Time to wait after sending the paste shortcut before restoring the clipboard.
pub const POST_PASTE_WAIT: Duration = Duration::from_millis(500);
/// Time to keep the clipboard owner alive after restoring on X11 so a clipboard
/// manager can take the contents before the process exits.
pub const CLIPBOARD_HANDOVER_WAIT: Duration = Duration::from_millis(150);

/// Terminal identifiers too short or ambiguous for substring matching.
const TERMINAL_IDENTIFIERS: &[&str] = &[
    "foot",
    "footclient",
    "st",
    "hyper",
    "kgx",
    "org.gnome.console",
    "terminator",
    "tilix",
];

/// Distinctive parts of known terminal identifiers and window classes.
const TERMINAL_IDENTIFIER_PARTS: &[&str] = &[
    "herdr",
    "kitty",
    "xterm",
    "alacritty",
    "wezterm",
    "ghostty",
    "konsole",
    "rxvt",
    "st-",
    "terminal",
    "cascadia_hosting_window_class",
    "consolewindowclass",
    "mintty",
    "putty",
    "iterm2",
];

/// Returns whether `identifier` names a terminal application or window class.
///
/// `identifier` can be an X11 `WM_CLASS` value, a Windows window class, or a
/// macOS bundle identifier/localized application name. Matching trims
/// whitespace and ignores ASCII case.
pub fn is_terminal_identifier(identifier: &str) -> bool {
    let normalized = identifier.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return false;
    }
    TERMINAL_IDENTIFIERS.contains(&normalized.as_str())
        || TERMINAL_IDENTIFIER_PARTS
            .iter()
            .any(|part| normalized.contains(part))
}

/// Why insertion could not be prepared or performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InsertError {
    /// The system clipboard could not be opened or read.
    #[error("clipboard is unavailable")]
    ClipboardUnavailable,
    /// The transcript could not be placed on the clipboard.
    #[error("clipboard could not be written")]
    ClipboardWriteFailed,
    /// Synthetic keyboard input is unavailable, for example due to missing permissions.
    #[error("input simulation is unavailable")]
    InputUnavailable,
    /// The paste shortcut could not be sent.
    #[error("paste shortcut could not be sent")]
    PasteFailed,
}

/// Text clipboard adapter.
pub trait Clipboard {
    /// Reads the clipboard text, or `None` when the clipboard holds no text.
    fn read_text(&mut self) -> Result<Option<String>, InsertError>;
    /// Replaces the clipboard contents with `text`.
    fn write_text(&mut self, text: &str) -> Result<(), InsertError>;
    /// Clears the clipboard when it held no text before insertion.
    fn clear(&mut self) -> Result<(), InsertError>;
}

/// Paste shortcut adapter.
pub trait PasteKeys {
    /// Sends the paste shortcut to the focused window: Ctrl+V, Ctrl+Shift+V for
    /// terminal targets on Linux/Windows, or Cmd+V on macOS.
    fn send_paste(&mut self) -> Result<(), InsertError>;
}

/// Wait adapter for the timed paste sequence.
pub trait Sleeper {
    /// Blocks for `duration`.
    fn sleep(&mut self, duration: Duration);
}

/// Saves the previous clipboard text and writes `text`.
///
/// Returns the previous text for [`restore_clipboard`]: `None` means the
/// clipboard held no text and should be cleared after insertion.
pub fn prepare_text(
    clipboard: &mut impl Clipboard,
    text: &str,
) -> Result<Option<String>, InsertError> {
    let previous = clipboard.read_text()?;
    clipboard.write_text(text)?;
    Ok(previous)
}

/// Restores the clipboard to `previous`, or clears it when there was no text.
///
/// Restore failures are ignored: the user's clipboard is restored best-effort
/// and must never turn an already attempted paste into an error.
pub fn restore_clipboard(clipboard: &mut impl Clipboard, previous: Option<String>) {
    let result = match previous {
        Some(text) => clipboard.write_text(&text),
        None => clipboard.clear(),
    };
    let _ = result;
}

/// Runs the timed paste sequence: wait, paste, wait, restore the clipboard.
///
/// The clipboard is restored even when paste fails; the paste error is
/// returned afterwards. Restore failures are ignored.
pub fn finish_insertion(
    clipboard: &mut impl Clipboard,
    keys: &mut impl PasteKeys,
    previous: Option<String>,
    sleeper: &mut impl Sleeper,
) -> Result<(), InsertError> {
    sleeper.sleep(PRE_PASTE_WAIT);
    let paste = keys.send_paste();
    sleeper.sleep(POST_PASTE_WAIT);
    restore_clipboard(clipboard, previous);
    paste
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Read,
        Write(String),
        Clear,
        Paste,
        Sleep(Duration),
    }

    struct MockClipboard {
        text: Option<String>,
        fail_read: bool,
        fail_all_writes: bool,
        fail_write_text: Option<String>,
        fail_clear: bool,
        steps: Rc<RefCell<Vec<Step>>>,
    }

    impl MockClipboard {
        fn new(previous: Option<&str>) -> (Self, Rc<RefCell<Vec<Step>>>) {
            let steps = Rc::new(RefCell::new(Vec::new()));
            let clipboard = Self {
                text: previous.map(str::to_owned),
                fail_read: false,
                fail_all_writes: false,
                fail_write_text: None,
                fail_clear: false,
                steps: Rc::clone(&steps),
            };
            (clipboard, steps)
        }
    }

    impl Clipboard for MockClipboard {
        fn read_text(&mut self) -> Result<Option<String>, InsertError> {
            self.steps.borrow_mut().push(Step::Read);
            if self.fail_read {
                return Err(InsertError::ClipboardUnavailable);
            }
            Ok(self.text.clone())
        }

        fn write_text(&mut self, text: &str) -> Result<(), InsertError> {
            self.steps.borrow_mut().push(Step::Write(text.to_owned()));
            if self.fail_all_writes || self.fail_write_text.as_deref() == Some(text) {
                return Err(InsertError::ClipboardWriteFailed);
            }
            self.text = Some(text.to_owned());
            Ok(())
        }

        fn clear(&mut self) -> Result<(), InsertError> {
            self.steps.borrow_mut().push(Step::Clear);
            if self.fail_clear {
                return Err(InsertError::ClipboardUnavailable);
            }
            self.text = None;
            Ok(())
        }
    }

    struct MockKeys {
        fail: bool,
        steps: Rc<RefCell<Vec<Step>>>,
    }

    impl PasteKeys for MockKeys {
        fn send_paste(&mut self) -> Result<(), InsertError> {
            self.steps.borrow_mut().push(Step::Paste);
            if self.fail {
                Err(InsertError::PasteFailed)
            } else {
                Ok(())
            }
        }
    }

    struct MockSleeper {
        steps: Rc<RefCell<Vec<Step>>>,
    }

    impl Sleeper for MockSleeper {
        fn sleep(&mut self, duration: Duration) {
            self.steps.borrow_mut().push(Step::Sleep(duration));
        }
    }

    fn parts(
        previous: Option<&str>,
    ) -> (MockClipboard, MockKeys, MockSleeper, Rc<RefCell<Vec<Step>>>) {
        let (clipboard, steps) = MockClipboard::new(previous);
        let keys = MockKeys {
            fail: false,
            steps: Rc::clone(&steps),
        };
        let sleeper = MockSleeper {
            steps: Rc::clone(&steps),
        };
        (clipboard, keys, sleeper, steps)
    }

    #[test]
    fn paste_sequence_restores_previous_text_with_timings() {
        assert_eq!(PRE_PASTE_WAIT, Duration::from_millis(120));
        assert_eq!(POST_PASTE_WAIT, Duration::from_millis(500));

        let (mut clipboard, mut keys, mut sleeper, steps) = parts(Some("старое"));
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        assert_eq!(previous.as_deref(), Some("старое"));
        assert_eq!(clipboard.text.as_deref(), Some("новое"));

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Ok(()));
        assert_eq!(clipboard.text.as_deref(), Some("старое"));
        assert_eq!(
            *steps.borrow(),
            vec![
                Step::Read,
                Step::Write("новое".to_owned()),
                Step::Sleep(Duration::from_millis(120)),
                Step::Paste,
                Step::Sleep(Duration::from_millis(500)),
                Step::Write("старое".to_owned()),
            ]
        );
    }

    #[test]
    fn paste_sequence_clears_when_previous_clipboard_had_no_text() {
        let (mut clipboard, mut keys, mut sleeper, steps) = parts(None);
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        assert_eq!(previous, None);

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Ok(()));
        assert_eq!(clipboard.text, None);
        assert_eq!(
            *steps.borrow(),
            vec![
                Step::Read,
                Step::Write("новое".to_owned()),
                Step::Sleep(Duration::from_millis(120)),
                Step::Paste,
                Step::Sleep(Duration::from_millis(500)),
                Step::Clear,
            ]
        );
    }

    #[test]
    fn write_failure_stops_before_paste() {
        let (mut clipboard, _keys, _sleeper, steps) = parts(Some("старое"));
        clipboard.fail_all_writes = true;

        let result = prepare_text(&mut clipboard, "новое");
        assert_eq!(result, Err(InsertError::ClipboardWriteFailed));
        assert_eq!(clipboard.text.as_deref(), Some("старое"));
        assert_eq!(
            *steps.borrow(),
            vec![Step::Read, Step::Write("новое".to_owned())]
        );
        assert!(!steps.borrow().contains(&Step::Paste));
    }

    #[test]
    fn read_failure_maps_to_clipboard_unavailable() {
        let (mut clipboard, _keys, _sleeper, steps) = parts(Some("старое"));
        clipboard.fail_read = true;

        let result = prepare_text(&mut clipboard, "новое");
        assert_eq!(result, Err(InsertError::ClipboardUnavailable));
        assert_eq!(clipboard.text.as_deref(), Some("старое"));
        assert_eq!(*steps.borrow(), vec![Step::Read]);
    }

    #[test]
    fn paste_failure_still_restores_previous_text() {
        let (mut clipboard, mut keys, mut sleeper, steps) = parts(Some("старое"));
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        keys.fail = true;

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(clipboard.text.as_deref(), Some("старое"));
        assert_eq!(
            steps.borrow().last(),
            Some(&Step::Write("старое".to_owned()))
        );
    }

    #[test]
    fn paste_failure_still_clears_when_previous_had_no_text() {
        let (mut clipboard, mut keys, mut sleeper, steps) = parts(None);
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        keys.fail = true;

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Err(InsertError::PasteFailed));
        assert_eq!(clipboard.text, None);
        assert_eq!(steps.borrow().last(), Some(&Step::Clear));
    }

    #[test]
    fn restore_failure_is_ignored() {
        let (mut clipboard, mut keys, mut sleeper, steps) = parts(Some("старое"));
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        clipboard.fail_write_text = Some("старое".to_owned());

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Ok(()));
        assert_eq!(
            steps.borrow().last(),
            Some(&Step::Write("старое".to_owned()))
        );
    }

    #[test]
    fn clear_failure_is_ignored() {
        let (mut clipboard, mut keys, mut sleeper, _steps) = parts(None);
        let previous = prepare_text(&mut clipboard, "новое").expect("prepare succeeds");
        clipboard.fail_clear = true;

        let result = finish_insertion(&mut clipboard, &mut keys, previous, &mut sleeper);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn classifies_known_terminal_identifiers() {
        for identifier in [
            "herdr-app",
            "herdr",
            "kitty",
            "XTerm",
            "Alacritty",
            "org.wezfurlong.wezterm",
            "Gnome-terminal",
            "xfce4-terminal",
            "konsole",
            "foot",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "ConsoleWindowClass",
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "  Foot  ",
            "footclient",
            "st",
            "st-256color",
            "Hyper",
            "ghostty",
            "urxvt",
            "RXVT",
            "mintty",
            "PuTTY",
            "org.gnome.Console",
            "kgx",
            "terminator",
            "tilix",
        ] {
            assert!(is_terminal_identifier(identifier), "{identifier:?}");
        }
    }

    #[test]
    fn rejects_non_terminal_identifiers() {
        for identifier in [
            "gedit",
            "firefox",
            "code",
            "org.gnome.gedit",
            "",
            "  ",
            "status",
            "hypertext",
            "footnote",
        ] {
            assert!(!is_terminal_identifier(identifier), "{identifier:?}");
        }
    }
}
