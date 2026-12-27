//! Pinned GigaAM-v4 streaming model manifest and presence checks.

use std::fs;
use std::path::{Path, PathBuf};

/// Default pinned source directory of the model package.
pub const DEFAULT_BASE_URL: &str = "https://huggingface.co/ai-babai/gigaam-v4-onnx/resolve/b383b237364db47ff2e0682cde51be5396c97b7b/rnnt-streaming-640ms";

/// Environment variable that overrides [`DEFAULT_BASE_URL`] for mirrors and tests.
pub const BASE_URL_ENV: &str = "MURLYKA_MODEL_BASE_URL";

/// Length of the revision prefix used in the model version directory name.
const SHORT_REVISION_LEN: usize = 8;

/// One file of a pinned model package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// File name inside the model directory.
    pub name: &'static str,
    /// Expected file size in bytes.
    pub size: u64,
    /// Lowercase hex SHA256 of the file contents.
    pub sha256: &'static str,
}

/// A pinned model package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    /// Model identifier used in the version directory name.
    pub id: &'static str,
    /// Revision pinned in every download URL.
    pub revision: &'static str,
    /// Files that make up the package.
    pub files: &'static [ModelFile],
}

impl ModelSpec {
    /// Sum of all file sizes in bytes.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Version directory name `<id>-<short revision>`.
    #[must_use]
    pub fn version_dir_name(&self) -> String {
        let short_revision = self
            .revision
            .get(..SHORT_REVISION_LEN)
            .unwrap_or(self.revision);
        format!("{}-{short_revision}", self.id)
    }
}

/// Builds the download URL for `file` below `base_url`.
#[must_use]
pub fn file_url(base_url: &str, file: &ModelFile) -> String {
    format!("{}/{}", base_url.trim_end_matches('/'), file.name)
}

/// Model directory `<cache_dir>/models/<model-version>/`.
#[must_use]
pub fn model_dir(cache_dir: &Path, spec: &ModelSpec) -> PathBuf {
    cache_dir.join("models").join(spec.version_dir_name())
}

/// Returns `true` when every file of `spec` exists in `dir` with its expected size.
///
/// Only metadata sizes are checked; SHA256 is verified at download time.
#[must_use]
pub fn is_present(dir: &Path, spec: &ModelSpec) -> bool {
    spec.files
        .iter()
        .all(|file| file_has_size(&dir.join(file.name), file.size))
}

fn file_has_size(path: &Path, expected_size: u64) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == expected_size)
}

