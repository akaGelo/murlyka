//! OS clipboard and keyboard adapters for inserting the final text.

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use murlyka_core::insert::{
    Clipboard, InsertError, POST_PASTE_WAIT, PRE_PASTE_WAIT, PasteKeys, prepare_text,
    restore_clipboard,
};

#[cfg(target_os = "macos")]
const PASTE_MODIFIER: Key = Key::Meta;
#[cfg(not(target_os = "macos"))]
const PASTE_MODIFIER: Key = Key::Control;

/// Clipboard text, input injector and saved clipboard state captured before
/// the window hides.
pub struct PreparedInsertion {
    clipboard: ArboardClipboard,
    keys: EnigoKeys,
    previous: Option<String>,
}

impl PreparedInsertion {
    /// Saves the current clipboard text, puts `text` on the clipboard and opens
    /// the input injector.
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
    pub fn prepare(text: &str) -> Result<Self, InsertError> {
        let mut clipboard = ArboardClipboard::open()?;
        let previous = prepare_text(&mut clipboard, text)?;
        let keys = match Enigo::new(&Settings::default()) {
            Ok(inner) => EnigoKeys { inner },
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

impl Clipboard for ArboardClipboard {
    fn read_text(&mut self) -> Result<Option<String>, InsertError> {
        match self.inner.get_text() {
            Ok(text) if text.is_empty() => Ok(None),
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(_) => Err(InsertError::ClipboardUnavailable),
        }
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
}

impl PasteKeys for EnigoKeys {
    fn send_paste(&mut self) -> Result<(), InsertError> {
        if self.inner.key(PASTE_MODIFIER, Direction::Press).is_err() {
            let _ = self.inner.key(PASTE_MODIFIER, Direction::Release);
            return Err(InsertError::PasteFailed);
        }
        let paste = self.inner.key(Key::Unicode('v'), Direction::Click);
        let release = self.inner.key(PASTE_MODIFIER, Direction::Release);
        if paste.is_err() || release.is_err() {
            return Err(InsertError::PasteFailed);
        }
        Ok(())
    }
}
