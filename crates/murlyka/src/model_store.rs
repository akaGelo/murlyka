//! Downloading and verifying the model package into the OS cache.

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, bail};
use murlyka_core::model::{self, ModelFile, ModelSpec};
use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::http::StatusCode;

/// Size of the buffer used to stream downloads and hash files.
const BUFFER_SIZE: usize = 64 * 1024;

/// Timeout for connection setup, including TLS and proxy negotiation.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum silence on an established connection before the transfer fails.
const READ_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30);

/// Downloads every missing or invalid file of `spec` into `model_dir`.
///
/// Files that already match their expected size and SHA256 are kept; a stale
/// `.part` file next to a valid final file is removed. Interrupted downloads
/// stay in `<name>.part` and are resumed with an HTTP `Range` request from the
/// saved bytes. A `206` response is appended only when its `Content-Range`
/// starts at the saved offset; otherwise the partial file is discarded and the
/// download restarts from zero. A `.part` file with the full expected size
/// skips the network request and goes straight to checksum verification.
/// Files are renamed into place only after the size and SHA256 match.
/// `on_progress` is called with cumulative downloaded bytes and the package
/// total; bytes of reused files and of an existing `.part` file count as
/// downloaded.
///
/// # Errors
///
/// Returns an error with the failing file or URL when a request, write, size
/// check or checksum check fails. A failed download keeps its `.part` file so
/// a retry can resume it; a checksum mismatch or an oversized `.part` file
/// deletes the partial file. The model is not present after a failure.
pub fn ensure_model(
    spec: &ModelSpec,
    model_dir: &Path,
    base_url: &str,
    mut on_progress: impl FnMut(u64, u64),
) -> anyhow::Result<()> {
    fs::create_dir_all(model_dir)
        .with_context(|| format!("creating model directory {}", model_dir.display()))?;

    let total = spec.total_bytes();
    let agent = build_agent();
    let mut progress = Progress {
        downloaded: 0,
        total,
        on_progress: &mut on_progress,
    };

    for file in spec.files {
        let final_path = model_dir.join(file.name);
        let part_path = model_dir.join(part_file_name(file));
        if has_valid_content(&final_path, file)? {
            remove_if_exists(&part_path)?;
            progress.add(file.size);
            continue;
        }
        remove_if_exists(&final_path)?;

        let url = model::file_url(base_url, file);
        let existing_len = resumable_part_len(&part_path, file)?;
        if existing_len > 0 {
            progress.add(existing_len);
        }
        if existing_len < file.size {
            download_to_part(&agent, &url, file, &part_path, existing_len, &mut progress)?;
        }
        if let Err(error) = verify_file(&part_path, file.sha256) {
            let error = error.context(format!("verifying downloaded {}", file.name));
            if let Err(remove_error) = remove_if_exists(&part_path) {
                return Err(error.context(format!(
                    "also failed to remove {}: {remove_error:#}",
                    part_path.display()
                )));
            }
            return Err(error);
        }
        fs::rename(&part_path, &final_path).with_context(|| {
            format!("moving {} to {}", part_path.display(), final_path.display())
        })?;
    }
    Ok(())
}

/// Tracks cumulative download progress reported to the caller.
struct Progress<'a, F> {
    downloaded: u64,
    total: u64,
    on_progress: &'a mut F,
}

impl<F: FnMut(u64, u64)> Progress<'_, F> {
    fn add(&mut self, bytes: u64) {
        self.downloaded += bytes;
        (self.on_progress)(self.downloaded, self.total);
    }

    /// Rolls back bytes previously counted by [`Self::add`]. Callers only
    /// discard bytes added for the current `.part`, so the counter never
    /// underflows; saturating keeps a logic bug from panicking.
    fn discard(&mut self, bytes: u64) {
        self.downloaded = self.downloaded.saturating_sub(bytes);
        (self.on_progress)(self.downloaded, self.total);
    }
}

fn build_agent() -> Agent {
    let config = Agent::config_builder()
        // Range offsets and `.part` lengths are raw bytes, never gzip.
        .accept_encoding("identity")
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(READ_INACTIVITY_TIMEOUT))
        .timeout_per_read(Some(READ_INACTIVITY_TIMEOUT))
        .build();
    Agent::new_with_config(config)
}

