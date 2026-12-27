//! Per-OS config, cache and lock locations resolved from injected environment values.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use thiserror::Error;

const APP_DIR_NAME: &str = "murlyka";
const LOCK_FILE_NAME: &str = "murlyka.lock";

/// Operating-system family that determines the directory layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux and other Unix systems following the XDG base directory spec.
    Linux,
    /// macOS with `Library/Application Support` and `Library/Caches`.
    MacOs,
    /// Windows with `%APPDATA%` and `%LOCALAPPDATA%`.
    Windows,
}

impl Platform {
    /// Returns the platform the binary was compiled for.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// Snapshot of the environment variables used for path resolution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    home: Option<OsString>,
    xdg_config_home: Option<OsString>,
    xdg_cache_home: Option<OsString>,
    app_data: Option<OsString>,
    local_app_data: Option<OsString>,
}

impl Env {
    /// Captures the relevant variables through `lookup`, e.g. `std::env::var_os`.
    ///
    /// Empty values are treated as unset, as the XDG spec requires.
    pub fn from_lookup(mut lookup: impl FnMut(&str) -> Option<OsString>) -> Self {
        Self {
            home: non_empty(lookup("HOME")),
            xdg_config_home: non_empty(lookup("XDG_CONFIG_HOME")),
            xdg_cache_home: non_empty(lookup("XDG_CACHE_HOME")),
            app_data: non_empty(lookup("APPDATA")),
            local_app_data: non_empty(lookup("LOCALAPPDATA")),
        }
    }
}

/// Where `murlyka` keeps its files on a given platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    config_dir: PathBuf,
    cache_dir: PathBuf,
    lock_file: PathBuf,
}

impl Paths {
    /// Resolves the directories for `platform` from an environment snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`PathsError::MissingEnv`] when a variable needed for the
    /// selected platform is missing or empty.
    pub fn resolve(platform: Platform, env: &Env) -> Result<Self, PathsError> {
        let (config_dir, cache_dir) = match platform {
            Platform::Linux => linux_dirs(env)?,
            Platform::MacOs => macos_dirs(env)?,
            Platform::Windows => windows_dirs(env)?,
        };
        let lock_file = cache_dir.join(LOCK_FILE_NAME);
        Ok(Self {
            config_dir,
            cache_dir,
            lock_file,
        })
    }

    /// Directory for configuration files.
    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Directory for the model cache and other regenerable data.
    #[must_use]
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Lock file held by the running instance.
    #[must_use]
    pub fn lock_file(&self) -> &Path {
        &self.lock_file
    }
}

/// Failure to resolve a directory from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PathsError {
    /// A required environment variable is missing or empty.
    #[error("{0} is not set")]
    MissingEnv(&'static str),
}

fn non_empty(value: Option<OsString>) -> Option<OsString> {
    value.filter(|value| !value.is_empty())
}

fn require_env<'a>(value: Option<&'a OsStr>, name: &'static str) -> Result<&'a Path, PathsError> {
    value.map(Path::new).ok_or(PathsError::MissingEnv(name))
}

fn linux_dirs(env: &Env) -> Result<(PathBuf, PathBuf), PathsError> {
    let config = match &env.xdg_config_home {
        Some(dir) => Path::new(dir).join(APP_DIR_NAME),
        None => require_env(env.home.as_deref(), "HOME")?
            .join(".config")
            .join(APP_DIR_NAME),
    };
    let cache = match &env.xdg_cache_home {
        Some(dir) => Path::new(dir).join(APP_DIR_NAME),
        None => require_env(env.home.as_deref(), "HOME")?
            .join(".cache")
            .join(APP_DIR_NAME),
    };
    Ok((config, cache))
}

fn macos_dirs(env: &Env) -> Result<(PathBuf, PathBuf), PathsError> {
    let home = require_env(env.home.as_deref(), "HOME")?;
    let config = home
        .join("Library")
        .join("Application Support")
        .join(APP_DIR_NAME);
    let cache = home.join("Library").join("Caches").join(APP_DIR_NAME);
    Ok((config, cache))
}

