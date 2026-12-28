//! Pure session model for one dictation window session.
//!
//! The model owns the lifecycle state, the live draft and the small window
//! flags. It has no GPUI, audio, filesystem or thread dependencies: keys and
//! background events are reduced here, and the returned [`Effect`] values tell
//! the window adapter what to do.

use murlyka_core::draft::DraftEditor;
use murlyka_core::insert::InsertError;
use murlyka_core::lifecycle::{AppState, Event, Outcome, RecordPhase, reduce};
use murlyka_core::state::PasteShortcut;

/// Abstract key press understood by the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Finish dictation.
    Enter,
    /// Close the open popover or cancel the session.
    Escape,
    /// Erase the last typed character or recognized word of the draft.
    Backspace,
    /// Append a typed character to the draft.
    Char(char),
    /// Any other key; ignored.
    Other,
}

/// Background or input events delivered to the session.
#[derive(Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Model download reported progress in bytes.
    DownloadProgress {
        /// Bytes downloaded so far.
        downloaded_bytes: u64,
        /// Total bytes of the model package.
        total_bytes: u64,
    },
    /// Model download and verification finished.
    DownloadFinished {
        /// Whether the welcome intro was already shown.
        intro_seen: bool,
    },
    /// Model download or verification failed.
    DownloadFailed,
    /// The recognizer finished loading.
    ModelReady,
    /// The recognizer failed to load.
    ModelFailed,
    /// The recognizer produced cumulative partial text.
    Partial(String),
    /// The recognizer produced the final text.
    Final(String),
    /// No microphone or capture permission is available.
    NoMic,
    /// The empty-draft hint time elapsed.
    HintExpired,
    /// The typing pause elapsed; merge the latest held partial.
    TypingPaused,
}

/// Side effect the window adapter performs for the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Start or restart the model download in the background.
    StartDownload,
    /// Persist `intro_seen = true` in `config.toml`.
    PersistIntro,
    /// Start microphone capture and a fresh recognition engine.
    StartRecording,
    /// Stop capture and ask the engine for the final text.
    FinishRecognition,
    /// Persist the chosen microphone identifier.
    PersistMicrophone(String),
    /// Persist the chosen Wayland paste shortcut.
    PersistPasteShortcut(PasteShortcut),
    /// Restart capture with the stored microphone, keeping the running engine.
    RestartCapture,
    /// Remove the window and quit the process.
    Exit,
}

/// Popover shown over the record window; at most one is open at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Popover {
    /// Microphone device list.
    Microphone,
    /// Wayland paste shortcut choice.
    PasteShortcut,
}

/// Pure state of one session: lifecycle state, draft, window flags and result.
#[derive(Clone)]
pub struct Session {
    state: AppState,
    editor: DraftEditor,
    empty_hint: bool,
    popover: Option<Popover>,
    final_text: Option<String>,
    insert_error: Option<InsertError>,
    deferred: bool,
    pending_partial: Option<String>,
}

impl Session {
    /// Creates a session in `state` and the effects needed to begin it.
    #[must_use]
    pub fn new(state: AppState) -> (Self, Vec<Effect>) {
        let effects = match state {
            AppState::Download { .. } => vec![Effect::StartDownload],
            AppState::Record(RecordPhase::Preparing) => vec![Effect::StartRecording],
            _ => Vec::new(),
        };
        let session = Self {
            state,
            editor: DraftEditor::new(),
            empty_hint: false,
            popover: None,
            final_text: None,
            insert_error: None,
            deferred: false,
            pending_partial: None,
        };
        (session, effects)
    }

    /// Current lifecycle state.
    #[must_use]
    pub fn state(&self) -> AppState {
        self.state
    }

    /// Visible draft text after user edits.
    #[must_use]
    pub fn draft(&self) -> String {
        self.editor.draft()
    }

    /// Whether the visible draft has no non-whitespace characters.
    #[must_use]
    pub fn draft_is_empty(&self) -> bool {
        self.editor.is_empty()
    }

    /// Whether the empty-draft hint is currently shown.
    #[must_use]
    pub fn empty_hint(&self) -> bool {
        self.empty_hint
    }

    /// Whether incoming partials are held while the user types.
    #[must_use]
    pub fn partials_paused(&self) -> bool {
        self.deferred
    }

    /// Whether the microphone popover is open.
    #[must_use]
    pub fn mic_popover_open(&self) -> bool {
        self.popover == Some(Popover::Microphone)
    }

    /// Whether the Wayland paste-shortcut popover is open.
    #[must_use]
    pub fn paste_popover_open(&self) -> bool {
        self.popover == Some(Popover::PasteShortcut)
    }

    /// Final text once the recognizer produced it.
    #[must_use]
    pub fn final_text(&self) -> Option<&str> {
        self.final_text.as_deref()
    }

    /// Why the last insertion preparation failed while the window stays visible.
    #[must_use]
    pub fn insert_error(&self) -> Option<InsertError> {
        self.insert_error
    }

    /// Applies one abstract key press.
    pub fn press(&mut self, key: Key) -> Vec<Effect> {
        match key {
            Key::Escape => self.press_escape(),
            Key::Enter => self.press_finish(),
            Key::Backspace => self.press_backspace(),
            Key::Char(ch) => self.press_char(ch),
            Key::Other => Vec::new(),
        }
    }

