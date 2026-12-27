# Design

## Context

See `proposal.md` — Why. Archived `app-skeleton` provides `murlyka-core::paths` (`Paths::{config_dir, cache_dir, lock_file}`), `murlyka-core::lifecycle` (`startup_state(has_model, intro_seen)`, `Event::DownloadFinished { intro_seen }`) and the `murlyka` binary with `--version`, single-instance lock and a placeholder boot. Archived `spike-stack` fixed the model: HF `ai-babai/gigaam-v4-onnx`, revision `b383b237364db47ff2e0682cde51be5396c97b7b`, subdirectory `rnnt-streaming-640ms`, 13 files, 259,064,265 bytes; SHA256 values below were verified against the HF tree API oids on 2026-12-27. Public HF downloads were slow from the dev host; a mirror served fast, so the source base URL needs a test/mirror override.

## Goals / Non-Goals

**Goals:**
- Compile-time pinned model manifest, presence check and URL building in `murlyka-core::model`.
- Pure `Config` TOML schema in `murlyka-core::state`; file I/O (load, atomic save) in the app crate.
- Downloader with cumulative progress, per-file `.part`, SHA256 verification and clean failure/retry.
- Boot wiring: model presence + `intro_seen` choose the lifecycle state; missing model triggers the download (stderr progress placeholder until the GPUI window).

**Non-Goals:**
- GPUI window, progress rendering, welcome screen rendering, "Попробовать" button — `record-window`.
- ASR inference, audio, draft editor, insert.
- Resumable downloads (range requests) — retry restarts from zero; deferred.
- Microphone/theme config fields — added by later changes.
- Any UI settings screen.

## Model manifest (pinned)

Base URL: `https://huggingface.co/ai-babai/gigaam-v4-onnx/resolve/b383b237364db47ff2e0682cde51be5396c97b7b/rnnt-streaming-640ms` (override with `MURLYKA_MODEL_BASE_URL`). Model version directory: `gigaam-v4-rnnt-streaming-640ms-b383b237`.

| file | size | sha256 |
|---|---|---|
| `streaming.json` | 6203 | `f2f4f3013a96a30064a6d784ef9dff72769c578f6818565c090c3f712ba96204` |
| `tokens.e2e.txt` | 9982 | `4af4f59269ff664ea6a55838b12fa0cb5e07bd5e019202b4d38b3fbc9275e923` |
| `tokens.raw.txt` | 10789 | `531ead751cc5929eb9dc5876de762c6a428139218ccd13f6eb8e2cc5be362a5e` |
| `v4_rnnt_640ms.streaming.json` | 6203 | `f2f4f3013a96a30064a6d784ef9dff72769c578f6818565c090c3f712ba96204` |
| `v4_rnnt_640ms.yaml` | 1803 | `a53cfea81f2ea74975e60dee9b1431107e1d78611d5355e69618014997b40cb6` |
| `v4_rnnt_640ms_e2e_decoder.onnx` | 4599971 | `9d670e5d65660991c9b4bc634ebbbb1833b7ae2e591bcdf02b64087742fc9012` |
| `v4_rnnt_640ms_e2e_joint.onnx` | 2712939 | `2562c6928dddd340910e8fec75094417d7cbadea7dcea7d4df99892397a19cff` |
| `v4_rnnt_640ms_e2e_tokenizer.model` | 14686 | `f547bcb38e071694ef1ddb25d9d40c86b4ab88cd0b16ab9fd52f27dd52c48e39` |
| `v4_rnnt_640ms_raw_decoder.onnx` | 4599971 | `685a5f1e96cd53046f23c2f50352585e812666256f0fd60718fa445701f32b88` |
| `v4_rnnt_640ms_raw_joint.onnx` | 2712939 | `81d2a57352fcdfb55a02e31b92c71814204d35a2897aabab227a7e46f8dc8eba` |
| `v4_rnnt_640ms_raw_tokenizer.model` | 15374 | `dcbe2598d1b374065091832970593a06065d498a43fbb1787de73e180d0556bc` |
| `v4_rnnt_640ms_stream_frontend.onnx` | 3228803 | `ace0f495c4f57cf8c09e1c961e7b811693b26066627bd7e2dddb46548fe2a570` |
| `v4_rnnt_640ms_stream_step.int8.onnx` | 241144602 | `c0eb2185b884ceaef5f0ab79d01f6032591577f1aabbf04b85e7e157436ed69c` |

## Decisions

