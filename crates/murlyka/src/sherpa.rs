//! Streaming GigaAM-v4 recognition through `sherpa-onnx`.
//!
//! Recognized text never leaves this module through logs or errors: errors
//! carry file names only, and recognized text is returned to the caller.

use std::path::Path;

use murlyka_core::asr::{BlockFeeder, SAMPLE_RATE_HZ};
use sherpa_onnx::{
    OnlineModelConfig, OnlineRecognizer, OnlineRecognizerConfig, OnlineStream,
    OnlineTransducerModelConfig,
};
use thiserror::Error;

/// Sample rate passed to sherpa-onnx, which is the recognizer's input rate.
const SHERPA_SAMPLE_RATE_HZ: i32 = SAMPLE_RATE_HZ.cast_signed();

/// Decoding threads requested from sherpa-onnx.
const NUM_THREADS: i32 = 4;

const STREAM_STEP_FILE: &str = "v4_rnnt_640ms_stream_step.int8.onnx";
const E2E_DECODER_FILE: &str = "v4_rnnt_640ms_e2e_decoder.onnx";
const E2E_JOINER_FILE: &str = "v4_rnnt_640ms_e2e_joint.onnx";
const TOKENS_FILE: &str = "tokens.e2e.txt";

/// Model files required for streaming recognition.
const REQUIRED_FILES: [&str; 4] = [
    STREAM_STEP_FILE,
    E2E_DECODER_FILE,
    E2E_JOINER_FILE,
    TOKENS_FILE,
];

/// Failure to prepare streaming recognition.
#[derive(Debug, Error)]
pub enum AsrError {
    /// A required model file is missing from the model directory.
    #[error("model file is missing: {0}")]
    MissingFile(String),
    /// sherpa-onnx rejected the recognizer configuration.
    #[error("cannot load the speech model")]
    LoadFailed,
}

/// Loaded streaming recognizer; opens one stream per dictation.
pub struct Recognizer {
    inner: OnlineRecognizer,
}

impl Recognizer {
    /// Loads the GigaAM-v4 streaming model from `model_dir`.
    ///
    /// # Errors
    ///
    /// Returns [`AsrError::MissingFile`] when one of the four required model
    /// files is absent, and [`AsrError::LoadFailed`] when sherpa-onnx cannot
    /// create the recognizer.
    pub fn load(model_dir: &Path) -> Result<Self, AsrError> {
        for name in REQUIRED_FILES {
            if !model_dir.join(name).is_file() {
                return Err(AsrError::MissingFile(name.to_owned()));
            }
        }
        let config = recognizer_config(model_dir);
        let inner = OnlineRecognizer::create(&config).ok_or(AsrError::LoadFailed)?;
        Ok(Self { inner })
    }
}

fn recognizer_config(model_dir: &Path) -> OnlineRecognizerConfig {
    OnlineRecognizerConfig {
        model_config: OnlineModelConfig {
            transducer: OnlineTransducerModelConfig {
                encoder: Some(model_file(model_dir, STREAM_STEP_FILE)),
                decoder: Some(model_file(model_dir, E2E_DECODER_FILE)),
                joiner: Some(model_file(model_dir, E2E_JOINER_FILE)),
            },
            tokens: Some(model_file(model_dir, TOKENS_FILE)),
            num_threads: NUM_THREADS,
            model_type: Some("gigaam_v4".to_owned()),
            ..OnlineModelConfig::default()
        },
        decoding_method: Some("greedy_search".to_owned()),
        enable_endpoint: false,
        ..OnlineRecognizerConfig::default()
    }
}

fn model_file(model_dir: &Path, name: &str) -> String {
    model_dir.join(name).to_string_lossy().into_owned()
}

/// Streaming recognition over one dictation.
pub struct StreamingRecognizer {
    recognizer: Recognizer,
    stream: OnlineStream,
    feeder: BlockFeeder,
    last_text: String,
}

impl StreamingRecognizer {
    /// Opens a recognition stream on `recognizer`.
    #[must_use]
    pub fn new(recognizer: Recognizer) -> Self {
        let stream = recognizer.inner.create_stream();
        Self {
            recognizer,
            stream,
            feeder: BlockFeeder::new(),
            last_text: String::new(),
        }
    }

