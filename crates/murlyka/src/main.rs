#[cfg_attr(
    not(test),
    expect(dead_code, reason = "microphone capture is wired in record-window")
)]
mod audio;
mod config;
mod instance;
mod model_store;
#[cfg(feature = "sherpa")]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "streaming recognition is wired in record-window")
)]
mod sherpa;
#[cfg(test)]
mod test_support;

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;
use murlyka_core::lifecycle::{AppState, startup_state};
use murlyka_core::model::{self, ModelSpec};
use murlyka_core::paths::{Env, Paths, Platform};

use crate::instance::{InstanceError, InstanceLock};

/// Bytes in one decimal megabyte, used for progress display.
const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;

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

    // Placeholder boot: record-window replaces this with the real session loop.
    match startup_state(has_model, config.intro_seen) {
        AppState::Download { .. } => download_model(spec, &model_dir),
        AppState::Welcome | AppState::Record(_) => Ok(()),
        other => anyhow::bail!("unexpected startup state {other:?}"),
    }
}

fn download_model(spec: &ModelSpec, model_dir: &Path) -> anyhow::Result<()> {
    let base_url = model_base_url();
    let mut last_percent = None;
    model_store::ensure_model(spec, model_dir, &base_url, |downloaded, total| {
        let percent = percent(downloaded, total);
        if last_percent != Some(percent) {
            eprintln!(
                "murlyka: {:.1} MB / {:.1} MB ({percent}%)",
                megabytes(downloaded),
                megabytes(total)
            );
            last_percent = Some(percent);
        }
    })
    .context("downloading the speech model")
}

fn model_base_url() -> String {
    let override_url = std::env::var(model::BASE_URL_ENV).ok();
    match override_url.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.trim_end_matches('/').to_owned(),
        _ => model::DEFAULT_BASE_URL.to_owned(),
    }
}

fn percent(downloaded: u64, total: u64) -> u64 {
    downloaded
        .saturating_mul(100)
        .checked_div(total)
        .unwrap_or(0)
}

fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MEGABYTE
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
