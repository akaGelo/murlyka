//! Pure audio conversion from microphone formats to mono 16 kHz `f32`.

use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};
use thiserror::Error;

/// Sample rate expected by the speech recognizer.
pub const TARGET_SAMPLE_RATE_HZ: u32 = 16_000;

/// Input frames per resampler chunk (about 21 ms at 48 kHz).
const RESAMPLER_CHUNK_SIZE: usize = 1024;

/// RMS below which captured audio counts as silence.
const VOICE_NOISE_GATE_RMS: f32 = 0.001;
/// Linear gain mapping RMS above the gate to a 0..1 voice level.
const VOICE_GAIN: f32 = 90.0;
/// Time constant of the level rise while speech is present, in seconds.
const VOICE_ATTACK_SECONDS: f32 = 1.0 / 16.0;
/// Time constant of the level fall after speech stops, in seconds.
const VOICE_RELEASE_SECONDS: f32 = 1.0 / 7.0;

/// Half the range of a 16-bit sample; also the zero offset of `u16` samples.
const I16_HALF_RANGE: f32 = 32_768.0;
/// Half the range of a 32-bit sample; also the zero offset of `u32` samples.
const I32_HALF_RANGE: f32 = 2_147_483_648.0;
/// Half the range of an 8-bit sample; also the zero offset of `u8` samples.
const I8_HALF_RANGE: f32 = 128.0;

/// How raw little-endian sample bytes are encoded by an audio backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleEncoding {
    /// 32-bit IEEE float.
    F32,
    /// 64-bit IEEE float.
    F64,
    /// Signed 16-bit integer.
    I16,
    /// Unsigned 16-bit integer.
    U16,
    /// Signed 32-bit integer.
    I32,
    /// Unsigned 32-bit integer.
    U32,
    /// Signed 8-bit integer.
    I8,
    /// Unsigned 8-bit integer.
    U8,
}

impl SampleEncoding {
    /// Decodes little-endian sample bytes into `f32` samples in `-1.0..=1.0`.
    ///
    /// Float samples pass through unchanged. Integer samples are scaled by half
    /// their range with the zero point mapped to `0.0`. Incomplete trailing
    /// samples are ignored. Formats outside this enum (24-bit packed, 64-bit
    /// integers, DSD) are reported by callers as [`AudioError::UnsupportedEncoding`].
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> Vec<f32> {
        match self {
            Self::F32 => decode_samples(bytes, f32::from_le_bytes),
            Self::F64 => decode_samples(bytes, |sample| f64::from_le_bytes(sample) as f32),
            Self::I16 => decode_samples(bytes, |sample| {
                f32::from(i16::from_le_bytes(sample)) / I16_HALF_RANGE
            }),
            Self::U16 => decode_samples(bytes, |sample| {
                (f32::from(u16::from_le_bytes(sample)) - I16_HALF_RANGE) / I16_HALF_RANGE
            }),
            Self::I32 => decode_samples(bytes, |sample| {
                i32::from_le_bytes(sample) as f32 / I32_HALF_RANGE
            }),
            Self::U32 => decode_samples(bytes, |sample| {
                (u32::from_le_bytes(sample) as f32 - I32_HALF_RANGE) / I32_HALF_RANGE
            }),
            Self::I8 => decode_samples(bytes, |sample| {
                f32::from(i8::from_le_bytes(sample)) / I8_HALF_RANGE
            }),
            Self::U8 => decode_samples(bytes, |sample| {
                (f32::from(u8::from_le_bytes(sample)) - I8_HALF_RANGE) / I8_HALF_RANGE
            }),
        }
    }
}

/// Decodes `bytes` in fixed-size samples; a trailing incomplete sample is skipped.
fn decode_samples<const N: usize>(bytes: &[u8], decode: impl Fn([u8; N]) -> f32) -> Vec<f32> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|&sample| decode(sample))
        .collect()
}

