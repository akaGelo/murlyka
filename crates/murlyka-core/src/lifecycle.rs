//! Pure lifecycle state machine for one dictation session.

/// Recording sub-states of [`AppState::Record`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordPhase {
    /// Audio capture is running while the model loads.
    Preparing,
    /// The model is ready and the draft is transcribed live.
    Listening,
}

/// How a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The text was inserted into the target window.
    Inserted,
    /// The user cancelled; nothing was inserted.
    Cancelled,
}

/// State of one dictation session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    /// Model files are being downloaded or re-checked.
    Download {
        downloaded_bytes: u64,
        total_bytes: u64,
        failed: bool,
    },
    /// First-run intro with the learner phrase and the "Попробовать" action.
    Welcome,
    /// Recording is active; see [`RecordPhase`].
    Record(RecordPhase),
    /// Waiting for the final text; there is no timeout.
    Finalizing,
    /// Hidden phase while the ready text is being inserted.
    Inserting,
    /// No input device or capture permission is available.
    NoMic,
    /// The model or engine failed to load.
    Error,
    /// Terminal state; the process exits after reaching it.
    Closed(Outcome),
}

/// Inputs that drive [`reduce`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Download progress reported in bytes.
    DownloadProgress {
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    /// Every model file is downloaded and its SHA256 verified.
    ///
    /// `intro_seen` tells whether the welcome intro was already shown earlier.
    DownloadFinished { intro_seen: bool },
    /// Download or checksum verification failed.
    DownloadFailed,
    /// The user retried after a download failure or an error state.
    Retry,
    /// The user pressed "Попробовать" on the welcome screen.
    Try,
    /// The model finished loading during recording.
    ModelReady,
    /// The model or engine failed to load.
    ModelFailed,
    /// Enter or Space was pressed while recording.
    FinishRequested { draft_empty: bool },
    /// The final text is ready.
    FinalTextReady,
    /// The text was inserted into the target window.
    InsertionDone,
    /// No input device or capture permission is available.
    NoMic,
    /// The user chose a microphone and retried.
    MicRetry,
    /// Esc was pressed.
    Cancel,
}

/// Chooses the initial session state from the facts known at startup.
#[must_use]
pub fn startup_state(has_model: bool, intro_seen: bool) -> AppState {
    if !has_model {
        AppState::Download {
            downloaded_bytes: 0,
            total_bytes: 0,
            failed: false,
        }
    } else if intro_seen {
        AppState::Record(RecordPhase::Preparing)
    } else {
        AppState::Welcome
    }
}

