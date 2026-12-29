# Proposal

## Why

While the model loads, the record screen shows the status «просыпаюсь» and the
placeholder «просыпаюсь…», yet microphone capture already starts and early
speech is buffered. The copy makes the user think they should wait before
speaking, and the decorative wave gives no sense of whether Мурлыка hears
speech, a pause or finalization. An expressive cat face fits the app's cat
character and makes the recording state tactile and readable at a glance.

## What Changes

- Replace the recording wave with the animated «Слухач» cat face: it wakes up
  (ears perk, eyes open) when recording starts, reacts to the microphone voice
  level with ears, sound arcs, pupils and whiskers, settles into a pause pose
  on silence, and concentrates while finalizing.
- Remove «просыпаюсь» from the record screen: the status chip shows «слушаю»
  and the empty-draft placeholder shows «скажи что-нибудь…» immediately when
  recording starts.
- Compute a smoothed microphone voice level (RMS) in memory from the existing
  capture stream and feed it to the window animation; no extra stream, no
  disk or log persistence.
- Switch to the pause pose after about 0.8 seconds of silence and back to
  listening when speech resumes.
- Keep the download/welcome cat artwork and the other screens unchanged.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `window`: the record view shows the animated cat face instead of the wave;
  preparing and listening copy no longer uses «просыпаюсь»; a new requirement
  defines the face's wake, listening, pause and finalizing behavior.
- `lifecycle`: the preparing/listening requirement no longer ties
  `record.preparing` to «просыпаюсь» and treats capture as already recording.
- `audio`: capture exposes a smoothed in-memory voice level for the recording
  face without opening another stream or persisting it.

## Impact

- `crates/murlyka/src/window.rs`: replace wave rendering with layered SVG cat
  drawing driven by the existing ticker; track wake phase, voice level and
  pause state; update status/placeholder copy and notify the ticker while the
  cat remains visible during finalizing.
- `crates/murlyka/src/audio.rs`: `Capture` computes smoothed RMS level in the
  audio callback and exposes it via a shared atomic; dropping capture resets
  it.
- `crates/murlyka/assets/` and `assets.rs`: new embedded cat face layers for
  both themes.
- `README.md` and `docs/mockup.html`: record view copy, cat face and manual
  checklist.
- OpenSpec specs: `window`, `lifecycle`, `audio`.
- No changes to the session state machine, draft editor, ASR, insertion,
  config or network; no audio or level history is persisted.