    /// Applies one background or input event.
    pub fn event(&mut self, event: SessionEvent) -> Vec<Effect> {
        match event {
            SessionEvent::DownloadProgress {
                downloaded_bytes,
                total_bytes,
            } => {
                self.apply_event(Event::DownloadProgress {
                    downloaded_bytes,
                    total_bytes,
                });
                Vec::new()
            }
            SessionEvent::DownloadFinished { intro_seen } => {
                let was_download = matches!(self.state, AppState::Download { .. });
                let changed = self.apply_event(Event::DownloadFinished { intro_seen });
                if changed
                    && was_download
                    && matches!(self.state, AppState::Record(RecordPhase::Preparing))
                {
                    vec![Effect::StartRecording]
                } else {
                    Vec::new()
                }
            }
            SessionEvent::DownloadFailed => {
                self.apply_event(Event::DownloadFailed);
                Vec::new()
            }
            SessionEvent::ModelReady => {
                self.apply_event(Event::ModelReady);
                Vec::new()
            }
            SessionEvent::ModelFailed => {
                self.apply_event(Event::ModelFailed);
                Vec::new()
            }
            SessionEvent::Partial(text) => {
                if matches!(self.state, AppState::Record(_)) {
                    if self.deferred {
                        self.pending_partial = Some(text);
                    } else if self.editor.apply_partial(&text) {
                        self.empty_hint = false;
                    }
                }
                Vec::new()
            }
            SessionEvent::Final(text) => self.complete_final(&text),
            SessionEvent::NoMic => {
                self.apply_event(Event::NoMic);
                Vec::new()
            }
            SessionEvent::HintExpired => {
                self.empty_hint = false;
                Vec::new()
            }
            SessionEvent::TypingPaused => {
                if matches!(self.state, AppState::Record(_)) {
                    self.deferred = false;
                    self.flush_pending_partial();
                }
                Vec::new()
            }
        }
    }

    /// «Попробовать» on the welcome screen: persist intro and start recording.
    pub fn try_start(&mut self) -> Vec<Effect> {
        if self.state != AppState::Welcome {
            return Vec::new();
        }
        if self.apply_event(Event::Try)
            && matches!(self.state, AppState::Record(RecordPhase::Preparing))
        {
            vec![Effect::PersistIntro, Effect::StartRecording]
        } else {
            Vec::new()
        }
    }

    /// Retry after a download failure or a model load error.
    pub fn retry(&mut self) -> Vec<Effect> {
        let allowed = matches!(self.state, AppState::Error)
            || matches!(self.state, AppState::Download { failed: true, .. });
        if !allowed {
            return Vec::new();
        }
        if self.apply_event(Event::Retry) && matches!(self.state, AppState::Download { .. }) {
            vec![Effect::StartDownload]
        } else {
            Vec::new()
        }
    }

    /// «Повторить» on the no-mic screen: restart capture and the engine.
    pub fn retry_microphone(&mut self) -> Vec<Effect> {
        if self.state != AppState::NoMic {
            return Vec::new();
        }
        if self.apply_event(Event::MicRetry) {
            vec![Effect::StartRecording]
        } else {
            Vec::new()
        }
    }

    /// Choosing a microphone in the popover: persist it and restart capture.
    pub fn choose_microphone(&mut self, device_id: &str) -> Vec<Effect> {
        match self.state {
            AppState::Record(_) => {
                self.popover = None;
                vec![
                    Effect::PersistMicrophone(device_id.to_owned()),
                    Effect::RestartCapture,
                ]
            }
            AppState::NoMic => {
                self.popover = None;
                if self.apply_event(Event::MicRetry) {
                    vec![
                        Effect::PersistMicrophone(device_id.to_owned()),
                        Effect::StartRecording,
                    ]
                } else {
                    vec![Effect::PersistMicrophone(device_id.to_owned())]
                }
            }
            _ => Vec::new(),
        }
    }

    /// «Не вижу микрофон»: close the popover and enter `no-mic` when recording.
    pub fn no_microphone(&mut self) -> Vec<Effect> {
        self.popover = None;
        if matches!(self.state, AppState::Record(_)) {
            self.apply_event(Event::NoMic);
        }
        Vec::new()
    }

    /// Opens the microphone popover in states that show the microphone chip.
    pub fn open_microphone_popover(&mut self) {
        if matches!(self.state, AppState::Record(_) | AppState::NoMic) {
            self.popover = Some(Popover::Microphone);
        }
    }

    /// Closes the microphone popover.
    pub fn close_microphone_popover(&mut self) {
        if self.popover == Some(Popover::Microphone) {
            self.popover = None;
        }
    }

    /// Toggles the microphone popover in states that show the microphone chip.
    pub fn toggle_microphone_popover(&mut self) {
        if self.mic_popover_open() {
            self.popover = None;
        } else {
            self.open_microphone_popover();
        }
    }

    /// Opens the Wayland paste-shortcut popover in states that show the chip.
    pub fn open_paste_popover(&mut self) {
        if matches!(self.state, AppState::Record(_) | AppState::NoMic) {
            self.popover = Some(Popover::PasteShortcut);
        }
    }

    /// Closes the Wayland paste-shortcut popover.
    pub fn close_paste_popover(&mut self) {
        if self.popover == Some(Popover::PasteShortcut) {
            self.popover = None;
        }
    }

    /// Toggles the Wayland paste-shortcut popover.
    pub fn toggle_paste_popover(&mut self) {
        if self.paste_popover_open() {
            self.popover = None;
        } else {
            self.open_paste_popover();
        }
    }

