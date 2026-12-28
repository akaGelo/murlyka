# Tasks

## 1. Pure scroll helpers

- [ ] 1.1 Add pure helpers for the follow easing step, the at-end check with
  1 px tolerance, and scrollbar thumb geometry (hidden without overflow,
  clamped minimum height); verify with unit tests covering convergence and
  snapping, the tolerance boundary, and the clamped thumb.
- [ ] 1.2 Verify `cargo test -p murlyka` passes on the helper tests.

## 2. Window integration

- [ ] 2.1 Give `SessionView` a `ScrollHandle` and sticky follow state, track it
  on the `#draft-text` div and drive eased follow-to-end from the ticker,
  including notify while `finalizing`; verify by unit tests of the state
  transitions and `cargo check --all-targets`.
- [ ] 2.2 Add the draft wheel listener that pauses following on upward scroll
  and resumes at the end, and reset scroll to the top when the draft becomes
  empty; verify by unit tests of the follow transitions and live wheel check.
- [ ] 2.3 Render the thin scrollbar overlay from the handle geometry, reserve
  right inset for text, and add bottom padding above the Backspace hint;
  verify on a live long draft that the thumb appears only on overflow, moves
  with scrolling, and the last line is fully visible above the hint.

## 3. Integration checks

- [ ] 3.1 Run `cargo fmt --all -- --check`, `cargo check --all-targets`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and
  `openspec validate --strict --all`; all must pass.
- [ ] 3.2 Live check on Ubuntu with dictation into a long draft: newest words
  follow smoothly, wheel up keeps the reading position across new partials,
  scrolling back to the end resumes following, Backspace from the end stays
  in view, and an empty draft starts at the top.

## Workflow follow-up

- Run an independent `rust-review` and address its findings.
- Open a PR, pass CI, squash-merge, then archive `draft-scroll` and validate
  specs.
