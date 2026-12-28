//! Recognition engine thread and messages between the window and the recognizer.
//!
//! Audio samples travel only through in-memory channels: nothing is written to
//! disk and no recognized text is logged.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

/// Messages sent to the engine thread.
#[cfg_attr(
    not(feature = "sherpa"),
    expect(
        dead_code,
        reason = "audio commands are only consumed by the sherpa engine"
    )
)]
pub enum EngineCommand {
    /// Mono 16 kHz samples in capture order.
    Audio(Vec<f32>),
    /// Capture stopped; flush remaining audio and produce the final text.
    Finish,
    /// Session cancelled; stop without producing text.
    Stop,
}

/// Events sent from the engine thread to the window.
#[cfg_attr(
    not(feature = "sherpa"),
    expect(
        dead_code,
        reason = "only the sherpa engine constructs intermediate recognition events"
    )
)]
pub enum EngineEvent {
    /// The recognizer finished loading.
    ModelReady,
    /// The recognizer could not be loaded.
    ModelFailed,
    /// Cumulative partial text changed.
    Partial(String),
    /// Final text after flushing all remaining audio.
    Final(String),
}

/// Spawns the engine thread that loads the model and recognizes queued audio.
///
/// Audio queued before the model finishes loading stays in the channel and is
/// fed to the recognizer in capture order before live audio. Dropping the
/// command sender or setting `stop` ends the thread without producing text.
pub fn spawn(
    model_dir: PathBuf,
    commands: mpsc::Receiver<EngineCommand>,
    events: mpsc::Sender<EngineEvent>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || run(model_dir, commands, events, stop))
}

#[cfg(feature = "sherpa")]
fn run(
    model_dir: PathBuf,
    commands: mpsc::Receiver<EngineCommand>,
    events: mpsc::Sender<EngineEvent>,
    stop: Arc<AtomicBool>,
) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    let recognizer = match crate::sherpa::Recognizer::load(&model_dir) {
        Ok(recognizer) => recognizer,
        Err(error) => {
            eprintln!("murlyka: loading the speech model: {error}");
            let _ = events.send(EngineEvent::ModelFailed);
            return;
        }
    };
    if stop.load(Ordering::Relaxed) {
        return;
    }
    if events.send(EngineEvent::ModelReady).is_err() {
        return;
    }
    let mut recognizer = crate::sherpa::StreamingRecognizer::new(recognizer);
    while !stop.load(Ordering::Relaxed) {
        match commands.recv() {
            Ok(EngineCommand::Audio(samples)) => {
                if let Some(text) = recognizer.accept(&samples)
                    && events.send(EngineEvent::Partial(text)).is_err()
                {
                    return;
                }
            }
            Ok(EngineCommand::Finish) => {
                let final_text = recognizer.finish();
                let _ = events.send(EngineEvent::Final(final_text));
                return;
            }
            Ok(EngineCommand::Stop) | Err(_) => return,
        }
    }
}

#[cfg(not(feature = "sherpa"))]
fn run(
    _model_dir: PathBuf,
    _commands: mpsc::Receiver<EngineCommand>,
    events: mpsc::Sender<EngineEvent>,
    stop: Arc<AtomicBool>,
) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    // Builds without the recognizer always report the model as unavailable.
    let _ = events.send(EngineEvent::ModelFailed);
}

#[cfg(all(test, not(feature = "sherpa")))]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn feature_off_reports_model_failure() {
        let (_commands_tx, commands_rx) = mpsc::channel();
        let (events_tx, events_rx) = mpsc::channel();
        let handle = spawn(
            PathBuf::from("unused-model-dir"),
            commands_rx,
            events_tx,
            Arc::new(AtomicBool::new(false)),
        );
        let event = events_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("engine reports failure");
        assert!(matches!(event, EngineEvent::ModelFailed));
        handle.join().expect("engine thread exits");
    }
}
