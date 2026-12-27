mod instance;

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;
use murlyka_core::lifecycle::startup_state;
use murlyka_core::paths::{Env, Paths, Platform};

use crate::instance::{InstanceError, InstanceLock};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("murlyka: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    if is_version_request() {
        println!("murlyka {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let paths = resolve_paths()?;
    std::fs::create_dir_all(paths.cache_dir())
        .with_context(|| format!("creating cache directory {}", paths.cache_dir().display()))?;
    let Some(_lock) = acquire_lock(paths.lock_file())? else {
        return Ok(());
    };

    // Placeholder boot: record-window replaces this with the real session loop.
    let _state = startup_state(false, false);
    Ok(())
}

fn is_version_request() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
}

fn resolve_paths() -> anyhow::Result<Paths> {
    let env = Env::from_lookup(|key| std::env::var_os(key));
    Paths::resolve(Platform::current(), &env).context("resolving murlyka directories")
}

fn acquire_lock(lock_file: &Path) -> anyhow::Result<Option<InstanceLock>> {
    match InstanceLock::acquire(lock_file) {
        Ok(lock) => Ok(Some(lock)),
        Err(InstanceError::AlreadyRunning) => Ok(None),
        Err(error) => Err(error.into()),
    }
}
