# Third-party notices and credits

Murlyka itself is distributed under the MITNC-1.1 license (see `LICENSE`):
source-available, not OSI open source. It builds on open-source software and an
open speech model listed below. Each component remains under its own license;
the reference texts for Apache-2.0 and MIT are in `LICENSES/`, and the exact
versions of all Rust crates are pinned in `Cargo.lock`.

## Thank you to Sber and the GigaAM team

Murlyka's recognition is powered by **GigaAM-v4**, the Russian/English speech
model created by **Sber** and the **GigaAM team** (SaluteDevices). Thank you for
developing GigaAM and releasing it openly — local, private dictation would not
be possible without your work.

- GigaAM repository: <https://github.com/salute-developers/GigaAM>
- GigaAM ONNX conversion (streaming GigaAM-v4 package used by Murlyka):
  <https://github.com/ai-babai/gigaam-onnx>
- Model package `ai-babai/gigaam-v4-onnx`, `rnnt-streaming-640ms`, pinned
  revision `b383b237364db47ff2e0682cde51be5396c97b7b`:
  <https://huggingface.co/ai-babai/gigaam-v4-onnx>
- License: MIT (model weights and the ONNX conversion repository).

The model is not bundled into the repository or the release archive: it is
downloaded on first run from the pinned revision and verified by SHA256.

## sherpa-onnx

- **ai-babai/sherpa-onnx** — fork with GigaAM-v4 streaming support,
  <https://github.com/ai-babai/sherpa-onnx>, branch
  `feature/gigaam-v4-streaming`, pinned commit
  `ec02f3b084646ae816bf336cc45f5c224bf5ab17`. License: Apache-2.0.
- **k2-fsa/sherpa-onnx** — upstream speech recognition toolkit,
  <https://github.com/k2-fsa/sherpa-onnx>. License: Apache-2.0.
- **sherpa-onnx** Rust crate 2.0.4 (safe wrapper). License: Apache-2.0.
- **ONNX Runtime** (`libonnxruntime.so`, bundled with the sherpa-onnx build).
  <https://github.com/microsoft/onnxruntime>. License: MIT.

## GPUI and Zed

- **GPUI** 0.3.x and **gpui_platform**, the GPU-accelerated UI framework from
  Zed Industries, <https://github.com/zed-industries/zed>. License: Apache-2.0.

## Rust crates

All other Rust dependencies keep their own licenses (predominantly
MIT OR Apache-2.0); the exact versions are in `Cargo.lock`. Direct dependencies
used by the application:

| Crate | Version | License |
| --- | --- | --- |
| anyhow | 1.0.105 | MIT OR Apache-2.0 |
| arboard | 3.7.0 | MIT OR Apache-2.0 |
| audioadapter-buffers | 5.2.0 | MIT OR Apache-2.0 |
| cpal | 0.18.2 | Apache-2.0 |
| enigo | 0.6.1 | MIT |
| gpui / gpui_platform | 0.3.0 | Apache-2.0 |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| rubato | 5.1.1 | MIT OR Apache-2.0 |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| sha2 | 0.11.3 | MIT OR Apache-2.0 |
| sherpa-onnx | 2.0.4 | Apache-2.0 |
| thiserror | 2.0.24 | MIT OR Apache-2.0 |
| toml | 1.2.3 | MIT OR Apache-2.0 |
| ureq | 3.6.1 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| x11rb | 0.13.2 | MIT OR Apache-2.0 |
| zbus | 5.19.1 | MIT |

## License texts

- `LICENSES/Apache-2.0.txt` — Apache License 2.0
- `LICENSES/MIT.txt` — MIT License
- `LICENSE` — MIT + No Capture License 1.1 (Murlyka)
