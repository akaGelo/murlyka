# transcription Specification

## Purpose

First-run provisioning of the GigaAM-v4 ONNX streaming model: the pinned package, its cache location, download progress, SHA256 verification and offline behavior after download.

## Requirements

### Requirement: Pinned GigaAM-v4 streaming package
The app MUST use GigaAM-v4 ONNX `rnnt-streaming-640ms` from `ai-babai/gigaam-v4-onnx` at the fixed revision `b383b237364db47ff2e0682cde51be5396c97b7b`: exactly 13 files totaling 259,064,265 bytes, each pinned by SHA256. It MUST NOT fetch from `main` or any unpinned revision.

#### Scenario: Manifest is fixed
- **WHEN** the model manifest is inspected
- **THEN** it lists 13 files whose sizes sum to 259,064,265 bytes and each has a pinned 64-character hex SHA256

#### Scenario: Download URLs are pinned
- **WHEN** a model file URL is built from the default source
- **THEN** the URL contains the fixed revision `b383b237364db47ff2e0682cde51be5396c97b7b` and never `main`

### Requirement: Model cache location
The model MUST be stored under `<cache_dir>/models/<model-version>/`, where `<cache_dir>` is `$XDG_CACHE_HOME/murlyka` or `~/.cache/murlyka` on Linux, `~/Library/Caches/murlyka` on macOS and `%LOCALAPPDATA%\murlyka\cache` on Windows. The model counts as present only when all 13 files exist with their expected sizes.

#### Scenario: Per-OS cache path
- **WHEN** the model directory is resolved on Linux, macOS or Windows
- **THEN** it is under the respective OS cache directory followed by `models/<model-version>/`

#### Scenario: Complete package is present
- **WHEN** all 13 files exist with their expected sizes
- **THEN** the model is treated as present

#### Scenario: Incomplete package is not present
- **WHEN** any model file is missing or has a different size
- **THEN** the model is treated as not present

### Requirement: Download progress
When the model is missing, the app MUST report cumulative download progress as downloaded bytes and percent of the 259,064,265-byte total, suitable for the window to show megabytes and percent.

#### Scenario: Progress grows monotonically
- **WHEN** model files are being downloaded
- **THEN** reported downloaded bytes never decrease and end at the total size

### Requirement: Checksum verification
Every downloaded file MUST be verified against its pinned SHA256. A file whose digest differs MUST NOT be kept as a model file, and temporary `.part` files MUST NOT be treated as model files.

#### Scenario: Correct files verify
- **WHEN** a downloaded file matches its pinned SHA256
- **THEN** it is moved into the model directory under its final name

#### Scenario: Corrupted file fails
- **WHEN** a downloaded file's SHA256 differs from the pinned value
- **THEN** verification fails, the file is removed, and the model is not present

### Requirement: Download errors and retry
A network, I/O, size or checksum failure MUST leave the model not present and MUST be reported as an error. Retry MUST restart the download from a clean state, and a present model MUST be reusable without re-downloading.

#### Scenario: Failure leaves no model
- **WHEN** any download or verification step fails
- **THEN** the model is not present and the error is reported

#### Scenario: Retry restarts cleanly
- **WHEN** the user retries after a failure
- **THEN** leftover `.part` files are discarded and the download starts over without treating them as files

### Requirement: Offline after download
Once the model is present, the app MUST NOT make network requests for model files.

#### Scenario: Present model makes no network call
- **WHEN** the app starts and all model files are present with expected sizes
- **THEN** no network request is made for the model
