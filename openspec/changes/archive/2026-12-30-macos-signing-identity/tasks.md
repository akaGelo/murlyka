# Tasks

## 1. Bundle id and signing requirement

- [x] 1.1 In `scripts/package-macos.sh` replace the bundle id with `com.github.akagelo.murlyka` (Info.plist and `check_plist_value`) and sign the main binary and bundle ad-hoc with `--identifier` and `--requirements '=designated => identifier "com.github.akagelo.murlyka"'`; verify `sh -n scripts/package-macos.sh`.
- [x] 1.2 Add a designated-requirement check to `verify_app` (`codesign -d -r-` must report `designated => identifier "com.github.akagelo.murlyka"`); verify the check is present and the script syntax still passes.

## 2. Documentation

- [x] 2.1 Update the macOS install section and hotkey identity paragraph in `README.md` with the new bundle id and permission persistence across updates (one-time re-grant after switching from older builds); verify no old `com.akagelo.murlyka` remains outside archived change docs.
- [x] 2.2 Update `docs/macos.md` and `docs/macos-setup.txt`: stable identity, permissions persist across updates, one-time re-grant/stale-entry cleanup after switching from older builds, and adjust the verification table wording; verify old id is gone.

## 3. Gates

- [x] 3.1 Run `sh -n scripts/package-macos.sh`, `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and `openspec validate --strict --all`; verify all pass.

## Workflow follow-up

- Archive this change after implementation is accepted.
- Verify on macOS (local build or release dry-run) that `codesign -d -r-` shows the identifier-based requirement and that TCC grants survive a rebuilt app; update the live verification table once checked.