/// Failure to convert raw audio into mono 16 kHz samples.
#[derive(Debug, Error)]
pub enum AudioError {
    /// The backend reported a sample encoding without a core representation.
    #[error("unsupported sample encoding")]
    UnsupportedEncoding,
    /// The input sample rate must be greater than zero.
    #[error("input sample rate must be greater than zero")]
    ZeroSampleRate,
    /// The channel count must be greater than zero.
    #[error("channel count must be greater than zero")]
    ZeroChannels,
    /// The resampler could not be created for the requested format.
    #[error("cannot create resampler: {0}")]
    Resampler(#[from] rubato::ResamplerConstructionError),
}

/// Streaming converter from interleaved input samples to mono 16 kHz `f32`.
///
/// Input must contain whole frames; a trailing partial frame is ignored.
#[derive(Debug)]
pub struct AudioConverter {
    channels: usize,
    mode: ConverterMode,
    pending: Vec<f32>,
}

#[derive(Debug)]
enum ConverterMode {
    PassThrough,
    Resample(Box<ResamplerState>),
}

#[derive(Debug)]
struct ResamplerState {
    resampler: Fft<f32>,
    scratch: Vec<f32>,
}

impl AudioConverter {
    /// Creates a converter for input at `input_rate` with `channels` channels.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ZeroSampleRate`] or [`AudioError::ZeroChannels`] for
    /// zero values, and [`AudioError::Resampler`] when the resampler rejects the
    /// format.
    pub fn new(input_rate: u32, channels: u16) -> Result<Self, AudioError> {
        if input_rate == 0 {
            return Err(AudioError::ZeroSampleRate);
        }
        if channels == 0 {
            return Err(AudioError::ZeroChannels);
        }
        let mode = if input_rate == TARGET_SAMPLE_RATE_HZ {
            ConverterMode::PassThrough
        } else {
            let resampler = Fft::<f32>::new(
                input_rate as usize,
                TARGET_SAMPLE_RATE_HZ as usize,
                RESAMPLER_CHUNK_SIZE,
                1,
                FixedSync::Input,
            )?;
            let scratch = vec![0.0; resampler.output_frames_max()];
            ConverterMode::Resample(Box::new(ResamplerState { resampler, scratch }))
        };
        Ok(Self {
            channels: usize::from(channels),
            mode,
            pending: Vec::new(),
        })
    }

    /// Converts `interleaved` input frames, appending 16 kHz mono samples to `out`.
    pub fn push(&mut self, interleaved: &[f32], out: &mut Vec<f32>) {
        match &mut self.mode {
            ConverterMode::PassThrough => downmix_into(interleaved, self.channels, out),
            ConverterMode::Resample(state) => {
                downmix_into(interleaved, self.channels, &mut self.pending);
                state.process_full_chunks(&mut self.pending, out);
            }
        }
    }

    /// Flushes buffered residual frames, appending produced samples to `out`.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        if let ConverterMode::Resample(state) = &mut self.mode {
            let residual = self.pending.len();
            if residual > 0 {
                let indexing = Indexing::new().partial_len(residual);
                state.process_chunk(&self.pending, Some(&indexing), out);
            }
        }
        self.pending.clear();
    }
}

impl ResamplerState {
    fn process_full_chunks(&mut self, pending: &mut Vec<f32>, out: &mut Vec<f32>) {
        loop {
            let chunk_len = self.resampler.input_frames_next();
            if pending.len() < chunk_len {
                break;
            }
            self.process_chunk(&pending[..chunk_len], None, out);
            pending.drain(..chunk_len);
        }
    }

    fn process_chunk(
        &mut self,
        input_frames: &[f32],
        indexing: Option<&Indexing>,
        out: &mut Vec<f32>,
    ) {
        let input_len = input_frames.len();
        let Ok(input) = InterleavedSlice::new(input_frames, 1, input_len) else {
            return;
        };
        let output_len = self.resampler.output_frames_next();
        self.scratch.resize(output_len, 0.0);
        let Ok(mut output) =
            InterleavedSlice::new_mut(&mut self.scratch[..output_len], 1, output_len)
        else {
            return;
        };
        let Ok((_, written)) = self
            .resampler
            .process_into_buffer(&input, &mut output, indexing)
        else {
            // Unreachable: buffers are sized from the resampler's own frame counts.
            return;
        };
        out.extend_from_slice(&self.scratch[..written]);
    }
}