    /// Feeds 16 kHz samples and returns the cumulative text when it changed.
    ///
    /// Samples are regrouped into 640 ms blocks; each block is decoded while
    /// the recognizer is ready. Returns `None` while the text is unchanged.
    pub fn accept(&mut self, samples: &[f32]) -> Option<String> {
        let Self {
            recognizer,
            stream,
            feeder,
            last_text,
        } = self;
        let inner = &recognizer.inner;
        let mut changed = false;
        feeder.push(samples, |block| {
            stream.accept_waveform(SHERPA_SAMPLE_RATE_HZ, block);
            while inner.is_ready(stream) {
                inner.decode(stream);
            }
            changed |= update_text(inner, stream, last_text);
        });
        changed.then(|| last_text.clone())
    }

    /// Latest cumulative text produced so far.
    #[must_use]
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "asserted by the ignored smoke test")
    )]
    pub fn current_text(&self) -> &str {
        &self.last_text
    }

    /// Flushes remaining audio and returns the final text.
    #[must_use]
    pub fn finish(self) -> String {
        let Self {
            recognizer,
            stream,
            mut feeder,
            mut last_text,
        } = self;
        let inner = &recognizer.inner;
        feeder.finish(|block| {
            stream.accept_waveform(SHERPA_SAMPLE_RATE_HZ, block);
            while inner.is_ready(&stream) {
                inner.decode(&stream);
            }
            update_text(inner, &stream, &mut last_text);
        });
        stream.input_finished();
        while inner.is_ready(&stream) {
            inner.decode(&stream);
        }
        let final_text = result_text(inner, &stream);
        if final_text.is_empty() {
            last_text
        } else {
            final_text
        }
    }
}

fn update_text(
    recognizer: &OnlineRecognizer,
    stream: &OnlineStream,
    last_text: &mut String,
) -> bool {
    let text = result_text(recognizer, stream);
    if text.is_empty() || text == *last_text {
        return false;
    }
    *last_text = text;
    true
}

fn result_text(recognizer: &OnlineRecognizer, stream: &OnlineStream) -> String {
    recognizer
        .get_result(stream)
        .map_or_else(String::new, |result| result.text)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use murlyka_core::asr::BLOCK_SAMPLES;
    use sherpa_onnx::Wave;

    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn load_reports_missing_model_files() {
        let dir = TempDir::new("missing-model");
        match Recognizer::load(dir.path()) {
            Err(AsrError::MissingFile(name)) => assert_ne!(name, ""),
            Err(other) => panic!("unexpected error: {other}"),
            Ok(_) => panic!("an empty model directory must not load"),
        }
    }

    #[test]
    #[ignore = "requires fork sherpa-onnx libs and the model"]
    fn recognizes_wav_fixture() {
        let Ok(model_dir) = std::env::var("MURLYKA_TEST_MODEL_DIR") else {
            return;
        };
        let Ok(wav_path) = std::env::var("MURLYKA_TEST_WAV") else {
            return;
        };

        let started = Instant::now();
        let recognizer = match Recognizer::load(Path::new(&model_dir)) {
            Ok(recognizer) => recognizer,
            Err(error) => panic!("model load failed: {error}"),
        };
        let load_time = started.elapsed();

        let wave = Wave::read(&wav_path).expect("read WAV fixture");
        assert_eq!(
            wave.sample_rate(),
            SHERPA_SAMPLE_RATE_HZ,
            "WAV fixture must be 16 kHz"
        );

        let mut recognizer = StreamingRecognizer::new(recognizer);
        let mut partials = 0_usize;
        for chunk in wave.samples().chunks(BLOCK_SAMPLES) {
            if let Some(text) = recognizer.accept(chunk) {
                assert_eq!(recognizer.current_text(), text);
                assert!(!text.is_empty(), "reported partial must not be empty");
                partials += 1;
            }
        }
        let final_text = recognizer.finish();
        assert!(partials > 0, "expected at least one non-empty partial");
        assert!(!final_text.is_empty(), "expected non-empty final text");
        eprintln!(
            "sherpa smoke: load {load_time:?}, total {:?}, non-empty partials {partials}",
            started.elapsed()
        );
    }
}