    /// Choosing a Wayland paste shortcut in the popover: persist it and close
    /// the popover.
    pub fn choose_paste_shortcut(&mut self, shortcut: PasteShortcut) -> Vec<Effect> {
        if !matches!(self.state, AppState::Record(_) | AppState::NoMic) {
            return Vec::new();
        }
        self.popover = None;
        vec![Effect::PersistPasteShortcut(shortcut)]
    }

    /// Applies the final text and moves `finalizing` to the hidden `inserting`.
    fn complete_final(&mut self, text: &str) -> Vec<Effect> {
        if self.state != AppState::Finalizing {
            return Vec::new();
        }
        let draft = self.editor.apply_final(text);
        self.final_text = Some(draft);
        self.apply_event(Event::FinalTextReady);
        Vec::new()
    }

    /// Marks insertion finished after paste and clipboard restore:
    /// `inserting` becomes `closed(inserted)`. The insertion task quits the
    /// process right after this, so there is no closed screen.
    pub fn insertion_done(&mut self) {
        if self.state == AppState::Inserting {
            self.apply_event(Event::InsertionDone);
        }
    }

    /// Records an insertion preparation failure and keeps the failure screen
    /// visible while the session stays in `inserting`.
    pub fn insertion_failed(&mut self, error: InsertError) {
        if self.state == AppState::Inserting {
            self.insert_error = Some(error);
        }
    }

    /// Clears the insertion failure so retrying prepares the same final text.
    pub fn retry_insertion(&mut self) {
        if self.state == AppState::Inserting {
            self.insert_error = None;
        }
    }

    fn press_escape(&mut self) -> Vec<Effect> {
        if self.popover.is_some() {
            self.popover = None;
            return Vec::new();
        }
        if self.apply_event(Event::Cancel)
            && matches!(self.state, AppState::Closed(Outcome::Cancelled))
        {
            vec![Effect::Exit]
        } else {
            Vec::new()
        }
    }

    fn press_finish(&mut self) -> Vec<Effect> {
        if !matches!(self.state, AppState::Record(_)) {
            return Vec::new();
        }
        // Speech recognized while typing still leads to completion.
        self.flush_pending_partial();
        if self.editor.is_empty() {
            self.apply_event(Event::FinishRequested { draft_empty: true });
            self.empty_hint = true;
            return Vec::new();
        }
        self.empty_hint = false;
        if self.apply_event(Event::FinishRequested { draft_empty: false }) {
            vec![Effect::FinishRecognition]
        } else {
            Vec::new()
        }
    }

    fn press_backspace(&mut self) -> Vec<Effect> {
        if !matches!(self.state, AppState::Record(_)) {
            return Vec::new();
        }
        if self.editor.backspace() {
            self.empty_hint = false;
            self.deferred = true;
        }
        Vec::new()
    }

    fn press_char(&mut self, ch: char) -> Vec<Effect> {
        if !matches!(self.state, AppState::Record(_)) {
            return Vec::new();
        }
        if self.editor.type_char(ch) {
            self.empty_hint = false;
            self.deferred = true;
        }
        Vec::new()
    }

    /// Merges the latest partial held during typing into the editor.
    fn flush_pending_partial(&mut self) {
        if let Some(text) = self.pending_partial.take()
            && self.editor.apply_partial(&text)
        {
            self.empty_hint = false;
        }
    }

    /// Reduces one lifecycle event and clears flags that only apply while recording.
    fn apply_event(&mut self, event: Event) -> bool {
        let before = self.state;
        let after = reduce(before, event);
        self.state = after;
        if after == before {
            return false;
        }
        if event == Event::MicRetry && before == AppState::NoMic {
            // A retry starts a fresh recognizer stream, so the old draft's
            // edits cannot be reconciled against the new raw partial text.
            self.editor.reset();
        }
        self.popover = None;
        if !matches!(after, AppState::Record(_)) {
            self.empty_hint = false;
            self.deferred = false;
            self.pending_partial = None;
        }
        if !matches!(after, AppState::Inserting) {
            self.insert_error = None;
        }
        true
    }
}

/// Rounded megabytes of downloaded model data, rounded to the nearest megabyte.
#[must_use]
pub fn download_megabytes(downloaded_bytes: u64) -> u64 {
    downloaded_bytes.saturating_add(500_000) / 1_000_000
}