/// Applies one event to the session state.
///
/// The function is total: events that are not allowed in `state` return the
/// state unchanged, and [`AppState::Closed`] is terminal.
#[must_use]
pub fn reduce(state: AppState, event: Event) -> AppState {
    match (state, event) {
        (state, Event::Cancel) if !matches!(state, AppState::Closed(_)) => {
            AppState::Closed(Outcome::Cancelled)
        }
        (
            AppState::Download { .. },
            Event::DownloadProgress {
                downloaded_bytes,
                total_bytes,
            },
        ) => AppState::Download {
            downloaded_bytes,
            total_bytes,
            failed: false,
        },
        (
            AppState::Download {
                downloaded_bytes,
                total_bytes,
                ..
            },
            Event::DownloadFailed,
        ) => AppState::Download {
            downloaded_bytes,
            total_bytes,
            failed: true,
        },
        (AppState::Download { total_bytes, .. }, Event::Retry) => AppState::Download {
            downloaded_bytes: 0,
            total_bytes,
            failed: false,
        },
        (AppState::Download { .. }, Event::DownloadFinished { intro_seen }) => {
            if intro_seen {
                AppState::Record(RecordPhase::Preparing)
            } else {
                AppState::Welcome
            }
        }
        (AppState::Welcome, Event::Try) | (AppState::NoMic, Event::MicRetry) => {
            AppState::Record(RecordPhase::Preparing)
        }
        (AppState::Record(RecordPhase::Preparing), Event::ModelReady) => {
            AppState::Record(RecordPhase::Listening)
        }
        (AppState::Record(RecordPhase::Preparing), Event::ModelFailed) => AppState::Error,
        (AppState::Record(_), Event::NoMic) => AppState::NoMic,
        (AppState::Record(_), Event::FinishRequested { draft_empty: false }) => {
            AppState::Finalizing
        }
        (AppState::Finalizing, Event::FinalTextReady) => AppState::Inserting,
        (AppState::Inserting, Event::InsertionDone) => AppState::Closed(Outcome::Inserted),
        (AppState::Error, Event::Retry) => AppState::Download {
            downloaded_bytes: 0,
            total_bytes: 0,
            failed: false,
        },
        (state, _) => state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANCELLED: AppState = AppState::Closed(Outcome::Cancelled);

    fn download(downloaded_bytes: u64, total_bytes: u64, failed: bool) -> AppState {
        AppState::Download {
            downloaded_bytes,
            total_bytes,
            failed,
        }
    }

    fn all_states() -> [AppState; 11] {
        [
            download(10, 100, false),
            download(10, 100, true),
            AppState::Welcome,
            AppState::Record(RecordPhase::Preparing),
            AppState::Record(RecordPhase::Listening),
            AppState::Finalizing,
            AppState::Inserting,
            AppState::NoMic,
            AppState::Error,
            AppState::Closed(Outcome::Inserted),
            CANCELLED,
        ]
    }

    fn all_events() -> [Event; 15] {
        [
            Event::DownloadProgress {
                downloaded_bytes: 25,
                total_bytes: 100,
            },
            Event::DownloadFinished { intro_seen: false },
            Event::DownloadFinished { intro_seen: true },
            Event::DownloadFailed,
            Event::Retry,
            Event::Try,
            Event::ModelReady,
            Event::ModelFailed,
            Event::FinishRequested { draft_empty: false },
            Event::FinishRequested { draft_empty: true },
            Event::FinalTextReady,
            Event::InsertionDone,
            Event::NoMic,
            Event::MicRetry,
            Event::Cancel,
        ]
    }

    fn allowed_transitions() -> Vec<(AppState, Event, AppState)> {
        let progress = Event::DownloadProgress {
            downloaded_bytes: 25,
            total_bytes: 100,
        };
        let finish = Event::FinishRequested { draft_empty: false };
        vec![
            // download
            (download(10, 100, false), progress, download(25, 100, false)),
            (download(10, 100, true), progress, download(25, 100, false)),
            (
                download(10, 100, false),
                Event::DownloadFailed,
                download(10, 100, true),
            ),
            (
                download(10, 100, false),
                Event::Retry,
                download(0, 100, false),
            ),
            (
                download(10, 100, true),
                Event::Retry,
                download(0, 100, false),
            ),
            (
                download(10, 100, false),
                Event::DownloadFinished { intro_seen: false },
                AppState::Welcome,
            ),
            (
                download(10, 100, true),
                Event::DownloadFinished { intro_seen: false },
                AppState::Welcome,
            ),
            (
                download(10, 100, false),
                Event::DownloadFinished { intro_seen: true },
                AppState::Record(RecordPhase::Preparing),
            ),
            (
                download(10, 100, true),
                Event::DownloadFinished { intro_seen: true },
                AppState::Record(RecordPhase::Preparing),
            ),
            // welcome
            (
                AppState::Welcome,
                Event::Try,
                AppState::Record(RecordPhase::Preparing),
            ),
            // preparing
            (
                AppState::Record(RecordPhase::Preparing),
                Event::ModelReady,
                AppState::Record(RecordPhase::Listening),
            ),
            (
                AppState::Record(RecordPhase::Preparing),
                Event::ModelFailed,
                AppState::Error,
            ),
            (
                AppState::Record(RecordPhase::Preparing),
                finish,
                AppState::Finalizing,
            ),
            (
                AppState::Record(RecordPhase::Preparing),
                Event::NoMic,
                AppState::NoMic,
            ),
            // listening
            (
                AppState::Record(RecordPhase::Listening),
                finish,
                AppState::Finalizing,
            ),
            (
                AppState::Record(RecordPhase::Listening),
                Event::NoMic,
                AppState::NoMic,
            ),
            // finalizing, inserting
            (
                AppState::Finalizing,
                Event::FinalTextReady,
                AppState::Inserting,
            ),
            (
                AppState::Inserting,
                Event::InsertionDone,
                AppState::Closed(Outcome::Inserted),
            ),
            // no-mic and error retries
            (
                AppState::NoMic,
                Event::MicRetry,
                AppState::Record(RecordPhase::Preparing),
            ),
            (AppState::Error, Event::Retry, download(0, 0, false)),
            // Esc cancels every non-closed state
            (download(10, 100, false), Event::Cancel, CANCELLED),
            (download(10, 100, true), Event::Cancel, CANCELLED),
            (AppState::Welcome, Event::Cancel, CANCELLED),
            (
                AppState::Record(RecordPhase::Preparing),
                Event::Cancel,
                CANCELLED,
            ),
            (
                AppState::Record(RecordPhase::Listening),
                Event::Cancel,
                CANCELLED,
            ),
            (AppState::Finalizing, Event::Cancel, CANCELLED),
            (AppState::Inserting, Event::Cancel, CANCELLED),
            (AppState::NoMic, Event::Cancel, CANCELLED),
            (AppState::Error, Event::Cancel, CANCELLED),
        ]
    }

    #[test]
    fn startup_matrix() {
        let cases = [
            (false, false, download(0, 0, false)),
            (false, true, download(0, 0, false)),
            (true, false, AppState::Welcome),
            (true, true, AppState::Record(RecordPhase::Preparing)),
        ];
        for (has_model, intro_seen, expected) in cases {
            assert_eq!(
                startup_state(has_model, intro_seen),
                expected,
                "has_model={has_model}, intro_seen={intro_seen}"
            );
        }
    }

    #[test]
    fn allowed_transitions_are_applied() {
        for (state, event, expected) in allowed_transitions() {
            assert_eq!(
                reduce(state, event),
                expected,
                "state={state:?}, event={event:?}"
            );
        }
    }

    #[test]
    fn every_other_state_event_pair_is_a_noop() {
        let allowed = allowed_transitions();
        for state in all_states() {
            for event in all_events() {
                let expected = allowed
                    .iter()
                    .find(|(from, ev, _)| *from == state && *ev == event)
                    .map_or(state, |(_, _, to)| *to);
                assert_eq!(
                    reduce(state, event),
                    expected,
                    "state={state:?}, event={event:?}"
                );
            }
        }
    }

    #[test]
    fn empty_draft_keeps_recording_state() {
        for state in [
            AppState::Record(RecordPhase::Preparing),
            AppState::Record(RecordPhase::Listening),
        ] {
            assert_eq!(
                reduce(state, Event::FinishRequested { draft_empty: true }),
                state,
                "state={state:?}"
            );
        }
    }

    #[test]
    fn indefinite_wait_keeps_recording_state() {
        // The model has no timeout event: unrelated events and empty-draft
        // finish requests leave the recording state unchanged forever.
        let mut state = AppState::Record(RecordPhase::Listening);
        for _ in 0..1_000 {
            state = reduce(state, Event::FinishRequested { draft_empty: true });
            state = reduce(state, Event::Retry);
            state = reduce(state, Event::ModelReady);
        }
        assert_eq!(state, AppState::Record(RecordPhase::Listening));
    }

    #[test]
    fn closed_is_terminal() {
        for closed in [CANCELLED, AppState::Closed(Outcome::Inserted)] {
            for event in all_events() {
                assert_eq!(
                    reduce(closed, event),
                    closed,
                    "state={closed:?}, event={event:?}"
                );
            }
        }
    }

    #[test]
    fn cancel_closes_every_non_closed_state() {
        for state in all_states() {
            let result = reduce(state, Event::Cancel);
            if matches!(state, AppState::Closed(_)) {
                assert_eq!(result, state, "closed state must stay closed");
            } else {
                assert_eq!(result, CANCELLED, "state={state:?}");
            }
        }
    }

    #[test]
    fn finished_download_skips_welcome_when_intro_was_seen() {
        let download = download(100, 100, false);
        assert_eq!(
            reduce(download, Event::DownloadFinished { intro_seen: false }),
            AppState::Welcome
        );
        assert_eq!(
            reduce(download, Event::DownloadFinished { intro_seen: true }),
            AppState::Record(RecordPhase::Preparing)
        );
    }

    #[test]
    fn download_failure_keeps_progress_and_explanation_flag() {
        let failed = reduce(download(40, 100, false), Event::DownloadFailed);
        assert_eq!(failed, download(40, 100, true));
        assert_eq!(
            reduce(failed, Event::Retry),
            download(0, 100, false),
            "retry restarts the download"
        );
    }
}
