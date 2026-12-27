//! Downloading and verifying the model package into the OS cache.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, bail};
use murlyka_core::model::{self, ModelFile, ModelSpec};
use sha2::{Digest, Sha256};
use ureq::Agent;

/// Size of the buffer used to stream downloads and hash files.
const BUFFER_SIZE: usize = 64 * 1024;

/// Timeout for connection setup, including TLS and proxy negotiation.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum silence on an established connection before the transfer fails.
const READ_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30);

/// Downloads every missing or invalid file of `spec` into `model_dir`.
///
/// Files that already match their expected size and SHA256 are kept. Stray
/// `.part` files are removed first, downloads go to `<name>.part` and are
/// renamed into place only after the size and SHA256 match. `on_progress` is
/// called with cumulative downloaded bytes and the package total; bytes of
/// reused files count as downloaded.
///
/// # Errors
///
/// Returns an error with the failing file or URL when a request, write, size
/// check or checksum check fails. The model is not present after a failure.
pub fn ensure_model(
    spec: &ModelSpec,
    model_dir: &Path,
    base_url: &str,
    mut on_progress: impl FnMut(u64, u64),
) -> anyhow::Result<()> {
    fs::create_dir_all(model_dir)
        .with_context(|| format!("creating model directory {}", model_dir.display()))?;
    remove_part_files(model_dir, spec)?;

    let total = spec.total_bytes();
    let agent = build_agent();
    let mut downloaded = 0u64;

    for file in spec.files {
        let final_path = model_dir.join(file.name);
        if has_valid_content(&final_path, file)? {
            downloaded += file.size;
            on_progress(downloaded, total);
            continue;
        }
        remove_if_exists(&final_path)?;

        let url = model::file_url(base_url, file);
        let part_path = model_dir.join(part_file_name(file));
        let mut part_guard = TempFileGuard::new(&part_path);
        download_to_part(
            &agent,
            &url,
            file,
            &part_path,
            &mut downloaded,
            total,
            &mut on_progress,
        )?;
        verify_file(&part_path, file.sha256)
            .with_context(|| format!("verifying downloaded {}", file.name))?;
        fs::rename(&part_path, &final_path).with_context(|| {
            format!("moving {} to {}", part_path.display(), final_path.display())
        })?;
        part_guard.disarm();
    }
    Ok(())
}

fn build_agent() -> Agent {
    let config = Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(READ_INACTIVITY_TIMEOUT))
        .timeout_per_read(Some(READ_INACTIVITY_TIMEOUT))
        .build();
    Agent::new_with_config(config)
}

fn download_to_part(
    agent: &Agent,
    url: &str,
    file: &ModelFile,
    part_path: &Path,
    downloaded: &mut u64,
    total: u64,
    on_progress: &mut impl FnMut(u64, u64),
) -> anyhow::Result<()> {
    let shown_url = url.split_once('?').map_or(url, |(base, _)| base);
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("requesting {shown_url}"))?;
    let status = response.status();
    if !status.is_success() {
        bail!("requesting {shown_url} failed with HTTP {status}");
    }

    let mut reader = response.body_mut().as_reader();
    let mut part_file =
        File::create(part_path).with_context(|| format!("creating {}", part_path.display()))?;
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut written = 0u64;

    loop {
        let read = reader
            .read(&mut buffer)
            .with_context(|| format!("downloading {shown_url}"))?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > file.size {
            bail!(
                "{} is larger than the expected {} bytes",
                file.name,
                file.size
            );
        }
        part_file
            .write_all(&buffer[..read])
            .with_context(|| format!("writing {}", part_path.display()))?;
        *downloaded += read as u64;
        on_progress(*downloaded, total);
    }

    if written != file.size {
        bail!("{} has {written} bytes, expected {}", file.name, file.size);
    }
    Ok(())
}

fn has_valid_content(path: &Path, file: &ModelFile) -> anyhow::Result<bool> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("inspecting {}", path.display()));
        }
    };
    if !metadata.is_file() || metadata.len() != file.size {
        return Ok(false);
    }
    Ok(sha256_file(path)? == file.sha256)
}

/// Checks that `path` has `expected_sha256` as its lowercase hex digest.
fn verify_file(path: &Path, expected_sha256: &str) -> anyhow::Result<()> {
    let actual = sha256_file(path)?;
    if actual != expected_sha256 {
        bail!(
            "checksum mismatch for {}: expected {expected_sha256}, got {actual}",
            path.display()
        );
    }
    Ok(())
}

