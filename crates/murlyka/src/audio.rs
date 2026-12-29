//! Microphone enumeration and capture built on `cpal`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, Device, DeviceId, ErrorKind, Host, InputCallbackInfo, SampleFormat, Stream};
use murlyka_core::audio::{
    AudioConverter, SampleEncoding, VoiceLevel, choose_device, device_labels,
};
use thiserror::Error;

/// Input device as offered to the microphone list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    /// System identifier stored in `config.toml`.
    pub id: String,
    /// Device name exactly as reported by the operating system.
    pub name: String,
    /// Display label: `name`, or `name (id)` / `id` when disambiguation is needed.
    pub label: String,
    /// Whether this is the system default input device.
    pub is_default: bool,
}

/// Failure to list or capture microphone audio.
#[derive(Debug, Error)]
pub enum AudioError {
    /// No input device exists on the system.
    #[error("no input device available")]
    NoInputDevice,
    /// The device is gone or busy.
    #[error("input device is not available")]
    DeviceUnavailable,
    /// The operating system denied microphone access.
    #[error("microphone access denied")]
    PermissionDenied,
    /// The device or stream configuration is invalid.
    #[error("invalid audio configuration: {0}")]
    Config(String),
    /// The audio stream failed.
    #[error("audio stream error: {0}")]
    Stream(String),
    /// The device uses a sample format the converter does not support.
    #[error("unsupported sample format: {0}")]
    UnsupportedFormat(String),
    /// Audio conversion failed.
    #[error(transparent)]
    Conversion(#[from] murlyka_core::audio::AudioError),
}

/// Device facts before labels and default marking are derived.
struct RawInputDevice {
    id: String,
    name: String,
}

/// Lists input devices in operating system order.
///
/// Names are shown exactly as the OS reports them; empty names fall back to the
/// system id and duplicate names get the id suffix from [`device_labels`]. The
/// system default input device is marked.
///
/// # Errors
///
/// Returns the classified [`AudioError`] when the system audio host cannot
/// enumerate devices.
pub fn list_input_devices() -> Result<Vec<InputDevice>, AudioError> {
    let host = cpal::default_host();
    let devices = host.input_devices().map_err(classify_cpal_error)?;
    let default_id = host
        .default_input_device()
        .and_then(|device| device.id().ok())
        .map(|id| id.to_string());
    let raw = devices
        .filter_map(|device| {
            let id = device.id().ok()?.to_string();
            let name = device
                .description()
                .map(|description| description.name().to_owned())
                .unwrap_or_default();
            Some(RawInputDevice { id, name })
        })
        .collect();
    Ok(label_devices(raw, default_id.as_deref()))
}

/// Applies the core label rule and marks the default device by its id.
fn label_devices(raw: Vec<RawInputDevice>, default_id: Option<&str>) -> Vec<InputDevice> {
    let pairs: Vec<(&str, &str)> = raw
        .iter()
        .map(|device| (device.name.as_str(), device.id.as_str()))
        .collect();
    let labels = device_labels(&pairs);
    raw.into_iter()
        .zip(labels)
        .map(|(device, label)| InputDevice {
            is_default: default_id == Some(device.id.as_str()),
            id: device.id,
            name: device.name,
            label,
        })
        .collect()
}

/// Active microphone capture delivering mono 16 kHz `f32` chunks.
///
/// Captured audio stays in memory and is never written to disk. Dropping the
/// value stops and releases the stream.
pub struct Capture {
    stream: Option<Stream>,
    errors: mpsc::Receiver<AudioError>,
    voice_level: Arc<AtomicU32>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        // Stop the stream before clearing so a callback cannot write a stale
        // level after the reset.
        self.stream = None;
        store_voice_level(&self.voice_level, 0.0);
    }
}