fn download_to_part<F: FnMut(u64, u64)>(
    agent: &Agent,
    url: &str,
    file: &ModelFile,
    part_path: &Path,
    resume_from: u64,
    progress: &mut Progress<'_, F>,
) -> anyhow::Result<()> {
    let shown_url = url.split_once('?').map_or(url, |(base, _)| base);
    let mut offset = resume_from;
    let (mut response, mut part_file) = loop {
        let mut request = agent.get(url);
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }
        let response = request
            .call()
            .with_context(|| format!("requesting {shown_url}"))?;
        let status = response.status();
        if offset > 0 && status == StatusCode::RANGE_NOT_SATISFIABLE {
            remove_if_exists(part_path)?;
            progress.discard(offset);
            offset = 0;
            continue;
        }
        if !status.is_success() {
            bail!("requesting {shown_url} failed with HTTP {status}");
        }

        let append = offset > 0 && status == StatusCode::PARTIAL_CONTENT;
        if append && !content_range_starts_at(&response, offset) {
            // Appending without a matching Content-Range could write the body
            // at the wrong offset, so discard the partial and start over.
            remove_if_exists(part_path)?;
            progress.discard(offset);
            offset = 0;
            continue;
        }
        if offset > 0 && !append {
            // The server ignored the Range header and sent the whole file.
            progress.discard(offset);
            offset = 0;
        }
        let open = if append {
            PartOpen::Append
        } else {
            PartOpen::Truncate
        };
        break (response, open_part_file(part_path, open)?);
    };
    let mut reader = response.body_mut().as_reader();
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut written = offset;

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
        progress.add(read as u64);
    }

    if written != file.size {
        bail!("{} has {written} bytes, expected {}", file.name, file.size);
    }
    Ok(())
}

/// Returns whether a `206` response starts at byte `offset` according to its
/// `Content-Range` header.
fn content_range_starts_at(response: &ureq::http::Response<ureq::Body>, offset: u64) -> bool {
    response
        .headers()
        .get("content-range")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with(&format!("bytes {offset}-")))
}

/// How [`open_part_file`] opens a `.part` file.
enum PartOpen {
    /// Keep existing bytes and append the response body.
    Append,
    /// Truncate the file and rewrite it from zero.
    Truncate,
}