fn windows_dirs(env: &Env) -> Result<(PathBuf, PathBuf), PathsError> {
    let config = require_env(env.app_data.as_deref(), "APPDATA")?.join(APP_DIR_NAME);
    let cache = require_env(env.local_app_data.as_deref(), "LOCALAPPDATA")?
        .join(APP_DIR_NAME)
        .join("cache");
    Ok((config, cache))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Env {
        Env::from_lookup(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    #[test]
    fn linux_defaults_use_home_dot_dirs() {
        let paths = Paths::resolve(Platform::Linux, &env(&[("HOME", "/home/me")]))
            .expect("resolve linux defaults");
        assert_eq!(paths.config_dir(), Path::new("/home/me/.config/murlyka"));
        assert_eq!(paths.cache_dir(), Path::new("/home/me/.cache/murlyka"));
        assert_eq!(
            paths.lock_file(),
            Path::new("/home/me/.cache/murlyka/murlyka.lock")
        );
    }

    #[test]
    fn linux_honours_xdg_overrides_without_home() {
        let paths = Paths::resolve(
            Platform::Linux,
            &env(&[
                ("XDG_CONFIG_HOME", "/etc/xdg-murlyka"),
                ("XDG_CACHE_HOME", "/var/cache-murlyka"),
            ]),
        )
        .expect("resolve linux xdg overrides");
        assert_eq!(paths.config_dir(), Path::new("/etc/xdg-murlyka/murlyka"));
        assert_eq!(paths.cache_dir(), Path::new("/var/cache-murlyka/murlyka"));
        assert_eq!(
            paths.lock_file(),
            Path::new("/var/cache-murlyka/murlyka/murlyka.lock")
        );
    }

    #[test]
    fn linux_mixes_override_and_home_default() {
        let paths = Paths::resolve(
            Platform::Linux,
            &env(&[("HOME", "/home/me"), ("XDG_CACHE_HOME", "/cache")]),
        )
        .expect("resolve mixed linux dirs");
        assert_eq!(paths.config_dir(), Path::new("/home/me/.config/murlyka"));
        assert_eq!(paths.cache_dir(), Path::new("/cache/murlyka"));
        assert_eq!(paths.lock_file(), Path::new("/cache/murlyka/murlyka.lock"));
    }

    #[test]
    fn linux_requires_home_when_xdg_is_missing() {
        let err = Paths::resolve(Platform::Linux, &env(&[])).expect_err("missing HOME must fail");
        assert_eq!(err, PathsError::MissingEnv("HOME"));
    }

    #[test]
    fn empty_values_are_treated_as_unset() {
        let with_empty_xdg = env(&[
            ("HOME", "/home/me"),
            ("XDG_CONFIG_HOME", ""),
            ("XDG_CACHE_HOME", ""),
        ]);
        let paths = Paths::resolve(Platform::Linux, &with_empty_xdg).expect("resolve linux dirs");
        assert_eq!(paths.config_dir(), Path::new("/home/me/.config/murlyka"));
        assert_eq!(paths.cache_dir(), Path::new("/home/me/.cache/murlyka"));

        let with_empty_home = env(&[
            ("HOME", ""),
            ("XDG_CONFIG_HOME", "/cfg"),
            ("XDG_CACHE_HOME", "/cache"),
        ]);
        let paths = Paths::resolve(Platform::Linux, &with_empty_home).expect("empty HOME is unset");
        assert_eq!(paths.config_dir(), Path::new("/cfg/murlyka"));
        assert_eq!(paths.cache_dir(), Path::new("/cache/murlyka"));
    }

    #[test]
    fn macos_uses_library_dirs() {
        let paths = Paths::resolve(
            Platform::MacOs,
            &env(&[
                ("HOME", "/Users/me"),
                ("XDG_CONFIG_HOME", "/xdg/ignored"),
                ("XDG_CACHE_HOME", "/xdg/ignored"),
            ]),
        )
        .expect("resolve macos dirs");
        assert_eq!(
            paths.config_dir(),
            Path::new("/Users/me/Library/Application Support/murlyka")
        );
        assert_eq!(
            paths.cache_dir(),
            Path::new("/Users/me/Library/Caches/murlyka")
        );
        assert_eq!(
            paths.lock_file(),
            Path::new("/Users/me/Library/Caches/murlyka/murlyka.lock")
        );
    }

    #[test]
    fn macos_requires_home() {
        let err = Paths::resolve(Platform::MacOs, &env(&[])).expect_err("missing HOME must fail");
        assert_eq!(err, PathsError::MissingEnv("HOME"));
    }

    #[test]
    fn windows_uses_appdata_and_localappdata() {
        let app_data = PathBuf::from(r"C:\Users\me\AppData\Roaming");
        let local_app_data = PathBuf::from(r"C:\Users\me\AppData\Local");
        let paths = Paths::resolve(
            Platform::Windows,
            &env(&[
                ("APPDATA", r"C:\Users\me\AppData\Roaming"),
                ("LOCALAPPDATA", r"C:\Users\me\AppData\Local"),
            ]),
        )
        .expect("resolve windows dirs");
        assert_eq!(paths.config_dir(), app_data.join("murlyka"));
        assert_eq!(
            paths.cache_dir(),
            local_app_data.join("murlyka").join("cache")
        );
        assert_eq!(
            paths.lock_file(),
            local_app_data
                .join("murlyka")
                .join("cache")
                .join("murlyka.lock")
        );
    }

    #[test]
    fn windows_requires_appdata_and_localappdata() {
        let missing_app_data = env(&[("LOCALAPPDATA", r"C:\Users\me\AppData\Local")]);
        let err = Paths::resolve(Platform::Windows, &missing_app_data)
            .expect_err("missing APPDATA must fail");
        assert_eq!(err, PathsError::MissingEnv("APPDATA"));

        let missing_local_app_data = env(&[("APPDATA", r"C:\Users\me\AppData\Roaming")]);
        let err = Paths::resolve(Platform::Windows, &missing_local_app_data)
            .expect_err("missing LOCALAPPDATA must fail");
        assert_eq!(err, PathsError::MissingEnv("LOCALAPPDATA"));
    }
}