impl Capture {
    /// Starts capturing from the stored device, or the system default when
    /// `device_id` is `None` or no longer available.
    ///
    /// `on_samples` runs on the audio callback thread and receives 16 kHz mono
    /// chunks. Asynchronous stream errors are available through
    /// [`Capture::try_error`].
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::NoInputDevice`] when the system has no usable input
    /// device, or the classified error when the device configuration or stream
    /// cannot be opened or started.
    pub fn start(
        device_id: Option<&str>,
        mut on_samples: impl FnMut(&[f32]) + Send + 'static,
    ) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = open_device(&host, device_id)?;
        let supported = device.default_input_config().map_err(classify_cpal_error)?;
        let encoding = encoding_for(supported.sample_format())?;
        let mut converter = AudioConverter::new(supported.sample_rate(), supported.channels())?;
        let voice_level = Arc::new(AtomicU32::new(0));
        let callback_level = Arc::clone(&voice_level);
        let mut meter = VoiceLevel::new();

        let data_callback = move |data: &Data, _info: &InputCallbackInfo| {
            let samples = encoding.decode(data.bytes());
            let mut chunk = Vec::new();
            converter.push(&samples, &mut chunk);
            if !chunk.is_empty() {
                let level = meter.push(&chunk);
                store_voice_level(&callback_level, level);
                on_samples(&chunk);
            }
        };
        let (error_tx, error_rx) = mpsc::channel();
        let error_callback = move |error: cpal::Error| {
            if !is_fatal_kind(error.kind()) {
                return;
            }
            let _ = error_tx.send(classify_cpal_error(error));
        };

        let stream = device
            .build_input_stream_raw(
                supported.config(),
                supported.sample_format(),
                data_callback,
                error_callback,
                None,
            )
            .map_err(classify_cpal_error)?;
        stream.play().map_err(classify_cpal_error)?;
        Ok(Self {
            stream: Some(stream),
            errors: error_rx,
            voice_level,
        })
    }

    /// Returns the next stream error, if one has been reported.
    #[must_use]
    pub fn try_error(&self) -> Option<AudioError> {
        match self.errors.try_recv() {
            Ok(error) => Some(error),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(AudioError::Stream("error channel closed".to_owned()))
            }
        }
    }

    /// Latest smoothed voice level of the capture stream.
    ///
    /// Runs from `0.0` for silence to `1.0` for loud speech and is computed
    /// from the same chunks that are passed to the sample callback.
    #[must_use]
    pub fn voice_level(&self) -> f32 {
        load_voice_level(&self.voice_level)
    }
}

/// Stores a clamped finite voice level as `f32` bits in a shared atomic.
fn store_voice_level(level: &AtomicU32, value: f32) {
    let value = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    level.store(value.to_bits(), Ordering::Relaxed);
}

/// Loads a shared voice level, treating invalid bits as silence.
fn load_voice_level(level: &AtomicU32) -> f32 {
    let value = f32::from_bits(level.load(Ordering::Relaxed));
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Resolves the stored or default input device by its system id.
fn open_device(host: &Host, device_id: Option<&str>) -> Result<Device, AudioError> {
    let available: Vec<String> = host
        .input_devices()
        .map_err(classify_cpal_error)?
        .filter_map(|device| device.id().ok().map(|id| id.to_string()))
        .collect();
    let default_device = host.default_input_device();
    let default_id = default_device
        .as_ref()
        .and_then(|device| device.id().ok())
        .map(|id| id.to_string());
    if let Some(chosen) = choose_device(device_id, default_id.as_deref(), &available) {
        let parsed: DeviceId = chosen.parse().map_err(classify_cpal_error)?;
        return host
            .device_by_id(&parsed)
            .ok_or(AudioError::DeviceUnavailable);
    }
    // Some backends expose a default device that is missing from the list.
    default_device.ok_or(AudioError::NoInputDevice)
}

/// Maps a `cpal` sample format to a core encoding.
fn encoding_for(format: SampleFormat) -> Result<SampleEncoding, AudioError> {
    match format {
        SampleFormat::F32 => Ok(SampleEncoding::F32),
        SampleFormat::F64 => Ok(SampleEncoding::F64),
        SampleFormat::I16 => Ok(SampleEncoding::I16),
        SampleFormat::U16 => Ok(SampleEncoding::U16),
        SampleFormat::I32 => Ok(SampleEncoding::I32),
        SampleFormat::U32 => Ok(SampleEncoding::U32),
        SampleFormat::I8 => Ok(SampleEncoding::I8),
        SampleFormat::U8 => Ok(SampleEncoding::U8),
        other => Err(AudioError::UnsupportedFormat(other.to_string())),
    }
}

/// Whether a stream error means capture is broken.
///
/// `DeviceChanged` and `RealtimeDenied` are informational: the stream keeps
/// running and must not be reported as a failure.
fn is_fatal_kind(kind: ErrorKind) -> bool {
    !matches!(kind, ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied)
}

/// Classifies a `cpal` error into the app audio error.
fn classify_cpal_error(error: cpal::Error) -> AudioError {
    classify_kind(error.kind(), &error.to_string())
}

fn classify_kind(kind: ErrorKind, message: &str) -> AudioError {
    match kind {
        ErrorKind::PermissionDenied => AudioError::PermissionDenied,
        ErrorKind::DeviceNotAvailable | ErrorKind::DeviceBusy => AudioError::DeviceUnavailable,
        // An absent host or an input request on an output-only device leaves no
        // usable microphone.
        ErrorKind::HostUnavailable | ErrorKind::UnsupportedOperation => AudioError::NoInputDevice,
        ErrorKind::UnsupportedConfig | ErrorKind::InvalidInput => {
            AudioError::Config(message.to_owned())
        }
        _ => AudioError::Stream(message.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: &str, name: &str) -> RawInputDevice {
        RawInputDevice {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn labels_disambiguate_and_mark_default_device() {
        let devices = label_devices(
            vec![
                raw("alsa:hw:0,0", "Microphone"),
                raw("alsa:hw:1,0", "Microphone"),
                raw("alsa:hw:2,0", "USB Mic"),
                raw("alsa:hw:3,0", ""),
            ],
            Some("alsa:hw:1,0"),
        );
        assert_eq!(devices.len(), 4);
        assert_eq!(devices[0].id, "alsa:hw:0,0");
        assert_eq!(devices[0].name, "Microphone");
        assert_eq!(devices[0].label, "Microphone (alsa:hw:0,0)");
        assert!(!devices[0].is_default);
        assert_eq!(devices[1].label, "Microphone (alsa:hw:1,0)");
        assert!(devices[1].is_default);
        assert_eq!(devices[2].label, "USB Mic");
        assert_eq!(devices[2].name, "USB Mic");
        assert_eq!(devices[2].id, "alsa:hw:2,0");
        assert_eq!(devices[3].label, "alsa:hw:3,0");
        assert_eq!(devices[3].name, "");
    }

    #[test]
    fn labels_without_default_mark_nothing() {
        let devices = label_devices(vec![raw("alsa:hw:0,0", "Mic")], None);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].label, "Mic");
        assert!(!devices[0].is_default);
    }

    #[test]
    fn maps_all_supported_sample_formats() {
        let cases = [
            (SampleFormat::F32, SampleEncoding::F32),
            (SampleFormat::F64, SampleEncoding::F64),
            (SampleFormat::I16, SampleEncoding::I16),
            (SampleFormat::U16, SampleEncoding::U16),
            (SampleFormat::I32, SampleEncoding::I32),
            (SampleFormat::U32, SampleEncoding::U32),
            (SampleFormat::I8, SampleEncoding::I8),
            (SampleFormat::U8, SampleEncoding::U8),
        ];
        for (format, expected) in cases {
            assert_eq!(encoding_for(format).ok(), Some(expected), "format {format}");
        }
    }

    #[test]
    fn rejects_unsupported_sample_formats() {
        for format in [
            SampleFormat::I24,
            SampleFormat::U24,
            SampleFormat::I64,
            SampleFormat::U64,
            SampleFormat::DsdU8,
        ] {
            let error = encoding_for(format).expect_err("format must be unsupported");
            assert!(
                matches!(&error, AudioError::UnsupportedFormat(name) if name == &format.to_string()),
                "format {format}: {error:?}"
            );
        }
    }

    #[test]
    fn classifies_permission_denied() {
        assert!(matches!(
            classify_kind(ErrorKind::PermissionDenied, "denied"),
            AudioError::PermissionDenied
        ));
    }

    #[test]
    fn classifies_unavailable_and_busy_as_device_unavailable() {
        for kind in [ErrorKind::DeviceNotAvailable, ErrorKind::DeviceBusy] {
            assert!(
                matches!(classify_kind(kind, "gone"), AudioError::DeviceUnavailable),
                "kind {kind:?}"
            );
        }
    }

    #[test]
    fn classifies_missing_host_and_output_only_device_as_no_input() {
        for kind in [ErrorKind::HostUnavailable, ErrorKind::UnsupportedOperation] {
            assert!(
                matches!(classify_kind(kind, "none"), AudioError::NoInputDevice),
                "kind {kind:?}"
            );
        }
    }

    #[test]
    fn classifies_configuration_errors_with_message() {
        for kind in [ErrorKind::UnsupportedConfig, ErrorKind::InvalidInput] {
            let error = classify_kind(kind, "bad config");
            assert!(
                matches!(&error, AudioError::Config(message) if message == "bad config"),
                "kind {kind:?}: {error:?}"
            );
        }
    }

    #[test]
    fn classifies_remaining_kinds_as_stream_errors() {
        for kind in [
            ErrorKind::StreamInvalidated,
            ErrorKind::ResourceExhausted,
            ErrorKind::Xrun,
            ErrorKind::BackendError,
            ErrorKind::Other,
        ] {
            let error = classify_kind(kind, "boom");
            assert!(
                matches!(&error, AudioError::Stream(message) if message == "boom"),
                "kind {kind:?}: {error:?}"
            );
        }
    }

    #[test]
    fn non_fatal_kinds_are_ignored() {
        for kind in [ErrorKind::DeviceChanged, ErrorKind::RealtimeDenied] {
            assert!(!is_fatal_kind(kind), "kind {kind:?} must not fail capture");
        }
        assert!(is_fatal_kind(ErrorKind::Xrun));
    }

    #[test]
    fn cpal_error_keeps_its_kind_for_classification() {
        let error = cpal::Error::with_message(ErrorKind::PermissionDenied, "not allowed");
        assert!(matches!(
            classify_cpal_error(error),
            AudioError::PermissionDenied
        ));
    }

    #[test]
    fn core_conversion_errors_wrap_into_audio_error() {
        let error = AudioError::from(murlyka_core::audio::AudioError::UnsupportedEncoding);
        assert!(matches!(error, AudioError::Conversion(_)), "{error:?}");
    }

    #[test]
    fn shared_voice_level_round_trips_and_clamps() {
        let atomic = AtomicU32::new(0);
        assert_eq!(load_voice_level(&atomic), 0.0);
        store_voice_level(&atomic, 0.5);
        assert_eq!(load_voice_level(&atomic), 0.5);
        store_voice_level(&atomic, 2.0);
        assert_eq!(load_voice_level(&atomic), 1.0);
        store_voice_level(&atomic, -1.0);
        assert_eq!(load_voice_level(&atomic), 0.0);
        store_voice_level(&atomic, f32::NAN);
        assert_eq!(load_voice_level(&atomic), 0.0);
        atomic.store(f32::INFINITY.to_bits(), Ordering::Relaxed);
        assert_eq!(load_voice_level(&atomic), 0.0);
        atomic.store(0x7fc0_0000, Ordering::Relaxed);
        assert_eq!(load_voice_level(&atomic), 0.0);
    }

    #[test]
    fn lists_input_devices_without_requiring_hardware() {
        match list_input_devices() {
            Ok(devices) => {
                for device in &devices {
                    assert!(
                        !device.id.is_empty(),
                        "device id must not be empty: {device:?}"
                    );
                    assert!(
                        !device.label.is_empty(),
                        "device label must not be empty: {device:?}"
                    );
                }
            }
            Err(error) => {
                assert!(!error.to_string().is_empty(), "error must explain itself");
            }
        }
    }
}