- **Manifest as Rust constants** in `murlyka-core::model` (`ModelFile { name, size, sha256: &'static str }`, `ModelSpec { id, revision, files: &'static [ModelFile] }`), exposed as `GIGAAM_V4_RNNT_640MS`; helpers `total_bytes()`, `version_dir_name()` (`<id>-<short revision>`), `file_url(base_url, file)`. No JSON asset at runtime; sizes/hashes are compile-time constants. Alternative: manifest file in the repo — rejected, extra runtime parse failure mode.
- **Presence vs verification split:** `is_present(model_dir)` checks all files exist with exact sizes (fast startup check); `verify_file(path, expected)` computes SHA256 during/after download. Startup does not re-hash 259 MB.
- **Config split:** `murlyka-core::state::Config { intro_seen: bool }` (`serde` derive, `#[serde(default)]`, `from_toml`/`to_toml`, `ConfigError`); `murlyka` app module `config` does file I/O: `load(path)` → missing = default, parse error = error (file untouched); `save_atomic(path, &Config)` writes `config.toml.tmp` in the same directory, `sync_all`, renames over the target. No secrets in the file.
- **Downloader in app (`model_store`):** `ensure_model(spec, model_dir, base_url, on_progress) -> anyhow::Result<()>`. Iterates manifest files: if the final file exists with expected size and SHA256, skip; otherwise delete stray `.part`, download to `<name>.part` via `ureq` (streaming body read in chunks), check bytes written equals `size`, compute SHA256, on mismatch delete `.part` and fail; on success rename `.part` → final. Cumulative progress callback `(downloaded_bytes, total_bytes)` after each chunk. No global timeout (the 241 MB file may take long); set connect/read-inactivity timeouts so dead connections fail. `ureq` 3.6.1 default features (`rustls`, `gzip`), blocking call in the session thread; `http://127.0.0.1` allowed only for the override/tests.
- **Retry semantics:** each `ensure_model` call removes stray `.part` files for all manifest files before starting; already-correct final files are reused; failures leave the model not present. Binary exit code 1 on download failure; UI retry will call `ensure_model` again later.
- **Error handling:** app functions return `anyhow::Result` with context (`file name`, URL without query, OS error); checksum mismatch error names the file; no `unwrap`/`expect` in production code.
- **Binary placeholder boot:** after the instance lock: load config (error → print and exit 1), `has_model = is_present(...)`, `state = startup_state(has_model, config.intro_seen)`; `Download` → `ensure_model` with throttled stderr progress lines `downloaded MB / total MB (N%)`, exit 0 on success / 1 on failure; `Welcome` and `Record(Preparing)` → exit 0 as before. The placeholder never writes `intro_seen`; `record-window` sets it when the user leaves `welcome`.
- **Intro flag write path:** `Config { intro_seen: true }` + `save_atomic` is provided and tested here; wiring it to "Попробовать" happens in `record-window`. `startup_state(true, false)` already routes to `Welcome`.
- **Tests:** core unit tests cover manifest invariants (13 files, total, 64-hex SHA256, unique names, revision in URL), presence rules (missing/size mismatch/complete using `File::set_len` sparse files), config TOML roundtrip/defaults/malformed. App unit tests use a small fake `ModelSpec` with a local `std::net::TcpListener` HTTP/1.1 server (bytes served from memory) to verify progress monotonicity, checksum failure cleanup, skip of correct files, retry after failure, `.part` removal; config atomic write test in a temp dir. `tests/cli.rs` gets a helper that creates the real model directory with sparse files of the expected sizes (so boot does not hit the network), plus the existing `--version`/lock tests.
- **CI:** new crates add transitive dependencies; `deny.toml` license allow-list may need entries (e.g. `OpenSSL`, `BSL-1.0`/`Unicode-3.0` variants used by aws-lc/rustls) — adjust only what cargo-deny reports. No new system packages expected; if `aws-lc-sys` needs cmake/nasm, GitHub runners already provide them.

## Risks / Trade-offs

- [aws-lc-rs in ureq's default rustls feature needs CMake/NASM on Windows/macOS] → Verified by the PR CI matrix; if a runner fails, switch `ureq` to `native-tls` features instead.
- [Public Hugging Face was slow/throttled from the dev host] → `MURLYKA_MODEL_BASE_URL` override for mirrors and tests; the default stays the public pinned HF URL.
- [No resume: a failure at 200 MB re-downloads everything] → Accepted for v1; retry semantics are simple and deterministic; resumable range downloads deferred.
- [Presence checks sizes only, so a same-size corruption after download is not detected at boot] → SHA256 verified at download time; re-verification on launch deferred (cost 259 MB hash per start).
- [Placeholder prints progress to stderr] → Temporary until `record-window`; no spec promise for CLI output.

## Open Questions

None that change this change's scope. Deferred: resumable downloads, full re-verify at boot, mirror configuration in user config, `config.toml` schema for microphone/theme (later changes).