/// GigaAM-v4 ONNX `rnnt-streaming-640ms` package at the pinned revision.
pub const GIGAAM_V4_RNNT_640MS: ModelSpec = ModelSpec {
    id: "gigaam-v4-rnnt-streaming-640ms",
    revision: "b383b237364db47ff2e0682cde51be5396c97b7b",
    files: &[
        ModelFile {
            name: "streaming.json",
            size: 6203,
            sha256: "f2f4f3013a96a30064a6d784ef9dff72769c578f6818565c090c3f712ba96204",
        },
        ModelFile {
            name: "tokens.e2e.txt",
            size: 9982,
            sha256: "4af4f59269ff664ea6a55838b12fa0cb5e07bd5e019202b4d38b3fbc9275e923",
        },
        ModelFile {
            name: "tokens.raw.txt",
            size: 10789,
            sha256: "531ead751cc5929eb9dc5876de762c6a428139218ccd13f6eb8e2cc5be362a5e",
        },
        ModelFile {
            name: "v4_rnnt_640ms.streaming.json",
            size: 6203,
            sha256: "f2f4f3013a96a30064a6d784ef9dff72769c578f6818565c090c3f712ba96204",
        },
        ModelFile {
            name: "v4_rnnt_640ms.yaml",
            size: 1803,
            sha256: "a53cfea81f2ea74975e60dee9b1431107e1d78611d5355e69618014997b40cb6",
        },
        ModelFile {
            name: "v4_rnnt_640ms_e2e_decoder.onnx",
            size: 4_599_971,
            sha256: "9d670e5d65660991c9b4bc634ebbbb1833b7ae2e591bcdf02b64087742fc9012",
        },
        ModelFile {
            name: "v4_rnnt_640ms_e2e_joint.onnx",
            size: 2_712_939,
            sha256: "2562c6928dddd340910e8fec75094417d7cbadea7dcea7d4df99892397a19cff",
        },
        ModelFile {
            name: "v4_rnnt_640ms_e2e_tokenizer.model",
            size: 14_686,
            sha256: "f547bcb38e071694ef1ddb25d9d40c86b4ab88cd0b16ab9fd52f27dd52c48e39",
        },
        ModelFile {
            name: "v4_rnnt_640ms_raw_decoder.onnx",
            size: 4_599_971,
            sha256: "685a5f1e96cd53046f23c2f50352585e812666256f0fd60718fa445701f32b88",
        },
        ModelFile {
            name: "v4_rnnt_640ms_raw_joint.onnx",
            size: 2_712_939,
            sha256: "81d2a57352fcdfb55a02e31b92c71814204d35a2897aabab227a7e46f8dc8eba",
        },
        ModelFile {
            name: "v4_rnnt_640ms_raw_tokenizer.model",
            size: 15_374,
            sha256: "dcbe2598d1b374065091832970593a06065d498a43fbb1787de73e180d0556bc",
        },
        ModelFile {
            name: "v4_rnnt_640ms_stream_frontend.onnx",
            size: 3_228_803,
            sha256: "ace0f495c4f57cf8c09e1c961e7b811693b26066627bd7e2dddb46548fe2a570",
        },
        ModelFile {
            name: "v4_rnnt_640ms_stream_step.int8.onnx",
            size: 241_144_602,
            sha256: "c0eb2185b884ceaef5f0ab79d01f6032591577f1aabbf04b85e7e157436ed69c",
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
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
                "murlyka-model-{name}-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn create_sparse_files(dir: &Path, spec: &ModelSpec) {
        fs::create_dir_all(dir).expect("create model dir");
        for file in spec.files {
            let path = dir.join(file.name);
            let handle = fs::File::create(&path).expect("create sparse file");
            handle.set_len(file.size).expect("set sparse file length");
        }
    }

    #[test]
    fn manifest_is_pinned_with_thirteen_files() {
        let names: HashSet<&str> = GIGAAM_V4_RNNT_640MS
            .files
            .iter()
            .map(|file| file.name)
            .collect();
        assert_eq!(GIGAAM_V4_RNNT_640MS.files.len(), 13);
        assert_eq!(names.len(), 13);
        assert_eq!(GIGAAM_V4_RNNT_640MS.total_bytes(), 259_064_265);
        assert_eq!(
            GIGAAM_V4_RNNT_640MS.revision,
            "b383b237364db47ff2e0682cde51be5396c97b7b"
        );
        assert_eq!(
            GIGAAM_V4_RNNT_640MS.version_dir_name(),
            "gigaam-v4-rnnt-streaming-640ms-b383b237"
        );
        assert_eq!(
            GIGAAM_V4_RNNT_640MS
                .files
                .iter()
                .map(|file| file.size)
                .sum::<u64>(),
            259_064_265
        );
    }

    #[test]
    fn every_file_has_a_pinned_sha256() {
        for file in GIGAAM_V4_RNNT_640MS.files {
            assert_eq!(file.sha256.len(), 64, "file: {}", file.name);
            assert!(
                file.sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
                "file {} has non-lowercase-hex sha256",
                file.name
            );
        }
    }

    #[test]
    fn urls_are_pinned_to_the_revision() {
        assert!(DEFAULT_BASE_URL.contains(GIGAAM_V4_RNNT_640MS.revision));
        assert!(!DEFAULT_BASE_URL.contains("/main"));
        for file in GIGAAM_V4_RNNT_640MS.files {
            let url = file_url(DEFAULT_BASE_URL, file);
            assert!(url.contains(GIGAAM_V4_RNNT_640MS.revision), "url: {url}");
            assert!(url.ends_with(&format!("/{}", file.name)), "url: {url}");
            assert!(!url.contains("/main"), "url: {url}");
        }
        let first = &GIGAAM_V4_RNNT_640MS.files[0];
        assert_eq!(
            file_url(DEFAULT_BASE_URL, first),
            format!("{}/streaming.json", DEFAULT_BASE_URL)
        );
    }

    #[test]
    fn model_dir_uses_version_name_under_models() {
        let dir = model_dir(Path::new("/cache/murlyka"), &GIGAAM_V4_RNNT_640MS);
        assert_eq!(
            dir,
            Path::new("/cache/murlyka/models/gigaam-v4-rnnt-streaming-640ms-b383b237")
        );
    }

    #[test]
    fn complete_sparse_package_is_present() {
        let temp = TempDir::new("complete");
        let dir = model_dir(&temp.0, &GIGAAM_V4_RNNT_640MS);
        create_sparse_files(&dir, &GIGAAM_V4_RNNT_640MS);
        assert!(is_present(&dir, &GIGAAM_V4_RNNT_640MS));
    }

    #[test]
    fn missing_file_means_not_present() {
        let temp = TempDir::new("missing");
        let dir = model_dir(&temp.0, &GIGAAM_V4_RNNT_640MS);
        create_sparse_files(&dir, &GIGAAM_V4_RNNT_640MS);
        fs::remove_file(dir.join("streaming.json")).expect("remove one file");
        assert!(!is_present(&dir, &GIGAAM_V4_RNNT_640MS));
    }

    #[test]
    fn wrong_size_means_not_present() {
        let temp = TempDir::new("wrong-size");
        let dir = model_dir(&temp.0, &GIGAAM_V4_RNNT_640MS);
        create_sparse_files(&dir, &GIGAAM_V4_RNNT_640MS);
        let file = fs::File::create(dir.join("streaming.json")).expect("recreate file");
        file.set_len(6202).expect("set wrong size");
        assert!(!is_present(&dir, &GIGAAM_V4_RNNT_640MS));
    }

    #[test]
    fn part_file_does_not_count_as_model_file() {
        let temp = TempDir::new("part");
        let dir = model_dir(&temp.0, &GIGAAM_V4_RNNT_640MS);
        create_sparse_files(&dir, &GIGAAM_V4_RNNT_640MS);
        let path = dir.join("streaming.json");
        fs::rename(&path, dir.join("streaming.json.part")).expect("rename to part");
        assert!(!is_present(&dir, &GIGAAM_V4_RNNT_640MS));
    }
}