fn sha256_file(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; BUFFER_SIZE];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("reading {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_digest(&hasher.finalize()))
}

fn hex_digest(digest: &[u8]) -> String {
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        // Writing to a String cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn remove_part_files(model_dir: &Path, spec: &ModelSpec) -> anyhow::Result<()> {
    for file in spec.files {
        remove_if_exists(&model_dir.join(part_file_name(file)))?;
    }
    Ok(())
}

fn remove_if_exists(path: &Path) -> anyhow::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("removing {}", path.display())),
    }
}

fn part_file_name(file: &ModelFile) -> String {
    format!("{}.part", file.name)
}

/// Removes a `.part` file unless disarmed after a successful rename.
struct TempFileGuard<'a> {
    path: &'a Path,
    armed: bool,
}

impl<'a> TempFileGuard<'a> {
    fn new(path: &'a Path) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFileGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use crate::test_support::TempDir;

    const HELLO: &[u8] = b"hello";
    const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    const ABC: &[u8] = b"abc";
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    static FAKE_FILES: [ModelFile; 2] = [
        ModelFile {
            name: "hello.bin",
            size: 5,
            sha256: HELLO_SHA256,
        },
        ModelFile {
            name: "abc.bin",
            size: 3,
            sha256: ABC_SHA256,
        },
    ];

    static FAKE_SPEC: ModelSpec = ModelSpec {
        id: "fake-model",
        revision: "0123456789abcdef",
        files: &FAKE_FILES,
    };

    const LARGE_LEN: usize = 100_000;
    const LARGE_SHA256: &str = "d69e68988157833272305aaf21f453c800346e8a3640db6578e260215542e5d4";

    static LARGE_FILES: [ModelFile; 1] = [ModelFile {
        name: "large.bin",
        size: LARGE_LEN as u64,
        sha256: LARGE_SHA256,
    }];

    static LARGE_SPEC: ModelSpec = ModelSpec {
        id: "large-model",
        revision: "0123456789abcdef",
        files: &LARGE_FILES,
    };

    type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

    struct TestServer {
        addr: SocketAddr,
        routes: Routes,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn start(routes: &[(&str, &[u8])]) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
            listener
                .set_nonblocking(true)
                .expect("set test server nonblocking");
            let addr = listener.local_addr().expect("test server address");
            let routes: Routes = Arc::new(Mutex::new(
                routes
                    .iter()
                    .map(|(path, body)| ((*path).to_owned(), body.to_vec()))
                    .collect(),
            ));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let server_routes = Arc::clone(&routes);
            let server_requests = Arc::clone(&requests);
            let server_stop = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                while !server_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            handle_connection(stream, &server_routes, &server_requests);
                        }
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                routes,
                requests,
                stop,
                handle: Some(handle),
            }
        }

        fn base_url(&self) -> String {
            format!("http://{}", self.addr)
        }

        fn set(&self, path: &str, body: &[u8]) {
            self.routes
                .lock()
                .expect("lock routes")
                .insert(path.to_owned(), body.to_vec());
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().expect("lock requests").clone()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn handle_connection(mut stream: TcpStream, routes: &Routes, requests: &Mutex<Vec<String>>) {
        // Accepted sockets can inherit the listener's non-blocking mode on some
        // platforms; force blocking mode before reading the request.
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let request_line = {
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                return;
            }
            let mut header = String::new();
            loop {
                header.clear();
                match reader.read_line(&mut header) {
                    Ok(0) => break,
                    Ok(_) if header == "\r\n" || header == "\n" => break,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
            line
        };
        let Some(path) = request_line.split_whitespace().nth(1) else {
            return;
        };
        requests
            .lock()
            .expect("lock requests")
            .push(path.to_owned());
        let body = routes.lock().expect("lock routes").get(path).cloned();
        let response = match body {
            Some(body) => {
                let mut response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .into_bytes();
                response.extend_from_slice(&body);
                response
            }
            None => {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            }
        };
        let _ = stream.write_all(&response);
        let _ = stream.flush();
        let _ = stream.shutdown(std::net::Shutdown::Write);
        // Wait for the client to close its side so Windows does not reset the
        // connection while the response is still being read.
        let mut drain = [0u8; 64];
        while stream.read(&mut drain).is_ok_and(|read| read > 0) {}
    }

    fn model_dir(dir: &TempDir) -> PathBuf {
        dir.path().join("model")
    }

    #[test]
    fn downloads_missing_files_with_monotonic_progress() {
        let dir = TempDir::new("store-ok");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        let model_dir = model_dir(&dir);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| {
                progress.push((downloaded, total));
            },
        )
        .expect("download fake model");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(!model_dir.join("abc.bin.part").exists());
        assert!(!progress.is_empty());
        let mut last = 0;
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded >= last, "progress decreased: {progress:?}");
            last = downloaded;
        }
        assert_eq!(progress.last(), Some(&(8, 8)));
    }

    #[test]
    fn chunked_file_reports_progress_up_to_total() {
        let dir = TempDir::new("store-chunks");
        let body = vec![b'x'; LARGE_LEN];
        let server = TestServer::start(&[("/large.bin", &body)]);
        let model_dir = model_dir(&dir);
        let mut progress = Vec::new();
        ensure_model(
            &LARGE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("download large fake file");

        assert_eq!(
            fs::read(model_dir.join("large.bin")).expect("read large.bin"),
            body
        );
        assert!(progress.len() > 1, "expected several chunks: {progress:?}");
        let mut last = 0;
        for &(downloaded, total) in &progress {
            assert_eq!(total, LARGE_LEN as u64);
            assert!(downloaded >= last, "progress decreased: {progress:?}");
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
            last = downloaded;
        }
        assert_eq!(progress.last(), Some(&(LARGE_LEN as u64, LARGE_LEN as u64)));
    }

    #[test]
    fn existing_correct_file_is_skipped() {
        let dir = TempDir::new("store-skip");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin"), HELLO).expect("write existing file");
        let server = TestServer::start(&[("/abc.bin", ABC)]);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| {
                progress.push((downloaded, total));
            },
        )
        .expect("ensure model with existing file");

        assert_eq!(server.requests(), vec!["/abc.bin".to_owned()]);
        assert_eq!(progress.first(), Some(&(5, 8)));
        assert_eq!(progress.last(), Some(&(8, 8)));
    }

    #[test]
    fn checksum_mismatch_removes_file_and_fails() {
        let dir = TempDir::new("store-bad-hash");
        let model_dir = model_dir(&dir);
        let server = TestServer::start(&[("/hello.bin", b"HELLO"), ("/abc.bin", ABC)]);
        let error = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {})
            .expect_err("checksum mismatch must fail");

        let message = format!("{error:#}");
        assert!(message.contains("hello.bin"), "error: {message}");
        assert!(message.contains("checksum"), "error: {message}");
        assert!(!model_dir.join("hello.bin").exists());
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(!model::is_present(&model_dir, &FAKE_SPEC));
    }

    #[test]
    fn retry_after_failure_succeeds_and_removes_leftover_part_files() {
        let dir = TempDir::new("store-retry");
        let model_dir = model_dir(&dir);
        let server = TestServer::start(&[("/hello.bin", b"HELLO"), ("/abc.bin", ABC)]);
        let first = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {});
        assert!(first.is_err(), "first attempt should fail");

        // Leftovers from an interrupted or failed attempt must be discarded.
        fs::write(model_dir.join("hello.bin.part"), b"junk").expect("write stale part");
        fs::write(model_dir.join("abc.bin.part"), b"junk").expect("write stale part");
        server.set("/hello.bin", HELLO);

        ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {})
            .expect("retry succeeds");
        assert!(model::is_present(&model_dir, &FAKE_SPEC));
        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(!model_dir.join("abc.bin.part").exists());
    }

    #[test]
    fn http_error_status_fails_with_url_context() {
        let dir = TempDir::new("store-404");
        let model_dir = model_dir(&dir);
        let server = TestServer::start(&[]);
        let error = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {})
            .expect_err("missing remote file must fail");

        let message = format!("{error:#}");
        assert!(message.contains("hello.bin"), "error: {message}");
        assert!(message.contains("404"), "error: {message}");
        assert!(!model_dir.join("hello.bin").exists());
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(!model::is_present(&model_dir, &FAKE_SPEC));
    }
}
