use std::fs::{self, OpenOptions};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use murlyka_core::model::{self, GIGAAM_V4_RNNT_640MS};
use murlyka_core::state::Config;

const BINARY: &str = env!("CARGO_BIN_EXE_murlyka");

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "murlyka-cli-{name}-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct IsolatedDirs {
    root: TempRoot,
    home: PathBuf,
    xdg_config_home: PathBuf,
    xdg_cache_home: PathBuf,
    app_data: PathBuf,
    local_app_data: PathBuf,
}

impl IsolatedDirs {
    fn new(name: &str) -> Self {
        let root = TempRoot::new(name);
        let home = root.path().join("home");
        let xdg_config_home = root.path().join("cfg");
        let xdg_cache_home = root.path().join("cache");
        let app_data = root.path().join("roaming");
        let local_app_data = root.path().join("local");
        Self {
            root,
            home,
            xdg_config_home,
            xdg_cache_home,
            app_data,
            local_app_data,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(BINARY);
        command
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.xdg_config_home)
            .env("XDG_CACHE_HOME", &self.xdg_cache_home)
            .env("APPDATA", &self.app_data)
            .env("LOCALAPPDATA", &self.local_app_data)
            .env_remove(model::BASE_URL_ENV);
        command
    }

    fn cache_dir(&self) -> PathBuf {
        if cfg!(windows) {
            self.local_app_data.join("murlyka").join("cache")
        } else if cfg!(target_os = "macos") {
            self.home.join("Library").join("Caches").join("murlyka")
        } else {
            self.xdg_cache_home.join("murlyka")
        }
    }

    fn config_dir(&self) -> PathBuf {
        if cfg!(windows) {
            self.app_data.join("murlyka")
        } else if cfg!(target_os = "macos") {
            self.home
                .join("Library")
                .join("Application Support")
                .join("murlyka")
        } else {
            self.xdg_config_home.join("murlyka")
        }
    }

    /// Creates the real model directory with sparse files of the expected sizes
    /// so boot sees a present model and never touches the network.
    fn create_model_dir(&self) -> PathBuf {
        let dir = model::model_dir(&self.cache_dir(), &GIGAAM_V4_RNNT_640MS);
        fs::create_dir_all(&dir).expect("create model directory");
        for file in GIGAAM_V4_RNNT_640MS.files {
            let path = dir.join(file.name);
            let handle = fs::File::create(&path).expect("create sparse model file");
            handle
                .set_len(file.size)
                .expect("set sparse model file size");
        }
        dir
    }

    fn config_path(&self) -> PathBuf {
        self.config_dir().join("config.toml")
    }

    fn write_config(&self, config: &Config) -> PathBuf {
        let dir = self.config_dir();
        fs::create_dir_all(&dir).expect("create config directory");
        let path = self.config_path();
        let text = config.to_toml().expect("serialize config");
        fs::write(&path, text).expect("write config file");
        path
    }
}

fn expected_version_line() -> String {
    format!("murlyka {}\n", env!("CARGO_PKG_VERSION"))
}

fn run_output(command: &mut Command) -> Output {
    command.output().expect("spawn murlyka binary")
}

/// Returns a localhost URL whose port nobody is listening on.
fn unreachable_base_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let addr = listener.local_addr().expect("ephemeral address");
    drop(listener);
    format!("http://{addr}")
}

#[test]
fn version_prints_version_without_touching_directories() {
    let dirs = IsolatedDirs::new("version");
    let output = run_output(dirs.command().arg("--version"));
    assert!(output.status.success(), "status: {}", output.status);
    assert_eq!(
        String::from_utf8(output.stdout).expect("stdout is utf-8"),
        expected_version_line()
    );
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);
    assert!(
        !dirs.root.path().exists(),
        "--version must not create directories"
    );
}

#[test]
fn boot_with_present_model_and_intro_seen_exits_silently() {
    let dirs = IsolatedDirs::new("boot-intro-seen");
    let model_dir = dirs.create_model_dir();
    let config_path = dirs.write_config(&Config {
        intro_seen: true,
        microphone: None,
    });
    let config_before = fs::read_to_string(&config_path).expect("read config before boot");

    // A present model must not make any network call, even with a broken override.
    let output = run_output(
        dirs.command()
            .env(model::BASE_URL_ENV, unreachable_base_url()),
    );
    assert!(output.status.success(), "status: {}", output.status);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);

    let cache_dir = dirs.cache_dir();
    assert!(
        cache_dir.is_dir(),
        "cache dir {} must exist",
        cache_dir.display()
    );
    assert!(
        cache_dir.join("murlyka.lock").is_file(),
        "lock file must exist after boot"
    );
    assert_eq!(
        fs::read_to_string(&config_path).expect("read config after boot"),
        config_before,
        "placeholder boot must not rewrite config"
    );
    assert!(
        !model_dir.join("streaming.json.part").exists(),
        "boot must not leave part files"
    );
}

#[test]
fn welcome_boot_does_not_write_intro_seen() {
    let dirs = IsolatedDirs::new("welcome");
    dirs.create_model_dir();

    let output = run_output(
        dirs.command()
            .env(model::BASE_URL_ENV, unreachable_base_url()),
    );
    assert!(output.status.success(), "status: {}", output.status);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);
    assert!(
        !dirs.config_path().exists(),
        "placeholder boot must not create or write config.toml"
    );
}

#[test]
fn second_launch_exits_silently_while_lock_is_held() {
    let dirs = IsolatedDirs::new("locked");
    let cache_dir = dirs.cache_dir();
    fs::create_dir_all(&cache_dir).expect("create cache dir");
    let lock_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(cache_dir.join("murlyka.lock"))
        .expect("open lock file");
    lock_file.try_lock().expect("hold instance lock");

    let output = run_output(&mut dirs.command());
    assert!(output.status.success(), "status: {}", output.status);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);

    let version = run_output(dirs.command().arg("--version"));
    assert!(version.status.success(), "status: {}", version.status);
    assert_eq!(
        String::from_utf8(version.stdout).expect("stdout is utf-8"),
        expected_version_line()
    );

    drop(lock_file);
}

#[test]
fn failed_download_exits_non_zero() {
    let dirs = IsolatedDirs::new("download-failure");
    let output = run_output(
        dirs.command()
            .env(model::BASE_URL_ENV, unreachable_base_url()),
    );
    assert!(!output.status.success(), "status: {}", output.status);
    assert_eq!(output.status.code(), Some(1), "status: {}", output.status);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("murlyka:"), "stderr: {stderr}");
    assert!(
        !dirs.config_path().exists(),
        "failed download must not create config"
    );
    let model_dir = model::model_dir(&dirs.cache_dir(), &GIGAAM_V4_RNNT_640MS);
    assert!(!model::is_present(&model_dir, &GIGAAM_V4_RNNT_640MS));
}

#[test]
fn malformed_config_exits_non_zero_without_overwriting() {
    let dirs = IsolatedDirs::new("malformed-config");
    let config_dir = dirs.config_dir();
    fs::create_dir_all(&config_dir).expect("create config dir");
    let config_path = dirs.config_path();
    let malformed = "intro_seen = [\n";
    fs::write(&config_path, malformed).expect("write malformed config");

    let output = run_output(
        dirs.command()
            .env(model::BASE_URL_ENV, unreachable_base_url()),
    );
    assert!(!output.status.success(), "status: {}", output.status);
    assert_eq!(output.status.code(), Some(1), "status: {}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("config"), "stderr: {stderr}");
    assert_eq!(
        fs::read_to_string(&config_path).expect("read config"),
        malformed,
        "malformed config must stay untouched"
    );
}
