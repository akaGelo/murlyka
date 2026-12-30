# Design

## Context

`ensure_model` in `crates/murlyka/src/model_store.rs` removes every `.part`
file at startup, streams each file into a fresh `<name>.part` (wrapped in a
`TempFileGuard` that deletes it on any error), verifies SHA256 and renames it
into place. There is no retry and no byte-range handling. See `proposal.md`
for the motivation and `specs/lifecycle/spec.md` for the required behavior.

## Goals / Non-Goals

**Goals:**
- Resume an interrupted file from its saved `.part` bytes on manual retry and
  on the next launch.
- Keep verification and progress behavior intact.

**Non-Goals:**
- Automatic retry loops, backoff, parallel chunks or multi-host fallback.
- Changing the URL(s), manifest, cache layout, UI or persisted state.

## Decisions

### Keep the `.part` file on failure
Remove the startup cleanup and stop deleting `.part` in the error path (drop
the guard that deletes on drop). A `.part` file stays in the model cache until
the file is completed or proven unusable. Alternative — storing progress
offset in a sidecar state file — is unnecessary because the `.part` length is
the offset.

### Resume with HTTP Range
When `.part` exists with length `L > 0`, send `Range: bytes=L-`:
- `206 Partial Content`: append the response body to `.part` only when
  `Content-Range` starts with `bytes L-`; if it is missing or starts
  elsewhere, discard `.part` and repeat the request without `Range` in the
  same attempt.
- `200 OK`: the server ignored the range; truncate `.part` and write from
  zero in the same attempt (and adjust reported progress accordingly).
- `416 Range Not Satisfiable`: discard `.part` and repeat the request without
  `Range` in the same attempt.

If `.part` length equals the expected file size, skip the network request and
go straight to SHA256 verification (covers a crash between finishing the file
and renaming it). If it is longer than expected, delete it and start over.

Hugging Face's CDN answers range requests with `206` (verified with curl), and
SHA256 still gates the final file, so a truncated or corrupted `.part` can
never be accepted.

### Discard unusable partials
A SHA256 mismatch on a complete `.part` deletes the partial file and fails
the attempt, so the next retry starts from zero. This keeps the existing
"checksum mismatch removes file and fails" behavior.

### Progress
Bytes already present in `.part` count as downloaded when an attempt starts,
so the progress bar continues instead of jumping back. If the server forces a
restart (`200`/`416` or an invalid `206` `Content-Range`), the counter is
adjusted back by the discarded bytes so it never reports more than the file's
size.

## Risks / Trade-offs

- A corrupted short `.part` is only detected after downloading the remainder
  and failing SHA256, then the next retry starts over → acceptable; the file
  is deleted so it cannot loop forever.
- A proxy/CDN that strips `Range` makes every retry restart from zero → the
  `200` path handles it correctly and behaves like today.
- Progress can move backwards only on the rare forced-restart path; the
  spec does not require strict monotonicity across a discarded partial.
