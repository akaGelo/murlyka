# Design

## Context

See `proposal.md` for motivation and `specs/window/spec.md`,
`specs/audio/spec.md` and `specs/lifecycle/spec.md` for the contract.

The record screen in `crates/murlyka/src/window.rs` renders the wave from
`render_wave` using `record_started.elapsed()`; the window ticker runs every
33 ms and calls `cx.notify()` while the session is in a `Record` state. The
loading/welcome screens already draw a sleeping cat as stacked monochrome SVG
layers (`cat_art`, `assets/cat-*.svg`) tinted through `svg().text_color(...)`
with the theme palette. The record copy still switches to «просыпаюсь» and the
placeholder to «просыпаюсь…» while `record.preparing` awaits model load, even
though `Capture::start` is already running and buffering early audio.

`Capture` in `crates/murlyka/src/audio.rs` converts the microphone stream to
mono 16 kHz `f32` chunks and forwards each chunk to the engine. GPUI 0.3
renders each `svg()` as a tinted alpha mask and supports
`Svg::with_transformation(Transformation)` (rotation, scale, translation and
alpha around the SVG bounds center) or `Animation`. The approved visual
direction is variant «Слухач» from `docs/cat-face-prototypes.html`: rounded
cat face with tall ears, open eyes with vertical pupils, whiskers and sound
arcs; ears scanning and pupils glancing sideways at pauses.

## Goals / Non-Goals

**Goals:**

- Replace the recording wave with the «Слухач» cat face, animated in both
  themes and in all recording phases (wake, listening, pause, finalizing).
- Remove the misleading «просыпаюсь» copy from the record screen.
- Drive voice reactions and the pause pose from a smoothed in-memory RMS level
  of the existing microphone capture.
- Keep animation logic pure and unit-tested; keep the draft area layout and
  scrolling intact.

**Non-Goals:**

- No changes to session states/transitions, `DraftEditor`, ASR, insertion,
  config, hotkeys or network.
- No voice activity detection affecting recognition, no audio or level
  persistence, no new dependencies.
- No changes to the download/welcome cat artwork, other screens, or themes.
- No settings switch or new screen for animation.

## Decisions

### Layered SVG assets with GPUI transformations

The face is split into transparent monochrome layers sharing one viewBox
(160×118, the prototype's geometry): shadow, head fill, head outline, left and
right ear fill/outline/inner, eye whites, pupils+glints, closed-eye arcs,
nose+mouth, left and right whiskers, blush and sound arcs. Each layer is an
embedded `svg()` element in a fixed-size cat stage, tinted with the existing
theme colors (`cat_fill`, `cat_line`, `cat_ear`, `cat_shadow`, `surface` for
eye whites), stacked in the same way as `cat_art`.

GPUI applies a `Transformation` around the SVG center, so a pure helper
computes the translation that keeps a chosen pivot fixed when rotating or
scaling a layer (for example an ear around its base or an eye around its
center). Visibility and intensity are expressed through transform alpha. No
per-frame SVG bytes are generated; each layer is rasterized once per theme and
transformed during paint.

Alternatives considered:

- A custom `canvas`/`paint_svg` element: workable with arbitrary matrices but
  more manual element/paint code; layered `svg()` matches the existing cat.
- Animated GIF or sprite sheet: heavier assets, not theme-tintable, harder to
  react to live voice level.
- One SVG with CSS/SMIL animation: GPUI rasterizes an SVG as a whole and does
  not animate internal parts.

### Pure animation model in `cat_face.rs`

Add a pure module `crates/murlyka/src/cat_face.rs` (no GPUI types) with state
and pose computation:

- `CatAnimation::update(dt, phase, voice_level)` tracks elapsed time since
  recording started, blink/twitch schedules, pause hysteresis and outputs a
  `CatPose` (ear angles, eye openness, pupil offsets, whisker scale, arc alpha,
  head tilt, blush alpha, which eye layer is visible).
- Wake-up lasts about 1.0 s from `record_started` (set when entering
  `record.preparing`): ears rotate from drooped to upright with a spring-like
  overshoot and eyes open after the ears start. Entering `record.listening`
  does not replay the wake; a microphone restart during recording keeps the
  current pose.
- Listening maps the normalized level to ear perk, arc alpha, pupil scale and
  whisker spread; breathing (~4.3 s) and deterministic blink/twitch timers keep
  the face alive without random-number dependencies.
- Pause: level below `SILENCE_THRESHOLD` (about 0.08) for `PAUSE_DELAY`
  (about 0.8 s) sets the pause pose; level above `RESUME_THRESHOLD` (about
  0.16, hysteresis) returns to listening. The pause pose has slower ear
  scanning animation and sideways pupil glance.
- `Finalizing` overrides the pose with narrowed eyes, forward ears and hidden
  arcs, independent of level.

The renderer maps `CatPose` to SVG transformations in `render_cat_face`.
Extend the ticker's notify condition to keep rendering while `Finalizing`
(while the cat is still visible, before the window hides on `Inserting`).
Pure helpers are unit-tested for wake progress, level clamping, pause/resume
hysteresis, final override and pivot-preserving transforms.

### Voice level computed inside `Capture`

Add a pure `VoiceLevel` helper in `crates/murlyka-core/src/audio.rs`: it
computes RMS over a 16 kHz chunk, maps it to 0..1 with a small noise gate and
gain, and smooths with faster attack than release (time constants derived from
chunk duration). Unit tests feed sine bursts and silence and assert rise,
decay, clamping and empty chunks.

`Capture` keeps `Arc<AtomicU32>` storing the latest level as `f32` bits. The
audio callback updates it from the converted chunk before/after forwarding the
chunk to `on_samples`, and `Capture::voice_level()` reads it (0 when invalid).
Dropping or replacing `Capture` drops its state, so a microphone restart resets
the level; the window reads the level on each tick and uses 0 when no capture
exists. No extra stream, file, log line or network call is added.

### Copy and status changes

`status_for(Record(Preparing))` returns «слушаю» with the recording tone, and
the empty-draft placeholder is always «скажи что-нибудь…» while recording
(only the brief empty-draft hint replaces it). `record.preparing` remains as an
internal phase while capture buffers audio and the model loads; it is simply
presented as listening rather than waiting.

## Risks / Trade-offs

- 30 fps ticker may feel less smooth than the 60 fps HTML prototype →
  transforms/alpha only on a dozen cached layers; if it looks choppy, raise
  the ticker rate or move continuous motion to GPUI `Animation` while keeping
  level-driven updates on the ticker.
- Layout height: the face is taller than the 38 px wave → use a fixed stage
  (~94 px, ~112 px wide) and verify a long draft still scrolls, follows and
  shows its scrollbar above the Backspace hint within 408×468.
- Mic gain/noise varies: pause thresholds have hysteresis and smoothed level;
  a false pause only changes the face, never recognition or draft text.
- Theme tinting: single-color SVG layers cannot have per-path colors; eye
  whites use `surface`, inner ears use `cat_ear`; check both themes live.
- `Finalizing` repaints on every tick while waiting for the final text → the
  wait is short and the window hides on `Inserting`; no timeout behavior
  changes.

## Migration Plan

No persisted data or config changes. The change is UI and in-memory audio
level only; rollback is reverting the change. Update the `window`, `lifecycle`
and `audio` specs on archive and refresh README/mockup copy in the same change.
