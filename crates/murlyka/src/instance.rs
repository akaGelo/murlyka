//! Per-user single-instance guard built on a file lock.

use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// Failure to acquire the instance lock.
#[derive(Debug)]
pub enum InstanceError {
    /// Another process already holds the lock.
    AlreadyRunning,
    /// The lock file could not be opened or locked.
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for InstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => f.write_str("another instance is already running"),
            Self::Io { path, source } => {
                write!(
                    f,
                    "cannot acquire instance lock at {}: {source}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for InstanceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::AlreadyRunning => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Exclusive lock held for the lifetime of the guard.
#[derive(Debug)]
pub struct InstanceLock {
    // Keeping the file open keeps the OS lock; closing it releases the lock.
    _file: File,
}

impl InstanceLock {
    /// Acquires an exclusive lock on `path`, creating the file if missing.
    ///
    /// The file is never removed, so a releasing and a starting process cannot
    /// race on the lock file name.
    ///
    /// # Errors
    ///
    /// Returns [`InstanceError::AlreadyRunning`] when another process holds the
    /// lock, or [`InstanceError::Io`] when the file cannot be opened or locked.
    pub fn acquire(path: &Path) -> Result<Self, InstanceError> {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(|source| io_error(path, source))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(InstanceError::AlreadyRunning),
            Err(TryLockError::Error(source)) => Err(io_error(path, source)),
        }
    }
}

fn io_error(path: &Path, source: io::Error) -> InstanceError {
    InstanceError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos());
            let dir = std::env::temp_dir().join(format!(
                "murlyka-instance-{name}-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn lock_path(&self) -> PathBuf {
            self.0.join("murlyka.lock")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn first_acquire_succeeds() {
        let dir = TempDir::new("first");
        let lock = InstanceLock::acquire(&dir.lock_path());
        assert!(lock.is_ok(), "first acquire: {lock:?}");
    }

    #[test]
    fn second_acquire_reports_already_running() {
        let dir = TempDir::new("second");
        let path = dir.lock_path();
        let _first = InstanceLock::acquire(&path).expect("first acquire");
        let second = InstanceLock::acquire(&path);
        assert!(
            matches!(second, Err(InstanceError::AlreadyRunning)),
            "second acquire: {second:?}"
        );
    }

    #[test]
    fn acquire_succeeds_again_after_drop() {
        let dir = TempDir::new("reacquire");
        let path = dir.lock_path();
        let first = InstanceLock::acquire(&path).expect("first acquire");
        drop(first);
        let second = InstanceLock::acquire(&path);
        assert!(second.is_ok(), "reacquire after drop: {second:?}");
    }

    #[test]
    fn missing_parent_directory_is_an_io_error() {
        let dir = TempDir::new("missing");
        let path = dir.0.join("nested").join("murlyka.lock");
        let result = InstanceLock::acquire(&path);
        assert!(
            matches!(result, Err(InstanceError::Io { .. })),
            "result: {result:?}"
        );
    }
}