/// Averages interleaved channel frames into mono, appending them to `out`.
fn downmix_into(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    if channels == 1 {
        out.extend_from_slice(interleaved);
        return;
    }
    let frames = interleaved.len() / channels;
    out.reserve(frames);
    let channel_count = channels as f32;
    for frame in interleaved.chunks_exact(channels) {
        let sum: f32 = frame.iter().sum();
        out.push(sum / channel_count);
    }
}

/// Smoothed voice level of captured mono 16 kHz audio.
///
/// The level runs from `0.0` for silence to `1.0` for loud speech. Each
/// [`VoiceLevel::push`] measures the chunk RMS, gates and scales it, and
/// smooths it with a faster attack than release so the recording face reacts
/// quickly to speech and settles calmly afterwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceLevel {
    level: f32,
}

impl Default for VoiceLevel {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceLevel {
    /// Creates a level at silence.
    #[must_use]
    pub fn new() -> Self {
        Self { level: 0.0 }
    }

    /// Feeds one mono 16 kHz chunk and returns the smoothed level.
    ///
    /// Empty chunks leave the level unchanged; non-finite samples count as
    /// silence.
    pub fn push(&mut self, samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return self.level;
        }
        let duration = samples.len() as f32 / TARGET_SAMPLE_RATE_HZ as f32;
        let target = normalized_rms(samples);
        let time_constant = if target > self.level {
            VOICE_ATTACK_SECONDS
        } else {
            VOICE_RELEASE_SECONDS
        };
        let blend = 1.0 - (-duration / time_constant).exp();
        self.level = (self.level + (target - self.level) * blend).clamp(0.0, 1.0);
        self.level
    }

    /// Current smoothed level from `0.0` to `1.0`.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Forgets the current level.
    pub fn reset(&mut self) {
        self.level = 0.0;
    }
}

/// Maps a chunk's RMS above the noise gate to a clamped 0..1 level.
fn normalized_rms(samples: &[f32]) -> f32 {
    let mean_square =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    let rms = mean_square.sqrt();
    if !rms.is_finite() {
        return 0.0;
    }
    ((rms - VOICE_NOISE_GATE_RMS) * VOICE_GAIN).clamp(0.0, 1.0)
}

/// In-memory FIFO of audio captured while the recognizer is not ready yet.
///
/// Samples never touch the disk. The buffer has no cap for v1: 16 kHz mono
/// `f32` costs 64 KB/s and a session lasts seconds, so a limit is deferred
/// until long-session bounds are defined.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct EarlyBuffer {
    samples: Vec<f32>,
}

impl EarlyBuffer {
    /// Creates an empty buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends samples to the end of the FIFO.
    pub fn push(&mut self, samples: &[f32]) {
        self.samples.extend_from_slice(samples);
    }

    /// Removes and returns all buffered samples in capture order.
    #[must_use]
    pub fn drain(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.samples)
    }

    /// Number of buffered samples.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns `true` when no samples are buffered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Builds display labels for input devices given `(name, id)` pairs.
///
/// A unique non-empty name is shown unchanged. An empty name falls back to the
/// system identifier. A name shared by several devices gets its identifier in
/// parentheses so every ambiguous entry is distinguishable.
#[must_use]
pub fn device_labels(devices: &[(&str, &str)]) -> Vec<String> {
    devices
        .iter()
        .map(|(name, id)| {
            if name.is_empty() {
                (*id).to_owned()
            } else if devices.iter().filter(|(other, _)| other == name).count() > 1 {
                format!("{name} ({id})")
            } else {
                (*name).to_owned()
            }
        })
        .collect()
}

