mod assets;
mod audio;
mod cat_face;
mod config;
mod engine;
mod focus;
mod insert;
mod instance;
mod model_store;
mod session;
#[cfg(feature = "sherpa")]
mod sherpa;
#[cfg(test)]
mod test_support;
mod theme;
mod wayland;
mod window;

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;
use murlyka_core::lifecycle::startup_state;
use murlyka_core::model;
use murlyka_core::paths::{Env, Paths, Platform};

use crate::instance::{InstanceError, InstanceLock};
use crate::window::WindowSetup;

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

    let config = config::load(paths.config_dir())?;
    let spec = &model::GIGAAM_V4_RNNT_640MS;
    let model_dir = model::model_dir(paths.cache_dir(), spec);
    let has_model = model::is_present(&model_dir, spec);
    let state = startup_state(has_model, config.intro_seen);

    window::run(WindowSetup {
        state,
        config,
        config_dir: paths.config_dir().to_path_buf(),
        model_dir,
        base_url: model_base_url(),
    })
}

fn model_base_url() -> String {
    let override_url = std::env::var(model::BASE_URL_ENV).ok();
    match override_url.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.trim_end_matches('/').to_owned(),
        _ => model::DEFAULT_BASE_URL.to_owned(),
    }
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
