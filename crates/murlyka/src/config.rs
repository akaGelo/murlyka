//! Loading and atomic saving of `<config_dir>/config.toml`.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use anyhow::Context;
use murlyka_core::state::{Config, PasteShortcut};

const CONFIG_FILE_NAME: &str = "config.toml";
const TEMP_FILE_NAME: &str = "config.toml.tmp";

/// Loads the config from `config_dir/config.toml`.
///
/// A missing file yields [`Config::default`]; a malformed file is an error and
/// is never rewritten.
///
/// # Errors
///
/// Returns an error when the file exists but cannot be read or parsed.
pub fn load(config_dir: &Path) -> anyhow::Result<Config> {
    let path = config_dir.join(CONFIG_FILE_NAME);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => {
            return Err(error).with_context(|| format!("reading config {}", path.display()));
        }
    };
    Config::from_toml(&text).with_context(|| format!("parsing config {}", path.display()))
}

/// Saves `config` through a same-directory temporary file and rename.
///
/// # Errors
///
/// Returns an error when the directory or temporary file cannot be created,
/// the temporary file cannot be written and synced, or the rename fails.
pub fn save_atomic(config_dir: &Path, config: &Config) -> anyhow::Result<()> {
    fs::create_dir_all(config_dir)
        .with_context(|| format!("creating config directory {}", config_dir.display()))?;
    let text = config.to_toml().context("serializing config")?;
    let temp_path = config_dir.join(TEMP_FILE_NAME);
    if let Err(error) = write_temp_file(&temp_path, &text) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    let path = config_dir.join(CONFIG_FILE_NAME);
    if let Err(error) = fs::rename(&temp_path, &path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error).with_context(|| format!("replacing config {}", path.display()));
    }
    Ok(())
}

/// Persists `intro_seen = true`, keeping the rest of the config.
///
/// # Errors
///
/// Returns an error when the config cannot be loaded or saved.
pub fn mark_intro_seen(config_dir: &Path) -> anyhow::Result<()> {
    let mut config = load(config_dir)?;
    config.intro_seen = true;
    save_atomic(config_dir, &config)
}

/// Persists the chosen microphone identifier, keeping the rest of the config.
///
/// `None` clears the stored choice so the system default is used.
///
/// # Errors
///
/// Returns an error when the config cannot be loaded or saved.
pub fn set_microphone(config_dir: &Path, microphone: Option<&str>) -> anyhow::Result<()> {
    let mut config = load(config_dir)?;
    config.microphone = microphone.map(str::to_owned);
    save_atomic(config_dir, &config)
}

/// Persists the Wayland paste shortcut, keeping the rest of the config.
///
/// # Errors
///
/// Returns an error when the config cannot be loaded or saved.
pub fn set_paste_shortcut(config_dir: &Path, shortcut: PasteShortcut) -> anyhow::Result<()> {
    let mut config = load(config_dir)?;
    config.paste_shortcut = shortcut;
    save_atomic(config_dir, &config)
}

/// Persists the Wayland portal restore token, keeping the rest of the config.
///
/// `None` clears the stored token. The token is never logged.
///
/// # Errors
///
/// Returns an error when the config cannot be loaded or saved.
#[cfg(any(target_os = "linux", test))]
pub fn set_wayland_restore_token(config_dir: &Path, token: Option<&str>) -> anyhow::Result<()> {
    let mut config = load(config_dir)?;
    config.wayland_restore_token = token.map(str::to_owned);
    save_atomic(config_dir, &config)
}