/// Chooses an input device identifier to open.
///
/// Returns `stored` when it is in `available`, otherwise `default` when it is
/// in `available`, otherwise `None`.
#[must_use]
pub fn choose_device(
    stored: Option<&str>,
    default: Option<&str>,
    available: &[String],
) -> Option<String> {
    let is_available = |id: &str| available.iter().any(|candidate| candidate.as_str() == id);
    stored
        .filter(|id| is_available(id))
        .or_else(|| default.filter(|id| is_available(id)))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_f32_with_silence_and_extremes() {
        let bytes: Vec<u8> = [0.0_f32, 1.0, -1.0, 0.25]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        assert_eq!(
            SampleEncoding::F32.decode(&bytes),
            vec![0.0, 1.0, -1.0, 0.25]
        );
    }

    #[test]
    fn decodes_f64_with_silence_and_extremes() {
        let bytes: Vec<u8> = [0.0_f64, 1.0, -1.0, 0.5]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        assert_eq!(
            SampleEncoding::F64.decode(&bytes),
            vec![0.0, 1.0, -1.0, 0.5]
        );
    }

    #[test]
    fn decodes_i16_with_silence_and_extremes() {
        let bytes: Vec<u8> = [i16::MIN, 0, i16::MAX]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let decoded = SampleEncoding::I16.decode(&bytes);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert!((decoded[2] - 32_767.0 / 32_768.0).abs() < 1e-6);
    }

    #[test]
    fn decodes_u16_with_silence_and_extremes() {
        let bytes: Vec<u8> = [0_u16, 32_768, u16::MAX]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let decoded = SampleEncoding::U16.decode(&bytes);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert!((decoded[2] - 32_767.0 / 32_768.0).abs() < 1e-6);
    }

    #[test]
    fn decodes_i32_with_silence_and_extremes() {
        let bytes: Vec<u8> = [i32::MIN, 0, i32::MAX]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let decoded = SampleEncoding::I32.decode(&bytes);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert!((decoded[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn decodes_u32_with_silence_and_extremes() {
        let bytes: Vec<u8> = [0_u32, 2_147_483_648, u32::MAX]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let decoded = SampleEncoding::U32.decode(&bytes);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert!((decoded[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn decodes_i8_with_silence_and_extremes() {
        let bytes: Vec<u8> = vec![i8::MIN as u8, 0, i8::MAX as u8];
        let decoded = SampleEncoding::I8.decode(&bytes);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert_eq!(decoded[2], 127.0 / 128.0);
    }

    #[test]
    fn decodes_u8_with_silence_and_extremes() {
        let decoded = SampleEncoding::U8.decode(&[0, 128, u8::MAX]);
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert_eq!(decoded[2], 127.0 / 128.0);
    }

    #[test]
    fn decode_ignores_incomplete_trailing_sample() {
        assert_eq!(
            SampleEncoding::I16.decode(&[0x01, 0x00, 0x7f]),
            vec![1.0 / 32_768.0]
        );
        assert!(SampleEncoding::F32.decode(&[0, 0, 0]).is_empty());
        assert!(SampleEncoding::U8.decode(&[]).is_empty());
    }

    #[test]
    fn unsupported_encoding_error_is_reported() {
        let error = AudioError::UnsupportedEncoding;
        assert_eq!(error.to_string(), "unsupported sample encoding");
        assert!(std::error::Error::source(&error).is_none());
    }

    #[test]
    fn converter_rejects_zero_rate_or_channels() {
        assert!(matches!(
            AudioConverter::new(0, 1),
            Err(AudioError::ZeroSampleRate)
        ));
        assert!(matches!(
            AudioConverter::new(48_000, 0),
            Err(AudioError::ZeroChannels)
        ));
    }

    const TARGET_RATE: usize = TARGET_SAMPLE_RATE_HZ as usize;
    /// Amplitude hysteresis for zero crossings so filter ringing is ignored.
    const CROSSING_THRESHOLD: f32 = 1e-3;

    fn sine_wave(rate: u32, frequency_hz: f32, frames: usize, channels: usize) -> Vec<f32> {
        let mut samples = Vec::with_capacity(frames * channels);
        for frame in 0..frames {
            let time = frame as f32 / rate as f32;
            let value = (std::f32::consts::TAU * frequency_hz * time).sin();
            samples.extend(std::iter::repeat_n(value, channels));
        }
        samples
    }

    fn zero_crossings(samples: &[f32]) -> usize {
        let mut crossings = 0;
        let mut last_sign = 0_i8;
        for &sample in samples {
            let sign = if sample > CROSSING_THRESHOLD {
                1
            } else if sample < -CROSSING_THRESHOLD {
                -1
            } else {
                continue;
            };
            if last_sign != 0 && sign != last_sign {
                crossings += 1;
            }
            last_sign = sign;
        }
        crossings
    }

    fn render(input_rate: u32, channels: u16, input: &[f32]) -> Vec<f32> {
        let mut converter = AudioConverter::new(input_rate, channels).expect("create converter");
        let mut out = Vec::new();
        converter.push(input, &mut out);
        converter.flush(&mut out);
        out
    }

    fn assert_sine(out: &[f32], expected_seconds: f32, expected_hz: f32, label: &str) {
        let seconds = out.len() as f32 / TARGET_RATE as f32;
        assert!(
            (seconds - expected_seconds).abs() < 0.05,
            "{label}: duration {seconds} s, expected about {expected_seconds} s ({} frames)",
            out.len()
        );
        let crossings = zero_crossings(out);
        let frequency = crossings as f32 / (2.0 * seconds);
        assert!(
            (frequency - expected_hz).abs() < 10.0,
            "{label}: frequency {frequency} Hz from {crossings} crossings, expected about {expected_hz} Hz"
        );
    }

    #[test]
    fn resamples_48k_sine_to_16k() {
        let input = sine_wave(48_000, 440.0, 48_000, 1);
        assert_sine(&render(48_000, 1, &input), 1.0, 440.0, "48 kHz");
    }

    #[test]
    fn resamples_44k1_sine_to_16k() {
        let input = sine_wave(44_100, 440.0, 44_100, 1);
        assert_sine(&render(44_100, 1, &input), 1.0, 440.0, "44.1 kHz");
    }

    #[test]
    fn resamples_96k_sine_to_16k() {
        let input = sine_wave(96_000, 440.0, 96_000, 1);
        assert_sine(&render(96_000, 1, &input), 1.0, 440.0, "96 kHz");
    }

    #[test]
    fn downmixes_stereo_by_averaging_channels() {
        let mut converter = AudioConverter::new(16_000, 2).expect("create converter");
        let mut out = Vec::new();
        converter.push(&[1.0, -1.0, 0.25, 0.75, 0.5, 0.5], &mut out);
        let expected = [0.0, 0.5, 0.5];
        assert_eq!(out.len(), expected.len());
        for (got, want) in out.iter().zip(expected) {
            assert!((got - want).abs() < 1e-6, "got {got}, want {want}");
        }
        converter.flush(&mut out);
        assert_eq!(
            out.len(),
            expected.len(),
            "flush must not add samples in pass-through"
        );
    }

    #[test]
    fn downmixes_stereo_before_resampling() {
        let input = sine_wave(48_000, 440.0, 48_000, 2);
        assert_sine(&render(48_000, 2, &input), 1.0, 440.0, "48 kHz stereo");
    }

    #[test]
    fn ignores_trailing_partial_frame() {
        let mut converter = AudioConverter::new(16_000, 2).expect("create converter");
        let mut out = Vec::new();
        converter.push(&[1.0, 3.0, 0.5], &mut out);
        assert_eq!(out, vec![2.0]);
    }

    #[test]
    fn passes_16k_mono_through_unchanged() {
        let input: Vec<f32> = (0..1_000)
            .map(|index| (index as f32 * 0.01).sin())
            .collect();
        let mut converter = AudioConverter::new(16_000, 1).expect("create converter");
        let mut out = Vec::new();
        converter.push(&input, &mut out);
        assert_eq!(out, input);
        converter.flush(&mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn arbitrary_push_sizes_match_single_push() {
        let sizes = [1, 2, 3, 5, 13, 64, 333, 1_025, 4_096];
        for (rate, channels) in [(48_000_u32, 1_u16), (44_100, 2), (16_000, 1), (16_000, 2)] {
            let input = sine_wave(rate, 440.0, 8_000, usize::from(channels));
            let single = render(rate, channels, &input);
            let mut converter =
                AudioConverter::new(rate, channels).expect("create chunked converter");
            let mut chunked = Vec::new();
            let mut offset = 0;
            let mut index = 0;
            while offset < input.len() {
                let step = sizes[index % sizes.len()] * usize::from(channels);
                let end = (offset + step).min(input.len());
                converter.push(&input[offset..end], &mut chunked);
                offset = end;
                index += 1;
            }
            converter.flush(&mut chunked);
            assert_eq!(chunked, single, "rate {rate}, channels {channels}");
        }
    }

    #[test]
    fn empty_push_emits_nothing() {
        let mut converter = AudioConverter::new(48_000, 1).expect("create converter");
        let mut out = Vec::new();
        converter.push(&[], &mut out);
        converter.flush(&mut out);
        assert!(out.is_empty());
    }

    fn tone_chunk(seconds: f32, amplitude: f32) -> Vec<f32> {
        let samples = (seconds * TARGET_RATE as f32).round() as usize;
        (0..samples)
            .map(|frame| {
                let time = frame as f32 / TARGET_RATE as f32;
                (std::f32::consts::TAU * 440.0 * time).sin() * amplitude
            })
            .collect()
    }

    #[test]
    fn voice_level_rises_on_speech_and_decays_on_silence() {
        let mut meter = VoiceLevel::new();
        assert_eq!(meter.level(), 0.0);
        let speech = tone_chunk(0.02, 0.5);
        let mut previous = meter.push(&speech);
        assert!(previous > 0.0);
        for _ in 0..25 {
            let level = meter.push(&speech);
            assert!(
                level >= previous,
                "level fell from {previous} to {level} during speech"
            );
            previous = level;
        }
        assert!(previous > 0.5, "speech level {previous} did not rise");

        let silence = vec![0.0; speech.len()];
        for _ in 0..100 {
            let level = meter.push(&silence);
            assert!(
                level <= previous,
                "level rose from {previous} to {level} on silence"
            );
            previous = level;
        }
        assert!(previous < 0.05, "silence level {previous} did not decay");
    }

    #[test]
    fn voice_level_attacks_faster_than_it_releases() {
        let speech = tone_chunk(0.02, 0.8);
        let silence = vec![0.0; speech.len()];

        let mut rising = VoiceLevel::new();
        let mut attack_chunks = 0;
        while rising.push(&speech) < 0.5 {
            attack_chunks += 1;
            assert!(attack_chunks < 100, "level did not rise");
        }

        let mut falling = VoiceLevel::new();
        for _ in 0..100 {
            falling.push(&speech);
        }
        assert!(falling.level() > 0.9);
        let mut release_chunks = 0;
        while falling.push(&silence) > 0.5 {
            release_chunks += 1;
            assert!(release_chunks < 100, "level did not fall");
        }

        assert!(
            attack_chunks < release_chunks,
            "attack took {attack_chunks} chunks, release took {release_chunks}"
        );
    }

    #[test]
    fn voice_level_clamps_loud_and_quiet_input() {
        let mut loud = VoiceLevel::new();
        let speech = tone_chunk(0.02, 1.0);
        for _ in 0..20 {
            let level = loud.push(&speech);
            assert!((0.0..=1.0).contains(&level), "level {level} out of range");
        }
        assert!(loud.level() > 0.99);

        let mut extreme = VoiceLevel::new();
        let clipped = tone_chunk(0.02, 10.0);
        for _ in 0..200 {
            extreme.push(&clipped);
        }
        assert!(
            (0.999..=1.0).contains(&extreme.level()),
            "extreme level {} must clamp to 1",
            extreme.level()
        );

        let mut quiet = VoiceLevel::new();
        let below_gate = tone_chunk(0.02, 0.001);
        for _ in 0..50 {
            assert_eq!(quiet.push(&below_gate), 0.0);
        }
        assert_eq!(quiet.level(), 0.0);
    }

    #[test]
    fn voice_level_reacts_to_quiet_microphone_speech() {
        // Core-audio probes on the owner's laptop show ambient RMS ~0.001 and
        // quiet speech around 3-5 millivolts, so the gate must stay tiny.
        let mut meter = VoiceLevel::new();
        let ambient = tone_chunk(0.02, 0.0013);
        for _ in 0..50 {
            assert_eq!(meter.push(&ambient), 0.0);
        }
        let quiet_speech = tone_chunk(0.02, 0.005);
        let mut level = 0.0;
        for _ in 0..20 {
            level = meter.push(&quiet_speech);
        }
        assert!(
            level > 0.16,
            "quiet speech level {level} must resume the cat face"
        );
    }

    #[test]
    fn voice_level_ignores_empty_chunks_and_non_finite_input() {
        let mut meter = VoiceLevel::new();
        assert_eq!(meter.push(&[]), 0.0);
        let speech = tone_chunk(0.02, 0.5);
        let level = meter.push(&speech);
        assert!(level > 0.0);
        assert_eq!(meter.push(&[]), level, "empty chunk must change nothing");
        assert_eq!(meter.level(), level);

        let mut broken = VoiceLevel::new();
        for _ in 0..10 {
            let level = broken.push(&[f32::NAN; 320]);
            assert!(level.is_finite(), "level {level} must stay finite");
        }
        assert_eq!(broken.level(), 0.0);

        meter.reset();
        assert_eq!(meter.level(), 0.0);
        assert_eq!(VoiceLevel::default().level(), 0.0);
    }

    #[test]
    fn early_buffer_keeps_order_and_drains() {
        let mut buffer = EarlyBuffer::new();
        assert!(buffer.is_empty());
        assert_eq!(buffer.len(), 0);
        buffer.push(&[0.1, 0.2]);
        buffer.push(&[0.3]);
        assert_eq!(buffer.len(), 3);
        assert!(!buffer.is_empty());
        assert_eq!(buffer.drain(), vec![0.1, 0.2, 0.3]);
        assert!(buffer.is_empty());
        assert_eq!(buffer.len(), 0);
        assert!(buffer.drain().is_empty());
    }

    #[test]
    fn unique_names_are_shown_as_is() {
        let labels = device_labels(&[
            ("Built-in Microphone", "alsa:hw:0,0"),
            ("USB Mic", "alsa:hw:1,0"),
        ]);
        assert_eq!(
            labels,
            vec!["Built-in Microphone".to_owned(), "USB Mic".to_owned()]
        );
    }

    #[test]
    fn empty_names_fall_back_to_ids() {
        let labels = device_labels(&[("", "alsa:hw:2,0"), ("USB Mic", "alsa:hw:1,0")]);
        assert_eq!(labels, vec!["alsa:hw:2,0".to_owned(), "USB Mic".to_owned()]);
    }

    #[test]
    fn duplicated_names_get_id_suffix() {
        let labels = device_labels(&[
            ("Microphone", "alsa:hw:0,0"),
            ("USB Mic", "alsa:hw:1,0"),
            ("Microphone", "alsa:hw:2,0"),
        ]);
        assert_eq!(
            labels,
            vec![
                "Microphone (alsa:hw:0,0)".to_owned(),
                "USB Mic".to_owned(),
                "Microphone (alsa:hw:2,0)".to_owned(),
            ]
        );
    }

    #[test]
    fn duplicated_empty_names_use_ids_without_parentheses() {
        let labels = device_labels(&[("", "alsa:hw:0,0"), ("", "alsa:hw:1,0")]);
        assert_eq!(
            labels,
            vec!["alsa:hw:0,0".to_owned(), "alsa:hw:1,0".to_owned()]
        );
    }

    #[test]
    fn chooses_stored_device_when_available() {
        let available = vec!["alsa:hw:0,0".to_owned(), "alsa:hw:1,0".to_owned()];
        assert_eq!(
            choose_device(Some("alsa:hw:1,0"), Some("alsa:hw:0,0"), &available),
            Some("alsa:hw:1,0".to_owned())
        );
    }

    #[test]
    fn falls_back_to_default_when_stored_is_missing_or_absent() {
        let available = vec!["alsa:hw:0,0".to_owned(), "alsa:hw:1,0".to_owned()];
        assert_eq!(
            choose_device(Some("alsa:hw:9,0"), Some("alsa:hw:0,0"), &available),
            Some("alsa:hw:0,0".to_owned())
        );
        assert_eq!(
            choose_device(None, Some("alsa:hw:0,0"), &available),
            Some("alsa:hw:0,0".to_owned())
        );
    }

    #[test]
    fn returns_none_when_no_usable_device_exists() {
        let available = vec!["alsa:hw:0,0".to_owned()];
        assert_eq!(choose_device(None, None, &available), None);
        assert_eq!(
            choose_device(Some("stale"), Some("also-stale"), &available),
            None
        );
        assert_eq!(choose_device(None, Some("alsa:hw:0,0"), &[]), None);
    }
}
