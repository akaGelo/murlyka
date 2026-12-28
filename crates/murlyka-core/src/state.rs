//! Persistent per-user state stored as TOML.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Paste shortcut sent in a Wayland session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteShortcut {
    /// Ctrl+V, pastes in most application windows.
    #[default]
    CtrlV,
    /// Ctrl+Shift+V, pastes in native terminals.
    CtrlShiftV,
}

impl PasteShortcut {
    /// Short label shown in the paste-shortcut chip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CtrlV => "Ctrl+V",
            Self::CtrlShiftV => "Ctrl+Shift+V",
        }
    }
}

/// Persistent per-user configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Whether the user already left the first-run welcome screen.
    pub intro_seen: bool,
    /// Chosen input device identifier; absent means the system default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<String>,
    /// Paste shortcut used in Wayland sessions, always written so the key is
    /// discoverable.
    #[serde(default)]
    pub paste_shortcut: PasteShortcut,
    /// Restore token of the persistent Wayland RemoteDesktop session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wayland_restore_token: Option<String>,
}

impl Config {
    /// Default state for a missing config file.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            intro_seen: false,
            microphone: None,
            paste_shortcut: PasteShortcut::CtrlV,
            wayland_restore_token: None,
        }
    }

    /// Parses a config from TOML text.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::Parse`] when `text` is not valid TOML for [`Config`].
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        toml::from_str(text).map_err(ConfigError::Parse)
    }

    /// Serializes the config as TOML text.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::Serialize`] when serialization fails.
    pub fn to_toml(&self) -> Result<String, ConfigError> {
        toml::to_string(self).map_err(ConfigError::Serialize)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

/// Failure to parse or serialize [`Config`].
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The TOML text is invalid or has a field of the wrong type.
    #[error("invalid config TOML: {0}")]
    Parse(toml::de::Error),
    /// The config could not be serialized to TOML.
    #[error("serializing config: {0}")]
    Serialize(toml::ser::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_toml_yields_defaults() {
        let config = Config::from_toml("").expect("parse empty TOML");
        assert_eq!(config, Config::default());
        assert!(!config.intro_seen);
        assert_eq!(config.paste_shortcut, PasteShortcut::CtrlV);
        assert_eq!(config.wayland_restore_token, None);
    }

    #[test]
    fn roundtrip_preserves_intro_seen() {
        for intro_seen in [false, true] {
            let config = Config {
                intro_seen,
                ..Config::default()
            };
            let text = config.to_toml().expect("serialize config");
            let parsed = Config::from_toml(&text).expect("parse serialized config");
            assert_eq!(parsed, config);
        }
    }

    #[test]
    fn old_config_without_new_keys_loads_with_defaults() {
        let config = Config::from_toml("intro_seen = true\n").expect("parse old config");
        assert!(config.intro_seen);
        assert_eq!(config.microphone, None);
        assert_eq!(config.paste_shortcut, PasteShortcut::CtrlV);
        assert_eq!(config.wayland_restore_token, None);
    }

    #[test]
    fn roundtrip_preserves_microphone() {
        let config = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
            ..Config::default()
        };
        let text = config.to_toml().expect("serialize config");
        assert!(
            text.contains("microphone = \"alsa:hw:1,0\""),
            "toml: {text}"
        );
        let parsed = Config::from_toml(&text).expect("parse serialized config");
        assert_eq!(parsed, config);
    }

    #[test]
    fn none_microphone_is_not_serialized() {
        let text = Config::new().to_toml().expect("serialize config");
        assert!(!text.contains("microphone"), "toml: {text}");
    }

    #[test]
    fn default_paste_shortcut_is_always_serialized() {
        let text = Config::new().to_toml().expect("serialize config");
        assert!(text.contains("paste_shortcut = \"ctrl_v\""), "toml: {text}");
    }

    #[test]
    fn parses_and_roundtrips_paste_shortcut_values() {
        for (value, expected) in [
            ("ctrl_v", PasteShortcut::CtrlV),
            ("ctrl_shift_v", PasteShortcut::CtrlShiftV),
        ] {
            let config = Config::from_toml(&format!("paste_shortcut = \"{value}\"\n"))
                .expect("parse paste shortcut");
            assert_eq!(config.paste_shortcut, expected);
            let text = config.to_toml().expect("serialize config");
            let parsed = Config::from_toml(&text).expect("parse serialized config");
            assert_eq!(parsed.paste_shortcut, expected);
        }
    }

    #[test]
    fn invalid_paste_shortcut_is_an_error() {
        assert!(Config::from_toml("paste_shortcut = \"ctrl_alt_v\"").is_err());
        assert!(Config::from_toml("paste_shortcut = \"Ctrl+V\"").is_err());
        assert!(Config::from_toml("paste_shortcut = 1").is_err());
    }

    #[test]
    fn roundtrip_preserves_wayland_restore_token() {
        let config = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
            paste_shortcut: PasteShortcut::CtrlShiftV,
            wayland_restore_token: Some("restore-token-value".to_owned()),
        };
        let text = config.to_toml().expect("serialize config");
        assert!(
            text.contains("wayland_restore_token = \"restore-token-value\""),
            "toml: {text}"
        );
        let parsed = Config::from_toml(&text).expect("parse serialized config");
        assert_eq!(parsed, config);
    }

    #[test]
    fn none_wayland_restore_token_is_not_serialized() {
        let text = Config::new().to_toml().expect("serialize config");
        assert!(!text.contains("wayland_restore_token"), "toml: {text}");
    }

    #[test]
    fn paste_shortcut_labels() {
        assert_eq!(PasteShortcut::CtrlV.label(), "Ctrl+V");
        assert_eq!(PasteShortcut::CtrlShiftV.label(), "Ctrl+Shift+V");
    }

    #[test]
    fn parses_explicit_intro_seen() {
        assert!(
            Config::from_toml("intro_seen = true")
                .expect("parse true")
                .intro_seen
        );
        assert!(
            !Config::from_toml("intro_seen = false")
                .expect("parse false")
                .intro_seen
        );
    }

    #[test]
    fn malformed_toml_is_an_error() {
        assert!(Config::from_toml("intro_seen = [").is_err());
        assert!(Config::from_toml("not a config").is_err());
        assert!(Config::from_toml(r#"intro_seen = "yes""#).is_err());
    }
}