fn write_temp_file(path: &Path, text: &str) -> anyhow::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // The config may hold the portal restore token; keep it private.
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("creating temporary config {}", path.display()))?;
    file.write_all(text.as_bytes())
        .with_context(|| format!("writing temporary config {}", path.display()))?;
    file.sync_all()
        .with_context(|| format!("syncing temporary config {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn missing_config_loads_defaults() {
        let dir = TempDir::new("config-missing");
        let config = load(dir.path()).expect("load missing config");
        assert_eq!(config, Config::default());
        assert!(!dir.path().join(CONFIG_FILE_NAME).exists());
    }

    #[test]
    fn save_and_load_roundtrip_creates_directory() {
        let dir = TempDir::new("config-roundtrip");
        let config_dir = dir.path().join("nested");
        let config = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
            paste_shortcut: PasteShortcut::CtrlShiftV,
            wayland_restore_token: Some("restore-token".to_owned()),
        };
        save_atomic(&config_dir, &config).expect("save config");
        assert!(!config_dir.join(TEMP_FILE_NAME).exists());
        assert_eq!(load(&config_dir).expect("load saved config"), config);
        let text = fs::read_to_string(config_dir.join(CONFIG_FILE_NAME)).expect("read config file");
        assert_eq!(Config::from_toml(&text).expect("parse saved TOML"), config);
    }

    #[test]
    fn save_atomic_replaces_existing_file() {
        let dir = TempDir::new("config-replace");
        save_atomic(
            dir.path(),
            &Config {
                intro_seen: true,
                ..Config::default()
            },
        )
        .expect("first save");
        save_atomic(
            dir.path(),
            &Config {
                intro_seen: false,
                ..Config::default()
            },
        )
        .expect("second save");
        assert_eq!(load(dir.path()).expect("reload config"), Config::default());
        assert!(!dir.path().join(TEMP_FILE_NAME).exists());
    }

    #[test]
    fn malformed_config_is_an_error_and_untouched() {
        let dir = TempDir::new("config-malformed");
        let path = dir.path().join(CONFIG_FILE_NAME);
        let malformed = "intro_seen = [\n";
        fs::write(&path, malformed).expect("write malformed config");
        assert!(load(dir.path()).is_err());
        assert_eq!(
            fs::read_to_string(&path).expect("read config"),
            malformed,
            "malformed config must not be overwritten"
        );
    }

    #[test]
    fn mark_intro_seen_persists_true() {
        let dir = TempDir::new("config-intro");
        assert!(!load(dir.path()).expect("default config").intro_seen);
        mark_intro_seen(dir.path()).expect("mark intro seen");
        assert!(load(dir.path()).expect("reload config").intro_seen);
    }

    #[test]
    fn mark_intro_seen_refuses_malformed_config() {
        let dir = TempDir::new("config-intro-malformed");
        let path = dir.path().join(CONFIG_FILE_NAME);
        let malformed = "intro_seen = [\n";
        fs::write(&path, malformed).expect("write malformed config");
        assert!(mark_intro_seen(dir.path()).is_err());
        assert_eq!(fs::read_to_string(&path).expect("read config"), malformed);
    }

    #[test]
    fn set_microphone_persists_choice_and_preserves_intro_seen() {
        let dir = TempDir::new("config-mic");
        mark_intro_seen(dir.path()).expect("mark intro seen");
        set_microphone(dir.path(), Some("alsa:hw:1,0")).expect("set microphone");
        assert_eq!(
            load(dir.path()).expect("load config"),
            Config {
                intro_seen: true,
                microphone: Some("alsa:hw:1,0".to_owned()),
                ..Config::default()
            }
        );
        assert!(!dir.path().join(TEMP_FILE_NAME).exists());
    }

    #[test]
    fn set_microphone_none_clears_choice_and_preserves_intro_seen() {
        let dir = TempDir::new("config-mic-clear");
        save_atomic(
            dir.path(),
            &Config {
                intro_seen: true,
                microphone: Some("alsa:hw:0,0".to_owned()),
                ..Config::default()
            },
        )
        .expect("save initial config");
        set_microphone(dir.path(), None).expect("clear microphone");
        assert_eq!(
            load(dir.path()).expect("load config"),
            Config {
                intro_seen: true,
                microphone: None,
                ..Config::default()
            }
        );
    }

    #[test]
    fn set_microphone_refuses_malformed_config() {
        let dir = TempDir::new("config-mic-malformed");
        let path = dir.path().join(CONFIG_FILE_NAME);
        let malformed = "intro_seen = [\n";
        fs::write(&path, malformed).expect("write malformed config");
        assert!(set_microphone(dir.path(), Some("mic")).is_err());
        assert_eq!(fs::read_to_string(&path).expect("read config"), malformed);
    }

    #[test]
    fn set_paste_shortcut_persists_choice_and_preserves_other_keys() {
        let initial = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
            paste_shortcut: PasteShortcut::CtrlV,
            wayland_restore_token: Some("restore-token".to_owned()),
        };
        let dir = TempDir::new("config-shortcut");
        save_atomic(dir.path(), &initial).expect("save initial config");
        set_paste_shortcut(dir.path(), PasteShortcut::CtrlShiftV).expect("set paste shortcut");
        assert_eq!(
            load(dir.path()).expect("load config"),
            Config {
                paste_shortcut: PasteShortcut::CtrlShiftV,
                ..initial
            }
        );
        assert!(!dir.path().join(TEMP_FILE_NAME).exists());
    }

    #[test]
    fn set_paste_shortcut_refuses_malformed_config() {
        let dir = TempDir::new("config-shortcut-malformed");
        let path = dir.path().join(CONFIG_FILE_NAME);
        let malformed = "intro_seen = [\n";
        fs::write(&path, malformed).expect("write malformed config");
        assert!(set_paste_shortcut(dir.path(), PasteShortcut::CtrlShiftV).is_err());
        assert_eq!(fs::read_to_string(&path).expect("read config"), malformed);
    }

    #[test]
    fn set_wayland_restore_token_persists_and_preserves_other_keys() {
        let initial = Config {
            intro_seen: true,
            microphone: Some("alsa:hw:1,0".to_owned()),
            paste_shortcut: PasteShortcut::CtrlShiftV,
            wayland_restore_token: None,
        };
        let dir = TempDir::new("config-token");
        save_atomic(dir.path(), &initial).expect("save initial config");
        set_wayland_restore_token(dir.path(), Some("new-token")).expect("set restore token");
        assert_eq!(
            load(dir.path()).expect("load config"),
            Config {
                wayland_restore_token: Some("new-token".to_owned()),
                ..initial.clone()
            }
        );
        assert!(!dir.path().join(TEMP_FILE_NAME).exists());

        set_wayland_restore_token(dir.path(), None).expect("clear restore token");
        assert_eq!(load(dir.path()).expect("load config"), initial);
    }

    #[test]
    fn set_wayland_restore_token_refuses_malformed_config() {
        let dir = TempDir::new("config-token-malformed");
        let path = dir.path().join(CONFIG_FILE_NAME);
        let malformed = "intro_seen = [\n";
        fs::write(&path, malformed).expect("write malformed config");
        assert!(set_wayland_restore_token(dir.path(), Some("new-token")).is_err());
        assert_eq!(fs::read_to_string(&path).expect("read config"), malformed);
    }
}