fn open_part_file(part_path: &Path, mode: PartOpen) -> anyhow::Result<File> {
    match mode {
        PartOpen::Append => OpenOptions::new()
            .append(true)
            .open(part_path)
            .with_context(|| format!("opening {}", part_path.display())),
        PartOpen::Truncate => {
            File::create(part_path).with_context(|| format!("creating {}", part_path.display()))
        }
    }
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

/// Returns the length of a `.part` file that can be resumed, deleting an
/// oversized one so the file starts over.
fn resumable_part_len(part_path: &Path, file: &ModelFile) -> anyhow::Result<u64> {
    let metadata = match fs::metadata(part_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => {
            return Err(error).with_context(|| format!("inspecting {}", part_path.display()));
        }
    };
    if !metadata.is_file() || metadata.len() > file.size {
        remove_if_exists(part_path)?;
        return Ok(0);
    }
    Ok(metadata.len())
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

    #[derive(Clone)]
    struct RecordedRequest {
        path: String,
        range: Option<String>,
    }

    #[derive(Clone, Copy)]
    enum ContentRangeFault {
        None,
        Missing,
        WrongOffset,
    }

    struct ServerState {
        routes: HashMap<String, Vec<u8>>,
        requests: Vec<RecordedRequest>,
        ignore_range: bool,
        reject_range: bool,
        cut_after: Option<usize>,
        content_range_fault: ContentRangeFault,
    }

    type SharedState = Arc<Mutex<ServerState>>;

    struct TestServer {
        addr: SocketAddr,
        state: SharedState,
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
            let state: SharedState = Arc::new(Mutex::new(ServerState {
                routes: routes
                    .iter()
                    .map(|(path, body)| ((*path).to_owned(), body.to_vec()))
                    .collect(),
                requests: Vec::new(),
                ignore_range: false,
                reject_range: false,
                cut_after: None,
                content_range_fault: ContentRangeFault::None,
            }));
            let stop = Arc::new(AtomicBool::new(false));
            let server_state = Arc::clone(&state);
            let server_stop = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                while !server_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            handle_connection(stream, &server_state);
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
                state,
                stop,
                handle: Some(handle),
            }
        }

        fn base_url(&self) -> String {
            format!("http://{}", self.addr)
        }

        fn set_ignore_range(&self, ignore: bool) {
            self.state.lock().expect("lock server state").ignore_range = ignore;
        }

        fn set_reject_range(&self, reject: bool) {
            self.state.lock().expect("lock server state").reject_range = reject;
        }

        fn set_cut_after(&self, bytes: Option<usize>) {
            self.state.lock().expect("lock server state").cut_after = bytes;
        }

        fn set_content_range_fault(&self, fault: ContentRangeFault) {
            self.state
                .lock()
                .expect("lock server state")
                .content_range_fault = fault;
        }

        fn requests(&self) -> Vec<String> {
            self.state
                .lock()
                .expect("lock server state")
                .requests
                .iter()
                .map(|request| request.path.clone())
                .collect()
        }

        fn request_ranges(&self) -> Vec<(String, Option<String>)> {
            self.state
                .lock()
                .expect("lock server state")
                .requests
                .iter()
                .map(|request| (request.path.clone(), request.range.clone()))
                .collect()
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

    fn read_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
        let mut reader = BufReader::new(&mut *stream);
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).is_err() {
            return None;
        }
        let path = request_line.split_whitespace().nth(1)?.to_owned();
        let mut range = None;
        let mut header = String::new();
        loop {
            header.clear();
            match reader.read_line(&mut header) {
                Ok(0) => break,
                Ok(_) if header == "\r\n" || header == "\n" => break,
                Ok(_) => {
                    if let Some((name, value)) = header.split_once(':')
                        && name.eq_ignore_ascii_case("range")
                    {
                        range = Some(value.trim().to_owned());
                    }
                }
                Err(_) => return None,
            }
        }
        Some(RecordedRequest { path, range })
    }

    fn handle_connection(mut stream: TcpStream, state: &SharedState) {
        // Accepted sockets can inherit the listener's non-blocking mode on some
        // platforms; force blocking mode before reading the request.
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let Some(request) = read_request(&mut stream) else {
            return;
        };
        let (body, ignore_range, reject_range, cut_after, content_range_fault) = {
            let mut state = state.lock().expect("lock server state");
            let body = state.routes.get(&request.path).cloned();
            let ignore_range = state.ignore_range;
            let reject_range = state.reject_range;
            let cut_after = state.cut_after;
            let content_range_fault = state.content_range_fault;
            state.requests.push(request.clone());
            (
                body,
                ignore_range,
                reject_range,
                cut_after,
                content_range_fault,
            )
        };
        let response = match body {
            Some(body) => {
                let response = build_response(
                    &body,
                    request.range.as_deref(),
                    ignore_range,
                    reject_range,
                    content_range_fault,
                );
                match cut_after {
                    Some(limit) => cut_response(&response, limit),
                    None => response,
                }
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

    fn build_response(
        body: &[u8],
        range: Option<&str>,
        ignore_range: bool,
        reject_range: bool,
        content_range_fault: ContentRangeFault,
    ) -> Vec<u8> {
        let mut status = "HTTP/1.1 200 OK";
        let mut content_range = String::new();
        let mut payload = body;
        if !ignore_range && let Some(range) = range {
            if reject_range {
                status = "HTTP/1.1 416 Range Not Satisfiable";
                content_range = format!("Content-Range: bytes */{}\r\n", body.len());
                payload = &[];
            } else if let Some(start) = range_start(range) {
                if start < body.len() {
                    status = "HTTP/1.1 206 Partial Content";
                    match content_range_fault {
                        ContentRangeFault::None => {
                            content_range = format!(
                                "Content-Range: bytes {start}-{}/{}\r\n",
                                body.len() - 1,
                                body.len()
                            );
                        }
                        ContentRangeFault::Missing => {}
                        ContentRangeFault::WrongOffset => {
                            content_range = format!(
                                "Content-Range: bytes {}-{}/{}\r\n",
                                start + 1,
                                body.len() - 1,
                                body.len()
                            );
                        }
                    }
                    payload = &body[start..];
                } else {
                    status = "HTTP/1.1 416 Range Not Satisfiable";
                    content_range = format!("Content-Range: bytes */{}\r\n", body.len());
                    payload = &[];
                }
            }
        }
        let mut response = format!(
            "{status}\r\n{content_range}Content-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        )
        .into_bytes();
        response.extend_from_slice(payload);
        response
    }

    fn range_start(range: &str) -> Option<usize> {
        let (start, end) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
        if !end.is_empty() {
            return None;
        }
        start.parse().ok()
    }

    fn cut_response(response: &[u8], limit: usize) -> Vec<u8> {
        let header_end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map_or(response.len(), |index| index + 4);
        let mut cut = response[..header_end].to_vec();
        let body = &response[header_end..];
        cut.extend_from_slice(&body[..limit.min(body.len())]);
        cut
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
    fn existing_correct_file_is_skipped_and_stale_partial_removed() {
        let dir = TempDir::new("store-skip");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin"), HELLO).expect("write existing file");
        fs::write(model_dir.join("hello.bin.part"), b"st").expect("write stale partial");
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

        assert!(!model_dir.join("hello.bin.part").exists());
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
    fn retry_after_failure_resumes_partial_file() {
        let dir = TempDir::new("store-retry");
        let model_dir = model_dir(&dir);
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        server.set_cut_after(Some(2));
        let first = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {});
        assert!(first.is_err(), "first attempt should fail");
        assert_eq!(
            fs::read(model_dir.join("hello.bin.part")).expect("read partial hello.bin"),
            b"he"
        );
        assert!(!model_dir.join("hello.bin").exists());

        server.set_cut_after(None);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("retry resumes and succeeds");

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
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/hello.bin".to_owned(), None),
                ("/hello.bin".to_owned(), Some("bytes=2-".to_owned())),
                ("/abc.bin".to_owned(), None),
            ]
        );
        assert_eq!(progress.first(), Some(&(2, 8)));
        assert_eq!(progress.last(), Some(&(8, 8)));
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
        }
        assert!(
            progress.windows(2).all(|pair| pair[0].0 <= pair[1].0),
            "progress decreased: {progress:?}"
        );
    }

    #[test]
    fn partial_file_resumes_with_range_request() {
        let dir = TempDir::new("store-range-206");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"he").expect("write partial");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("resume succeeds");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/hello.bin".to_owned(), Some("bytes=2-".to_owned())),
                ("/abc.bin".to_owned(), None),
            ]
        );
        assert_eq!(progress.first(), Some(&(2, 8)));
        assert_eq!(progress.last(), Some(&(8, 8)));
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
        }
        assert!(
            progress.windows(2).all(|pair| pair[0].0 <= pair[1].0),
            "progress decreased: {progress:?}"
        );
    }

    #[test]
    fn server_ignoring_range_restarts_from_zero() {
        let dir = TempDir::new("store-range-200");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"he").expect("write partial");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        server.set_ignore_range(true);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("download from zero succeeds");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/hello.bin".to_owned(), Some("bytes=2-".to_owned())),
                ("/abc.bin".to_owned(), None),
            ]
        );
        assert_eq!(progress.first(), Some(&(2, 8)));
        assert!(
            progress.contains(&(0, 8)),
            "rollback progress missing: {progress:?}"
        );
        assert_eq!(progress.last(), Some(&(8, 8)));
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
        }
    }

    #[test]
    fn unsatisfiable_range_retries_without_range() {
        let dir = TempDir::new("store-range-416");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"he").expect("write partial");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        server.set_reject_range(true);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("restart without range succeeds");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/hello.bin".to_owned(), Some("bytes=2-".to_owned())),
                ("/hello.bin".to_owned(), None),
                ("/abc.bin".to_owned(), None),
            ]
        );
        assert_eq!(progress.first(), Some(&(2, 8)));
        assert!(
            progress.contains(&(0, 8)),
            "rollback progress missing: {progress:?}"
        );
        assert_eq!(progress.last(), Some(&(8, 8)));
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
        }
    }

    #[test]
    fn invalid_content_range_restarts_without_range() {
        for (name, fault) in [
            ("missing", ContentRangeFault::Missing),
            ("wrong", ContentRangeFault::WrongOffset),
        ] {
            let dir = TempDir::new(&format!("store-bad-content-range-{name}"));
            let model_dir = model_dir(&dir);
            fs::create_dir_all(&model_dir).expect("create model dir");
            fs::write(model_dir.join("hello.bin.part"), b"he").expect("write partial");
            let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
            server.set_content_range_fault(fault);
            let mut progress = Vec::new();
            ensure_model(
                &FAKE_SPEC,
                &model_dir,
                &server.base_url(),
                |downloaded, total| progress.push((downloaded, total)),
            )
            .expect("restart after invalid content range succeeds");

            assert_eq!(
                fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
                HELLO
            );
            assert_eq!(
                fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
                ABC
            );
            assert!(!model_dir.join("hello.bin.part").exists());
            assert_eq!(
                server.request_ranges(),
                vec![
                    ("/hello.bin".to_owned(), Some("bytes=2-".to_owned())),
                    ("/hello.bin".to_owned(), None),
                    ("/abc.bin".to_owned(), None),
                ]
            );
            assert_eq!(progress.first(), Some(&(2, 8)));
            assert!(
                progress.contains(&(0, 8)),
                "rollback progress missing: {progress:?}"
            );
            assert_eq!(progress.last(), Some(&(8, 8)));
        }
    }

    fn assert_second_file_rolls_back_to_first_file(
        name: &str,
        server: TestServer,
        expected_ranges: &[(&str, Option<&str>)],
    ) {
        let dir = TempDir::new(name);
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin"), HELLO).expect("write existing file");
        fs::write(model_dir.join("abc.bin.part"), b"a").expect("write partial");
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("second file restart succeeds");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("abc.bin.part").exists());
        assert_eq!(
            server.request_ranges(),
            expected_ranges
                .iter()
                .map(|(path, range)| ((*path).to_owned(), (*range).map(str::to_owned)))
                .collect::<Vec<_>>()
        );
        assert_eq!(progress.first(), Some(&(5, 8)));
        assert_eq!(progress.last(), Some(&(8, 8)));
        assert!(
            progress
                .windows(3)
                .any(|window| window == [(5, 8), (6, 8), (5, 8)].as_slice()),
            "progress must roll back to the first file's bytes: {progress:?}"
        );
        assert!(
            progress
                .iter()
                .all(|&(downloaded, total)| total == 8 && (5..=8).contains(&downloaded)),
            "progress dropped below the first file: {progress:?}"
        );
    }

    #[test]
    fn second_file_rolls_back_after_ignored_range() {
        let server = TestServer::start(&[("/abc.bin", ABC)]);
        server.set_ignore_range(true);
        assert_second_file_rolls_back_to_first_file(
            "store-second-200",
            server,
            &[("/abc.bin", Some("bytes=1-"))],
        );
    }

    #[test]
    fn second_file_rolls_back_after_unsatisfiable_range() {
        let server = TestServer::start(&[("/abc.bin", ABC)]);
        server.set_reject_range(true);
        assert_second_file_rolls_back_to_first_file(
            "store-second-416",
            server,
            &[("/abc.bin", Some("bytes=1-")), ("/abc.bin", None)],
        );
    }

    #[test]
    fn complete_partial_skips_network_and_verifies() {
        let dir = TempDir::new("store-complete-part");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), HELLO).expect("write complete partial");
        let server = TestServer::start(&[("/abc.bin", ABC)]);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("complete partial verifies");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert_eq!(server.requests(), vec!["/abc.bin".to_owned()]);
        assert_eq!(progress.first(), Some(&(5, 8)));
        assert_eq!(progress.last(), Some(&(8, 8)));
        assert!(model::is_present(&model_dir, &FAKE_SPEC));
    }

    #[test]
    fn oversized_partial_is_discarded_and_redownloaded() {
        let dir = TempDir::new("store-oversized-part");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"hello!").expect("write oversized partial");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        let mut progress = Vec::new();
        ensure_model(
            &FAKE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("oversized partial is replaced");

        assert_eq!(
            fs::read(model_dir.join("hello.bin")).expect("read hello.bin"),
            HELLO
        );
        assert_eq!(
            fs::read(model_dir.join("abc.bin")).expect("read abc.bin"),
            ABC
        );
        assert!(!model_dir.join("hello.bin.part").exists());
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/hello.bin".to_owned(), None),
                ("/abc.bin".to_owned(), None),
            ]
        );
        assert_eq!(progress.last(), Some(&(8, 8)));
        for &(downloaded, total) in &progress {
            assert_eq!(total, 8);
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
        }
    }

    #[test]
    fn corrupted_complete_partial_fails_and_is_removed() {
        let dir = TempDir::new("store-corrupt-part");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"HELLO").expect("write corrupt partial");
        let server = TestServer::start(&[("/abc.bin", ABC)]);
        let error = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {})
            .expect_err("corrupted partial must fail");

        let message = format!("{error:#}");
        assert!(message.contains("hello.bin"), "error: {message}");
        assert!(message.contains("checksum"), "error: {message}");
        assert!(!model_dir.join("hello.bin").exists());
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(server.requests().is_empty());
        assert!(!model::is_present(&model_dir, &FAKE_SPEC));
    }

    #[test]
    fn corrupted_resumed_partial_fails_and_is_removed() {
        let dir = TempDir::new("store-corrupt-resume");
        let model_dir = model_dir(&dir);
        fs::create_dir_all(&model_dir).expect("create model dir");
        fs::write(model_dir.join("hello.bin.part"), b"x").expect("write corrupt partial");
        let server = TestServer::start(&[("/hello.bin", HELLO), ("/abc.bin", ABC)]);
        let error = ensure_model(&FAKE_SPEC, &model_dir, &server.base_url(), |_, _| {})
            .expect_err("checksum mismatch after resume must fail");

        let message = format!("{error:#}");
        assert!(message.contains("hello.bin"), "error: {message}");
        assert!(message.contains("checksum"), "error: {message}");
        assert_eq!(
            server.request_ranges(),
            vec![("/hello.bin".to_owned(), Some("bytes=1-".to_owned()))]
        );
        assert!(!model_dir.join("hello.bin").exists());
        assert!(!model_dir.join("hello.bin.part").exists());
        assert!(!model::is_present(&model_dir, &FAKE_SPEC));
    }

    #[test]
    fn resumes_after_connection_cut_without_redownloading_prefix() {
        let dir = TempDir::new("store-cut");
        let body = vec![b'x'; LARGE_LEN];
        let server = TestServer::start(&[("/large.bin", &body)]);
        let model_dir = model_dir(&dir);
        server.set_cut_after(Some(40_000));
        let first = ensure_model(&LARGE_SPEC, &model_dir, &server.base_url(), |_, _| {});
        assert!(first.is_err(), "cut connection must fail");
        let part_path = model_dir.join("large.bin.part");
        assert_eq!(
            fs::metadata(&part_path).expect("partial metadata").len(),
            40_000
        );
        assert!(!model_dir.join("large.bin").exists());

        server.set_cut_after(None);
        let mut progress = Vec::new();
        ensure_model(
            &LARGE_SPEC,
            &model_dir,
            &server.base_url(),
            |downloaded, total| progress.push((downloaded, total)),
        )
        .expect("resume after cut succeeds");

        assert_eq!(
            fs::read(model_dir.join("large.bin")).expect("read large.bin"),
            body
        );
        assert!(!part_path.exists());
        assert!(model::is_present(&model_dir, &LARGE_SPEC));
        assert_eq!(
            server.request_ranges(),
            vec![
                ("/large.bin".to_owned(), None),
                ("/large.bin".to_owned(), Some("bytes=40000-".to_owned())),
            ]
        );
        assert_eq!(progress.first(), Some(&(40_000, LARGE_LEN as u64)));
        assert_eq!(progress.last(), Some(&(LARGE_LEN as u64, LARGE_LEN as u64)));
        let mut last = 0;
        for &(downloaded, total) in &progress {
            assert_eq!(total, LARGE_LEN as u64);
            assert!(downloaded >= last, "progress decreased: {progress:?}");
            assert!(downloaded <= total, "progress exceeded total: {progress:?}");
            last = downloaded;
        }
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