/// Integer download percentage clamped to `0..=100`, or `0` before the total is known.
#[must_use]
pub fn download_percent(downloaded_bytes: u64, total_bytes: u64) -> u64 {
    if total_bytes == 0 {
        return 0;
    }
    let percent = u128::from(downloaded_bytes) * 100 / u128::from(total_bytes);
    u64::try_from(percent.min(100)).unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use murlyka_core::lifecycle::startup_state;

    use super::*;

    fn session_at(state: AppState) -> Session {
        Session::new(state).0
    }

    fn preparing() -> Session {
        session_at(AppState::Record(RecordPhase::Preparing))
    }

    fn listening() -> Session {
        session_at(AppState::Record(RecordPhase::Listening))
    }

    fn download(downloaded_bytes: u64, total_bytes: u64, failed: bool) -> AppState {
        AppState::Download {
            downloaded_bytes,
            total_bytes,
            failed,
        }
    }

    #[test]
    fn startup_state_selects_initial_effects() {
        let (session, effects) = Session::new(startup_state(false, false));
        assert!(matches!(
            session.state(),
            AppState::Download { failed: false, .. }
        ));
        assert_eq!(effects, vec![Effect::StartDownload]);

        let (session, effects) = Session::new(startup_state(false, true));
        assert!(matches!(
            session.state(),
            AppState::Download { failed: false, .. }
        ));
        assert_eq!(effects, vec![Effect::StartDownload]);

        let (session, effects) = Session::new(startup_state(true, false));
        assert_eq!(session.state(), AppState::Welcome);
        assert!(effects.is_empty(), "welcome must wait for «Попробовать»");

        let (session, effects) = Session::new(startup_state(true, true));
        assert_eq!(session.state(), AppState::Record(RecordPhase::Preparing));
        assert_eq!(effects, vec![Effect::StartRecording]);
    }

    #[test]
    fn welcome_try_persists_intro_and_starts_recording() {
        let mut session = session_at(AppState::Welcome);
        assert!(session.press(Key::Enter).is_empty());
        assert!(session.press(Key::Char(' ')).is_empty());
        assert!(session.press(Key::Char('a')).is_empty());
        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.state(), AppState::Welcome);

        assert_eq!(
            session.try_start(),
            vec![Effect::PersistIntro, Effect::StartRecording]
        );
        assert_eq!(session.state(), AppState::Record(RecordPhase::Preparing));
        assert!(session.try_start().is_empty());
        assert_eq!(
            session.press(Key::Escape),
            vec![Effect::Exit],
            "Esc cancels even from preparing"
        );
    }

    #[test]
    fn download_progress_failure_and_retry() {
        let mut session = session_at(download(0, 0, false));
        assert_eq!(
            session.event(SessionEvent::DownloadProgress {
                downloaded_bytes: 25,
                total_bytes: 100,
            }),
            Vec::new()
        );
        assert_eq!(session.state(), download(25, 100, false));

        assert!(session.event(SessionEvent::DownloadFailed).is_empty());
        assert_eq!(session.state(), download(25, 100, true));

        assert_eq!(session.retry(), vec![Effect::StartDownload]);
        assert_eq!(session.state(), download(0, 100, false));

        assert!(
            session
                .event(SessionEvent::DownloadFinished { intro_seen: false })
                .is_empty()
        );
        assert_eq!(session.state(), AppState::Welcome);
        assert!(session.retry().is_empty(), "retry is ignored on welcome");

        let mut session = session_at(download(100, 100, false));
        assert_eq!(
            session.event(SessionEvent::DownloadFinished { intro_seen: true }),
            vec![Effect::StartRecording]
        );
        assert_eq!(session.state(), AppState::Record(RecordPhase::Preparing));
    }

    #[test]
    fn download_finished_in_other_states_is_ignored() {
        let mut session = session_at(AppState::Welcome);
        assert!(
            session
                .event(SessionEvent::DownloadFinished { intro_seen: true })
                .is_empty()
        );
        assert_eq!(session.state(), AppState::Welcome);
    }

    #[test]
    fn model_ready_failure_and_error_retry() {
        let mut session = preparing();
        assert!(session.event(SessionEvent::ModelReady).is_empty());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));

        let mut session = preparing();
        assert!(session.event(SessionEvent::ModelFailed).is_empty());
        assert_eq!(session.state(), AppState::Error);
        assert_eq!(session.retry(), vec![Effect::StartDownload]);
        assert_eq!(session.state(), download(0, 0, false));
    }

    #[test]
    fn record_edits_reconcile_partials_and_finish() {
        let mut session = listening();
        assert!(
            session
                .event(SessionEvent::Partial("который час".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "который час");

        assert!(session.press(Key::Char('?')).is_empty());
        assert_eq!(session.draft(), "который час?");
        assert!(session.partials_paused());

        assert!(
            session
                .event(SessionEvent::Partial("который час дня".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "который час?", "typing holds partials");
        assert!(session.event(SessionEvent::TypingPaused).is_empty());
        assert!(!session.partials_paused());
        assert_eq!(session.draft(), "который час? дня");

        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "который час?");
        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "который час");
        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "который");
        assert!(session.partials_paused());

        assert!(
            session
                .event(SessionEvent::Partial("который час дня и ночи".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "который");
        assert!(session.event(SessionEvent::TypingPaused).is_empty());
        assert_eq!(session.draft(), "который и ночи");

        assert!(session.press(Key::Other).is_empty());
        assert_eq!(session.draft(), "который и ночи");

        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);

        // Edits, partials and finish requests are ignored in finalizing.
        assert!(session.press(Key::Backspace).is_empty());
        assert!(session.press(Key::Char('!')).is_empty());
        assert!(session.press(Key::Char(' ')).is_empty());
        assert!(
            session
                .event(SessionEvent::Partial(
                    "который час дня и ночи и утра".to_owned()
                ))
                .is_empty()
        );
        assert_eq!(session.draft(), "который и ночи");
        assert_eq!(session.state(), AppState::Finalizing);

        assert_eq!(session.press(Key::Escape), vec![Effect::Exit]);
        assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));
    }

    #[test]
    fn space_types_space_and_enter_finishes() {
        let mut session = listening();
        session.event(SessionEvent::Partial("утро".to_owned()));
        assert!(session.press(Key::Char(' ')).is_empty());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert_eq!(session.draft(), "утро");
        assert!(session.partials_paused());
        assert!(session.press(Key::Char('д')).is_empty());
        assert_eq!(session.draft(), "утро д");
        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);
    }

    #[test]
    fn empty_finish_sets_hint_until_expiry_edit_or_leaving() {
        let mut session = listening();
        assert!(session.press(Key::Enter).is_empty());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert!(session.empty_hint());

        assert!(session.event(SessionEvent::HintExpired).is_empty());
        assert!(!session.empty_hint());

        assert!(session.press(Key::Char(' ')).is_empty());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert_eq!(session.draft(), "");
        assert!(!session.empty_hint(), "space on empty shows no hint");
        assert!(!session.partials_paused());

        assert!(session.press(Key::Enter).is_empty());
        assert!(session.empty_hint());
        session.event(SessionEvent::Partial("привет".to_owned()));
        assert!(!session.empty_hint(), "a draft edit clears the hint");
        assert_eq!(session.draft(), "привет");

        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "");
        assert!(session.press(Key::Enter).is_empty());
        assert!(session.empty_hint());
        assert!(session.press(Key::Char('?')).is_empty());
        assert_eq!(session.draft(), "", "sign on empty is ignored");
        assert!(session.empty_hint(), "ignored char keeps the hint");

        assert!(session.event(SessionEvent::NoMic).is_empty());
        assert_eq!(session.state(), AppState::NoMic);
        assert!(!session.empty_hint(), "leaving recording clears the hint");
        assert!(!session.partials_paused());
    }

    #[test]
    fn partials_held_while_typing_and_latest_merges_after_pause() {
        let mut session = listening();
        session.event(SessionEvent::Partial("утро".to_owned()));
        assert!(!session.partials_paused());

        assert!(session.press(Key::Char('k')).is_empty());
        assert_eq!(session.draft(), "утро k");
        assert!(session.partials_paused());

        assert!(
            session
                .event(SessionEvent::Partial("утро день".to_owned()))
                .is_empty()
        );
        assert!(
            session
                .event(SessionEvent::Partial("утро день вечер".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "утро k", "partials stay hidden");
        assert!(session.partials_paused());

        assert!(session.event(SessionEvent::TypingPaused).is_empty());
        assert!(!session.partials_paused());
        assert_eq!(session.draft(), "утро k день вечер");

        assert!(
            session
                .event(SessionEvent::Partial("утро день вечер ночь".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "утро k день вечер ночь");
    }

    #[test]
    fn enter_flushes_pending_partial_before_empty_check() {
        let mut session = listening();
        assert!(session.press(Key::Char('k')).is_empty());
        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "");
        assert!(session.partials_paused());
        assert!(
            session
                .event(SessionEvent::Partial("привет".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "");

        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);
        assert!(!session.empty_hint());
        assert!(!session.partials_paused());
    }

    #[test]
    fn final_text_includes_speech_spoken_while_typing() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе".to_owned()));
        assert!(session.press(Key::Char('k')).is_empty());
        assert!(
            session
                .event(SessionEvent::Partial("доброе утро".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "доброе k");

        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);
        assert!(
            session
                .event(SessionEvent::Final("доброе утро дома".to_owned()))
                .is_empty()
        );
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(session.final_text(), Some("доброе k утро дома"));
    }

    #[test]
    fn backspace_pauses_partials_like_typing() {
        let mut session = listening();
        session.event(SessionEvent::Partial("утро день".to_owned()));
        assert!(session.press(Key::Backspace).is_empty());
        assert_eq!(session.draft(), "утро");
        assert!(session.partials_paused());
        assert!(
            session
                .event(SessionEvent::Partial("утро день вечер".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "утро");
        assert!(session.event(SessionEvent::TypingPaused).is_empty());
        assert_eq!(session.draft(), "утро вечер");
    }

    #[test]
    fn ignored_typing_does_not_pause_partials() {
        let mut session = listening();
        assert!(session.press(Key::Char(' ')).is_empty());
        assert!(session.press(Key::Backspace).is_empty());
        assert!(session.press(Key::Char('?')).is_empty());
        assert!(!session.partials_paused());
        assert!(
            session
                .event(SessionEvent::Partial("утро".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "утро");
    }

    #[test]
    fn leaving_recording_clears_deferral() {
        let mut session = listening();
        session.event(SessionEvent::Partial("утро".to_owned()));
        assert!(session.press(Key::Char('k')).is_empty());
        assert!(
            session
                .event(SessionEvent::Partial("утро день".to_owned()))
                .is_empty()
        );
        assert!(session.partials_paused());
        assert!(session.event(SessionEvent::NoMic).is_empty());
        assert_eq!(session.state(), AppState::NoMic);
        assert!(!session.partials_paused());

        assert_eq!(session.retry_microphone(), vec![Effect::StartRecording]);
        assert!(
            session
                .event(SessionEvent::Partial("новое".to_owned()))
                .is_empty()
        );
        assert_eq!(session.draft(), "новое");
    }

    #[test]
    fn hint_survives_preparing_to_listening() {
        let mut session = preparing();
        assert!(session.press(Key::Enter).is_empty());
        assert!(session.empty_hint());
        assert!(session.event(SessionEvent::ModelReady).is_empty());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert!(session.empty_hint(), "still recording keeps the hint");

        session.event(SessionEvent::Partial("слово".to_owned()));
        assert!(!session.empty_hint(), "a partial clears the hint");
        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);
        assert!(!session.empty_hint());
    }

    #[test]
    fn hint_expiry_without_hint_is_harmless() {
        let mut session = listening();
        assert!(session.event(SessionEvent::HintExpired).is_empty());
        assert!(!session.empty_hint());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
    }

    #[test]
    fn ignored_keys_in_every_state() {
        let states = [
            download(0, 0, false),
            download(1, 2, true),
            AppState::Welcome,
            AppState::Finalizing,
            AppState::NoMic,
            AppState::Error,
            AppState::Inserting,
            AppState::Closed(Outcome::Inserted),
            AppState::Closed(Outcome::Cancelled),
        ];
        for state in states {
            for key in [
                Key::Other,
                Key::Enter,
                Key::Char(' '),
                Key::Char('a'),
                Key::Char('?'),
                Key::Backspace,
            ] {
                let mut session = session_at(state);
                let effects = session.press(key);
                assert!(
                    effects.is_empty(),
                    "state={state:?}, key={key:?}, effects={effects:?}"
                );
                assert_eq!(session.state(), state, "state={state:?}, key={key:?}");
                assert_eq!(session.draft(), "", "state={state:?}, key={key:?}");
            }
        }

        for state in [
            AppState::Record(RecordPhase::Preparing),
            AppState::Record(RecordPhase::Listening),
        ] {
            for key in [
                Key::Other,
                Key::Enter,
                Key::Char(' '),
                Key::Char('?'),
                Key::Backspace,
            ] {
                let mut session = session_at(state);
                let effects = session.press(key);
                assert!(
                    effects.is_empty(),
                    "state={state:?}, key={key:?}, effects={effects:?}"
                );
                assert_eq!(session.state(), state, "state={state:?}, key={key:?}");
                assert_eq!(session.draft(), "", "state={state:?}, key={key:?}");
            }
        }
    }

    #[test]
    fn escape_closes_popover_first_then_cancels() {
        let mut session = listening();
        session.open_microphone_popover();
        assert!(session.mic_popover_open());

        assert!(session.press(Key::Escape).is_empty());
        assert!(!session.mic_popover_open());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));

        assert_eq!(session.press(Key::Escape), vec![Effect::Exit]);
        assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));

        assert!(session.press(Key::Escape).is_empty());
        assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));
    }

    #[test]
    fn escape_cancels_every_non_closed_state() {
        let states = [
            download(0, 0, false),
            download(1, 2, true),
            AppState::Welcome,
            AppState::Record(RecordPhase::Preparing),
            AppState::Record(RecordPhase::Listening),
            AppState::Finalizing,
            AppState::NoMic,
            AppState::Error,
            AppState::Inserting,
        ];
        for state in states {
            let mut session = session_at(state);
            assert_eq!(
                session.press(Key::Escape),
                vec![Effect::Exit],
                "state={state:?}"
            );
            assert_eq!(
                session.state(),
                AppState::Closed(Outcome::Cancelled),
                "state={state:?}"
            );
        }
        for state in [
            AppState::Closed(Outcome::Inserted),
            AppState::Closed(Outcome::Cancelled),
        ] {
            let mut session = session_at(state);
            assert!(session.press(Key::Escape).is_empty());
            assert_eq!(session.state(), state);
        }
    }

    #[test]
    fn escape_in_nomic_with_popover_closes_popover_first() {
        let mut session = session_at(AppState::NoMic);
        session.open_microphone_popover();
        assert!(session.mic_popover_open());
        assert!(session.press(Key::Escape).is_empty());
        assert!(!session.mic_popover_open());
        assert_eq!(session.state(), AppState::NoMic);

        assert_eq!(session.press(Key::Escape), vec![Effect::Exit]);
        assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));
    }

    #[test]
    fn popover_opens_only_while_recording_or_nomic() {
        let mut session = session_at(AppState::Welcome);
        session.open_microphone_popover();
        assert!(!session.mic_popover_open());
        session.toggle_microphone_popover();
        assert!(!session.mic_popover_open());

        let mut session = listening();
        session.toggle_microphone_popover();
        assert!(session.mic_popover_open());
        session.toggle_microphone_popover();
        assert!(!session.mic_popover_open());

        let mut session = session_at(AppState::NoMic);
        session.open_microphone_popover();
        assert!(session.mic_popover_open());

        let mut session = listening();
        session.open_microphone_popover();
        session.event(SessionEvent::Partial("слово".to_owned()));
        assert!(session.mic_popover_open(), "draft edits keep the popover");
        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert!(!session.mic_popover_open(), "entering finalizing closes it");
    }

    #[test]
    fn paste_popover_opens_and_toggles_only_while_recording_or_nomic() {
        let mut session = session_at(AppState::Welcome);
        session.open_paste_popover();
        assert!(!session.paste_popover_open());

        let mut session = listening();
        session.toggle_paste_popover();
        assert!(session.paste_popover_open());
        session.toggle_paste_popover();
        assert!(!session.paste_popover_open());

        let mut session = session_at(AppState::NoMic);
        session.open_paste_popover();
        assert!(session.paste_popover_open());
        session.event(SessionEvent::DownloadProgress {
            downloaded_bytes: 0,
            total_bytes: 1,
        });
        assert!(session.paste_popover_open(), "unrelated events keep it");
    }

    #[test]
    fn only_one_popover_is_open_at_a_time() {
        let mut session = listening();
        session.open_microphone_popover();
        session.open_paste_popover();
        assert!(session.paste_popover_open());
        assert!(!session.mic_popover_open());

        session.open_microphone_popover();
        assert!(session.mic_popover_open());
        assert!(!session.paste_popover_open());

        session.toggle_paste_popover();
        assert!(session.paste_popover_open());
        assert!(!session.mic_popover_open());

        session.close_microphone_popover();
        assert!(
            session.paste_popover_open(),
            "closing the other popover is a no-op"
        );
        session.close_paste_popover();
        assert!(!session.paste_popover_open());
    }

    #[test]
    fn escape_closes_paste_popover_first_then_cancels() {
        for state in [AppState::Record(RecordPhase::Listening), AppState::NoMic] {
            let mut session = session_at(state);
            session.open_paste_popover();
            assert!(session.paste_popover_open());
            assert!(session.press(Key::Escape).is_empty());
            assert!(!session.paste_popover_open());
            assert_eq!(session.state(), state);

            assert_eq!(session.press(Key::Escape), vec![Effect::Exit]);
            assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));
        }
    }

    #[test]
    fn paste_shortcut_choice_persists_and_closes_popover() {
        let mut session = listening();
        session.open_paste_popover();
        assert_eq!(
            session.choose_paste_shortcut(PasteShortcut::CtrlShiftV),
            vec![Effect::PersistPasteShortcut(PasteShortcut::CtrlShiftV)]
        );
        assert!(!session.paste_popover_open());
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));

        let mut session = session_at(AppState::NoMic);
        session.open_paste_popover();
        assert_eq!(
            session.choose_paste_shortcut(PasteShortcut::CtrlV),
            vec![Effect::PersistPasteShortcut(PasteShortcut::CtrlV)]
        );
        assert!(!session.paste_popover_open());
        assert_eq!(session.state(), AppState::NoMic);

        let mut session = session_at(AppState::Welcome);
        assert!(
            session
                .choose_paste_shortcut(PasteShortcut::CtrlV)
                .is_empty()
        );
    }

    #[test]
    fn entering_finalizing_closes_paste_popover() {
        let mut session = listening();
        session.event(SessionEvent::Partial("слово".to_owned()));
        session.open_paste_popover();
        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert!(!session.paste_popover_open());
    }

    #[test]
    fn microphone_choice_and_nomic_actions() {
        let mut session = listening();
        session.open_microphone_popover();
        assert_eq!(
            session.choose_microphone("alsa:hw:2,0"),
            vec![
                Effect::PersistMicrophone("alsa:hw:2,0".to_owned()),
                Effect::RestartCapture,
            ]
        );
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert!(!session.mic_popover_open());

        let mut session = session_at(AppState::NoMic);
        session.open_microphone_popover();
        assert_eq!(
            session.choose_microphone("alsa:hw:2,0"),
            vec![
                Effect::PersistMicrophone("alsa:hw:2,0".to_owned()),
                Effect::StartRecording,
            ]
        );
        assert_eq!(session.state(), AppState::Record(RecordPhase::Preparing));
        assert!(!session.mic_popover_open());

        let mut session = session_at(AppState::NoMic);
        assert_eq!(session.retry_microphone(), vec![Effect::StartRecording]);
        assert_eq!(session.state(), AppState::Record(RecordPhase::Preparing));
        assert!(session.retry_microphone().is_empty());

        let mut session = listening();
        session.open_microphone_popover();
        assert!(session.no_microphone().is_empty());
        assert_eq!(session.state(), AppState::NoMic);
        assert!(!session.mic_popover_open());

        let mut session = session_at(AppState::NoMic);
        session.open_microphone_popover();
        assert!(session.no_microphone().is_empty());
        assert_eq!(session.state(), AppState::NoMic);
        assert!(!session.mic_popover_open());

        let mut session = session_at(AppState::Welcome);
        assert!(session.no_microphone().is_empty());
        assert_eq!(session.state(), AppState::Welcome);
        assert!(session.choose_microphone("mic").is_empty());
        assert!(session.retry_microphone().is_empty());
    }

    #[test]
    fn retry_from_no_mic_starts_with_a_fresh_draft() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        session.press(Key::Backspace);
        assert_eq!(session.draft(), "доброе");
        session.event(SessionEvent::NoMic);
        assert_eq!(session.state(), AppState::NoMic);
        assert_eq!(session.retry_microphone(), vec![Effect::StartRecording]);
        session.event(SessionEvent::Partial("новый текст".to_owned()));
        assert_eq!(session.draft(), "новый текст");

        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        session.press(Key::Backspace);
        session.event(SessionEvent::NoMic);
        assert_eq!(
            session.choose_microphone("mic"),
            vec![
                Effect::PersistMicrophone("mic".to_owned()),
                Effect::StartRecording,
            ]
        );
        session.event(SessionEvent::Partial("другой текст".to_owned()));
        assert_eq!(session.draft(), "другой текст");
    }

    #[test]
    fn choosing_microphone_while_recording_keeps_the_draft() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        session.press(Key::Backspace);
        assert_eq!(
            session.choose_microphone("mic"),
            vec![
                Effect::PersistMicrophone("mic".to_owned()),
                Effect::RestartCapture,
            ]
        );
        assert_eq!(session.draft(), "доброе");
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        assert_eq!(session.draft(), "доброе");
    }

    #[test]
    fn final_text_flows_through_draft_editor_to_closed() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        assert!(session.press(Key::Backspace).is_empty());
        assert!(session.press(Key::Char('?')).is_empty());
        assert_eq!(session.draft(), "доброе?");
        assert_eq!(session.press(Key::Enter), vec![Effect::FinishRecognition]);
        assert_eq!(session.state(), AppState::Finalizing);

        assert!(
            session
                .event(SessionEvent::Final("доброе утро".to_owned()))
                .is_empty()
        );
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(session.final_text(), Some("доброе?"));
        assert_eq!(session.draft(), "доброе?");

        session.insertion_done();
        assert_eq!(session.state(), AppState::Closed(Outcome::Inserted));
        session.insertion_done();
        assert_eq!(session.state(), AppState::Closed(Outcome::Inserted));
    }

    #[test]
    fn insertion_failure_keeps_inserting_and_retry_clears_it() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        session.press(Key::Enter);
        session.event(SessionEvent::Final("доброе утро".to_owned()));
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(session.insert_error(), None);

        session.insertion_failed(InsertError::ClipboardUnavailable);
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(
            session.insert_error(),
            Some(InsertError::ClipboardUnavailable)
        );
        assert_eq!(session.final_text(), Some("доброе утро"));

        session.retry_insertion();
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(session.insert_error(), None);
        assert_eq!(
            session.final_text(),
            Some("доброе утро"),
            "retry reuses the same final text"
        );

        session.insertion_failed(InsertError::InputUnavailable);
        assert_eq!(session.insert_error(), Some(InsertError::InputUnavailable));
        session.retry_insertion();
        assert_eq!(session.insert_error(), None);
    }

    #[test]
    fn insertion_failure_is_ignored_outside_inserting() {
        let mut session = listening();
        assert!(session.insert_error().is_none());
        session.insertion_failed(InsertError::ClipboardUnavailable);
        assert!(session.insert_error().is_none());
        session.insertion_failed(InsertError::ClipboardUnavailable);
        session.retry_insertion();
        assert_eq!(session.state(), AppState::Record(RecordPhase::Listening));
        assert!(session.insert_error().is_none());
    }

    #[test]
    fn escape_after_insertion_failure_cancels_and_keeps_final_text() {
        let mut session = listening();
        session.event(SessionEvent::Partial("доброе утро".to_owned()));
        session.press(Key::Enter);
        session.event(SessionEvent::Final("доброе утро".to_owned()));
        session.insertion_failed(InsertError::ClipboardWriteFailed);
        assert_eq!(session.state(), AppState::Inserting);
        assert!(session.insert_error().is_some());

        assert_eq!(session.press(Key::Escape), vec![Effect::Exit]);
        assert_eq!(session.state(), AppState::Closed(Outcome::Cancelled));
        assert_eq!(session.final_text(), Some("доброе утро"));
        assert!(session.insert_error().is_none());
    }

    #[test]
    fn empty_final_keeps_current_draft() {
        let mut session = listening();
        session.event(SessionEvent::Partial("который час".to_owned()));
        session.press(Key::Char('?'));
        session.press(Key::Enter);
        assert_eq!(session.state(), AppState::Finalizing);

        assert!(session.event(SessionEvent::Final(String::new())).is_empty());
        assert_eq!(session.state(), AppState::Inserting);
        assert_eq!(session.final_text(), Some("который час?"));
    }

    #[test]
    fn final_text_is_ignored_outside_finalizing() {
        for state in [
            AppState::Record(RecordPhase::Listening),
            AppState::Welcome,
            AppState::NoMic,
            AppState::Error,
            AppState::Closed(Outcome::Cancelled),
        ] {
            let mut session = session_at(state);
            assert!(
                session
                    .event(SessionEvent::Final("текст".to_owned()))
                    .is_empty()
            );
            assert_eq!(session.state(), state);
            assert_eq!(session.final_text(), None);
        }
    }

    #[test]
    fn insertion_done_requires_inserting() {
        let mut session = session_at(AppState::Finalizing);
        session.insertion_done();
        assert_eq!(session.state(), AppState::Finalizing);
    }

    #[test]
    fn draft_edits_outside_recording_are_ignored() {
        for state in [
            AppState::Welcome,
            AppState::Finalizing,
            AppState::NoMic,
            AppState::Error,
            AppState::Closed(Outcome::Cancelled),
        ] {
            let mut session = session_at(state);
            session.editor.apply_partial("слово");
            assert!(session.press(Key::Backspace).is_empty());
            assert!(session.press(Key::Char('!')).is_empty());
            assert!(session.press(Key::Char(' ')).is_empty());
            assert_eq!(session.draft(), "слово", "state={state:?}");
            assert_eq!(session.state(), state);
        }
    }

    #[test]
    fn typing_paused_is_ignored_outside_recording() {
        for state in [
            AppState::Welcome,
            AppState::Finalizing,
            AppState::NoMic,
            AppState::Closed(Outcome::Cancelled),
        ] {
            let mut session = session_at(state);
            assert!(session.event(SessionEvent::TypingPaused).is_empty());
            assert_eq!(session.state(), state);
            assert!(!session.partials_paused());
        }
    }

    #[test]
    fn partials_only_apply_while_recording() {
        let mut session = listening();
        session.event(SessionEvent::Partial("первое".to_owned()));
        session.press(Key::Enter);
        assert_eq!(session.state(), AppState::Finalizing);
        session.event(SessionEvent::Partial("первое второе".to_owned()));
        assert_eq!(session.draft(), "первое");

        let mut session = preparing();
        session.event(SessionEvent::Partial("рано".to_owned()));
        assert_eq!(session.draft(), "рано");
    }

    #[test]
    fn download_display_helpers() {
        assert_eq!(download_megabytes(0), 0);
        assert_eq!(download_megabytes(499_999), 0);
        assert_eq!(download_megabytes(500_000), 1);
        assert_eq!(download_megabytes(259_064_265), 259);

        assert_eq!(download_percent(0, 0), 0);
        assert_eq!(download_percent(0, 259_064_265), 0);
        assert_eq!(download_percent(1_000, 0), 0);
        assert_eq!(download_percent(129_532_132, 259_064_265), 49);
        assert_eq!(download_percent(259_064_265, 259_064_265), 100);
        assert_eq!(download_percent(300_000_000, 259_064_265), 100);
    }
}
