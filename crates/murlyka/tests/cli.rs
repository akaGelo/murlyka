use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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
            .env("LOCALAPPDATA", &self.local_app_data);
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
}

fn expected_version_line() -> String {
    format!("murlyka {}\n", env!("CARGO_PKG_VERSION"))
}

fn run_output(command: &mut Command) -> Output {
    command.output().expect("spawn murlyka binary")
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
fn boot_creates_cache_dir_and_lock_file() {
    let dirs = IsolatedDirs::new("boot");
    let output = run_output(&mut dirs.command());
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
