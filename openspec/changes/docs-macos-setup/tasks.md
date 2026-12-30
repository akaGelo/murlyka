# Tasks

## 1. macOS docs

- [x] 1.1 Write `docs/macos.md`: install, Gatekeeper, first-run model and permissions, Shortcuts «Открыть приложение» + «Меню „Службы“» + Services hotkey `⌃⌥M`, troubleshooting, live verification table.
- [x] 1.2 Write `docs/macos-setup.txt`: text-only agent version with shell commands, GUI steps handed to the owner, CLI limits and verification commands.
- [ ] 1.3 Add screenshots `docs/screenshots/macos/01-shortcuts-open-app.png`, `02-shortcuts-info.png`, `03-services-hotkey.png` and reference them in `docs/macos.md`.

## 2. README and specs

- [x] 2.1 Update README macOS install and hotkey sections: tested Shortcuts «Открыть приложение» + Services path, `⌃⌥M` recommendation, `open -na` alternative, permission prompts, links to `docs/macos.md` and `docs/macos-setup.txt`.
- [x] 2.2 Update README «Проверка на платформах» and manual checklist with live macOS results, keeping unverified items (Enter paste, Esc focus return, terminal paste) marked as not yet checked.
- [x] 2.3 Update `release` spec delta and run `openspec validate --strict --all`.

## 3. Verification

- [ ] 3.1 Check links and relative image paths from `README.md` and `docs/macos.md`; run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`.
