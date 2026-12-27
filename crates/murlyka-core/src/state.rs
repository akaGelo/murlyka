//! Persistent per-user state stored as TOML.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Persistent per-user configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Whether the user already left the first-run welcome screen.
    pub intro_seen: bool,
    /// Chosen input device identifier; absent means the system default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<String>,
}

impl Config {
    /// Default state for a missing config file.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            intro_seen: false,
            microphone: None,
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
    }

    #[test]
    fn roundtrip_preserves_intro_seen() {
        for intro_seen in [false, true] {
            let config = Config {
                intro_seen,
                microphone: None,
            };
            let text = config.to_toml().expect("serialize config");
            let parsed = Config::from_toml(&text).expect("parse serialized config");
            assert_eq!(parsed, config);
        }
    }

    #[test]
    fn old_config_without_microphone_loads_with_none() {
        let config = Config::from_toml("intro_seen = true\n").expect("parse old config");
        assert!(config.intro_seen);
        assert_eq!(config.microphone, None);
    }

    #[test]
    fn roundtrip_preserves_microphone() {
        let config = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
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
