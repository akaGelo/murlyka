//! Pure animation model of the «Слухач» cat face shown while recording.
//!
//! The module has no GPUI types: [`CatAnimation::update`] turns elapsed time
//! and the microphone voice level into a [`CatPose`], and [`CatPose::layer`]
//! converts the pose into the transform of one SVG layer. The window maps
//! [`LayerPose`] values to GPUI transformations and theme colours.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

/// Shared view box size of every cat face layer.
pub const VIEW_BOX: (f32, f32) = (160.0, 118.0);
/// Centre of the layer element bounds in view box coordinates.
const VIEW_CENTER: (f32, f32) = (VIEW_BOX.0 / 2.0, VIEW_BOX.1 / 2.0);

/// Pivot of the breathing scale at the bottom of the face.
const BREATHE_PIVOT: (f32, f32) = (80.0, 104.0);
/// Pivot of the whole head at the neck.
const HEAD_PIVOT: (f32, f32) = (80.0, 95.0);
/// Base pivots of the left and right ears.
const EAR_L_PIVOT: (f32, f32) = (52.0, 43.0);
const EAR_R_PIVOT: (f32, f32) = (108.0, 43.0);
/// Pivot of the open eyes for blinking and narrowing.
const EYES_PIVOT: (f32, f32) = (80.0, 63.0);
/// Centres of the left and right pupils.
const PUPIL_L_CENTER: (f32, f32) = (58.0, 65.0);
const PUPIL_R_CENTER: (f32, f32) = (102.0, 65.0);
/// Pivots of the left and right whiskers.
const WHISKERS_L_PIVOT: (f32, f32) = (66.0, 83.0);
const WHISKERS_R_PIVOT: (f32, f32) = (94.0, 83.0);

/// Longest animation step applied at once, so a stalled UI does not jump.
const MAX_STEP_SECONDS: f32 = 0.1;
/// Wake-up duration before listening or pausing can begin.
const WAKE_SECONDS: f32 = 1.0;
/// Ear wake-up animation length.
const WAKE_EAR_SECONDS: f32 = 0.9;
/// Head wake-up animation length.
const WAKE_HEAD_SECONDS: f32 = 0.95;
/// Delay before the eyes start opening during wake-up.
const WAKE_EYES_DELAY: f32 = 0.26;
/// Eye opening animation length.
const WAKE_EYES_SECONDS: f32 = 0.5;
/// Fraction of the eye opening during which the eye layers fade in.
const WAKE_EYES_FADE: f32 = 0.35;
/// How long the closed-eye arcs take to fade out after the eyes start opening.
const WAKE_CLOSED_FADE: f32 = 0.32;
/// Drooped ear angle at the start of wake-up, in degrees.
const EAR_DROOP_DEG: f32 = 34.0;
/// Ear dip at the start of wake-up, in view box units.
const EAR_DROOP_DY: f32 = 6.0;
/// Head dip and shrink at the start of wake-up.
const HEAD_DROOP_DY: f32 = 5.0;
const HEAD_DROOP_SCALE: f32 = 0.97;
/// Eye openness at the start of wake-up.
const EYE_WAKE_OPEN: f32 = 0.06;
/// Ear reaction to a full voice level while listening, in degrees.
const EAR_REACT_DEG: f32 = 4.0;
/// Pupil scale reaction to a full voice level while listening.
const PUPIL_REACT_SCALE: f32 = 0.14;
/// Whisker spread reaction to a full voice level while listening.
const WHISKER_REACT_SCALE: f32 = 0.06;
/// Sound arc opacity floor and span while listening.
const ARC_BASE_ALPHA: f32 = 0.14;
const ARC_REACT_ALPHA: f32 = 0.75;
/// Blush opacity reaction to a full voice level while listening.
const BLUSH_REACT_ALPHA: f32 = 0.45;
/// Voice level below which silence accumulates toward the pause pose.
const SILENCE_THRESHOLD: f32 = 0.08;
/// Voice level above which the pause pose returns to listening.
const RESUME_THRESHOLD: f32 = 0.16;
/// Silence duration that switches the face to the pause pose.
const PAUSE_DELAY: f32 = 0.8;
/// Time constant of the blend between listening and pause poses.
const PAUSE_BLEND_SECONDS: f32 = 0.08;
/// Blend distance below which the pause blend snaps to its target.
const PAUSE_BLEND_SNAP: f32 = 0.002;
/// Pause ear scan and gaze periods, in seconds.
const PAUSE_SCAN_SECONDS: f32 = 3.4;
const PAUSE_GAZE_SECONDS: f32 = 3.6;
/// Pause ear scanning angles, dip and pupil glance amplitude.
const PAUSE_EAR_MID_DEG: f32 = 10.0;
const PAUSE_EAR_SWING_DEG: f32 = 6.0;
const PAUSE_EAR_DY: f32 = 2.5;
const PAUSE_EAR_DY_SWING: f32 = 0.5;
const PAUSE_GAZE_DX: f32 = 3.0;
/// Eye openness in the pause and finalizing poses.
const PAUSE_EYE_OPEN: f32 = 0.68;
const FINAL_EYE_OPEN: f32 = 0.42;
/// Head tilt in the pause pose, in degrees.
const PAUSE_HEAD_TILT_DEG: f32 = -3.2;
/// Ears and blush in the pause and finalizing poses.
const PAUSE_BLUSH_ALPHA: f32 = 0.18;
const FINAL_BLUSH_ALPHA: f32 = 0.12;
const FINAL_EAR_DEG: f32 = 6.0;
const FINAL_EAR_DY: f32 = 1.0;
/// Breathing period while listening and paused, in seconds.
const BREATH_SECONDS: f32 = 4.3;
const PAUSE_BREATH_SECONDS: f32 = 5.8;
/// Breathing scale amplitude.
const BREATH_AMPLITUDE: f32 = 0.012;
/// Blink interval ranges and durations, in seconds.
const BLINK_INTERVAL_MIN: f32 = 1.5;
const BLINK_INTERVAL_SPAN: f32 = 3.0;
const BLINK_SECONDS: f32 = 0.13;
const PAUSE_BLINK_INTERVAL_MIN: f32 = 2.4;
const PAUSE_BLINK_INTERVAL_SPAN: f32 = 2.2;
const PAUSE_BLINK_SECONDS: f32 = 0.42;
/// How far a blink closes each eye layer.
const BLINK_EYE_FACTOR: f32 = 0.08;
const PAUSE_BLINK_EYE_FACTOR: f32 = 0.15;
/// Ear twitch interval range and duration, in seconds.
const TWITCH_INTERVAL_MIN: f32 = 2.1;
const TWITCH_INTERVAL_SPAN: f32 = 3.6;
const TWITCH_SECONDS: f32 = 0.42;
/// Ear twitch peak angle, in degrees (outward on the left ear).
const TWITCH_DEG: f32 = 9.0;

/// Recording phase that selects the cat face behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacePhase {
    /// Recording: wake-up, listening and pause poses.
    Recording,
    /// Finalizing: narrowed eyes, forward ears and hidden arcs.
    Finalizing,
}

/// Movable part of the cat face; layers of one part share a transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacePart {
    /// Static ground shadow.
    Shadow,
    /// Head fill, outline, blush and muzzle.
    Head,
    /// Left ear layers.
    EarLeft,
    /// Right ear layers.
    EarRight,
    /// Open eye whites and outlines.
    Eyes,
    /// Left pupil with its glint.
    PupilLeft,
    /// Right pupil with its glint.
    PupilRight,
    /// Closed-eye arcs.
    ClosedEyes,
    /// Left whiskers.
    WhiskersLeft,
    /// Right whiskers.
    WhiskersRight,
    /// Sound arcs beside the face.
    Arcs,
}

/// GPUI-compatible transform of one face layer in view box units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerPose {
    /// Clockwise rotation in radians about the layer bounds centre.
    pub rotate: f32,
    /// Scale factors about the layer bounds centre.
    pub scale: (f32, f32),
    /// Translation after rotation and scale, in view box units.
    pub translate: (f32, f32),
    /// Layer opacity from `0.0` to `1.0`.
    pub alpha: f32,
}

impl Default for LayerPose {
    fn default() -> Self {
        Self {
            rotate: 0.0,
            scale: (1.0, 1.0),
            translate: (0.0, 0.0),
            alpha: 1.0,
        }
    }
}

/// Rendered pose of the cat face for one animation tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatPose {
    /// Breathing scale applied to the whole face except the shadow.
    pub breathe_scale: f32,
    /// Head tilt in degrees (negative tilts left).
    pub head_tilt_deg: f32,
    /// Head scale about the neck pivot.
    pub head_scale: f32,
    /// Head vertical offset in view box units.
    pub head_dy: f32,
    /// Left ear rotation in degrees (negative droops outward).
    pub ear_l_deg: f32,
    /// Right ear rotation in degrees (positive droops outward).
    pub ear_r_deg: f32,
    /// Vertical ear offset in view box units (positive lowers the ears).
    pub ear_dy: f32,
    /// Open-eye vertical scale from `0.0` (closed) to `1.0` (wide open).
    pub eye_open: f32,
    /// Opacity of the open-eye layers.
    pub eyes_open_alpha: f32,
    /// Opacity of the closed-eye arcs.
    pub eyes_closed_alpha: f32,
    /// Horizontal pupil offset in view box units.
    pub pupil_dx: f32,
    /// Uniform pupil scale.
    pub pupil_scale: f32,
    /// Horizontal whisker scale.
    pub whisker_scale: f32,
    /// Sound arc opacity.
    pub arc_alpha: f32,
    /// Blush opacity.
    pub blush_alpha: f32,
}

impl CatPose {
    /// Converts the pose into the transform of one face layer.
    #[must_use]
    pub fn layer(&self, part: FacePart, alpha: f32) -> LayerPose {
        if part == FacePart::Shadow {
            return LayerPose {
                alpha,
                ..LayerPose::default()
            };
        }
        let mut transform = Affine::IDENTITY;
        let body_frames = [
            Frame {
                pivot: BREATHE_PIVOT,
                rotate_deg: 0.0,
                scale: (self.breathe_scale, self.breathe_scale),
                offset: (0.0, 0.0),
            },
            Frame {
                pivot: HEAD_PIVOT,
                rotate_deg: self.head_tilt_deg,
                scale: (self.head_scale, self.head_scale),
                offset: (0.0, self.head_dy),
            },
        ];
        for frame in body_frames {
            transform = Affine::compose(transform, frame.affine());
        }
        match part {
            FacePart::Shadow | FacePart::Head | FacePart::ClosedEyes | FacePart::Arcs => {}
            FacePart::EarLeft => {
                let frame = Frame {
                    pivot: EAR_L_PIVOT,
                    rotate_deg: self.ear_l_deg,
                    scale: (1.0, 1.0),
                    offset: (0.0, self.ear_dy),
                };
                transform = Affine::compose(transform, frame.affine());
            }
            FacePart::EarRight => {
                let frame = Frame {
                    pivot: EAR_R_PIVOT,
                    rotate_deg: self.ear_r_deg,
                    scale: (1.0, 1.0),
                    offset: (0.0, self.ear_dy),
                };
                transform = Affine::compose(transform, frame.affine());
            }
            FacePart::Eyes => {
                transform = Affine::compose(transform, self.eyes_frame().affine());
            }
            FacePart::PupilLeft => {
                transform = Affine::compose(transform, self.eyes_frame().affine());
                transform = Affine::compose(transform, self.pupil_frame(PUPIL_L_CENTER).affine());
            }
            FacePart::PupilRight => {
                transform = Affine::compose(transform, self.eyes_frame().affine());
                transform = Affine::compose(transform, self.pupil_frame(PUPIL_R_CENTER).affine());
            }
            FacePart::WhiskersLeft => {
                let frame = self.whisker_frame(WHISKERS_L_PIVOT);
                transform = Affine::compose(transform, frame.affine());
            }
            FacePart::WhiskersRight => {
                let frame = self.whisker_frame(WHISKERS_R_PIVOT);
                transform = Affine::compose(transform, frame.affine());
            }
        }
        LayerPose::from_affine(transform, alpha)
    }

    fn eyes_frame(&self) -> Frame {
        Frame {
            pivot: EYES_PIVOT,
            rotate_deg: 0.0,
            scale: (1.0, self.eye_open),
            offset: (0.0, 0.0),
        }
    }

    fn pupil_frame(&self, center: (f32, f32)) -> Frame {
        Frame {
            pivot: center,
            rotate_deg: 0.0,
            scale: (self.pupil_scale, self.pupil_scale),
            offset: (self.pupil_dx, 0.0),
        }
    }

    fn whisker_frame(&self, pivot: (f32, f32)) -> Frame {
        Frame {
            pivot,
            rotate_deg: 0.0,
            scale: (self.whisker_scale, 1.0),
            offset: (0.0, 0.0),
        }
    }
}

/// Rotation, scale and offset of a group of layers about a pivot.
#[derive(Debug, Clone, Copy)]
struct Frame {
    pivot: (f32, f32),
    rotate_deg: f32,
    scale: (f32, f32),
    offset: (f32, f32),
}

impl Frame {
    /// Builds the affine map `p + offset + R * S * (x - p)` of this frame.
    fn affine(self) -> Affine {
        let (sin, cos) = self.rotate_deg.to_radians().sin_cos();
        let (sx, sy) = self.scale;
        let m00 = cos * sx;
        let m01 = -sin * sy;
        let m10 = sin * sx;
        let m11 = cos * sy;
        let (px, py) = self.pivot;
        Affine {
            m00,
            m01,
            m10,
            m11,
            tx: px + self.offset.0 - m00 * px - m01 * py,
            ty: py + self.offset.1 - m10 * px - m11 * py,
        }
    }
}

/// 2D affine map `x' = M * x + t` in view box coordinates.
#[derive(Debug, Clone, Copy)]
struct Affine {
    m00: f32,
    m01: f32,
    m10: f32,
    m11: f32,
    tx: f32,
    ty: f32,
}

impl Affine {
    const IDENTITY: Self = Self {
        m00: 1.0,
        m01: 0.0,
        m10: 0.0,
        m11: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    /// Composes two maps: `outer` is applied after `inner`.
    fn compose(outer: Self, inner: Self) -> Self {
        Self {
            m00: outer.m00 * inner.m00 + outer.m01 * inner.m10,
            m01: outer.m00 * inner.m01 + outer.m01 * inner.m11,
            m10: outer.m10 * inner.m00 + outer.m11 * inner.m10,
            m11: outer.m10 * inner.m01 + outer.m11 * inner.m11,
            tx: outer.m00 * inner.tx + outer.m01 * inner.ty + outer.tx,
            ty: outer.m10 * inner.tx + outer.m11 * inner.ty + outer.ty,
        }
    }
}

impl LayerPose {
    /// Decomposes a view box affine map into GPUI rotation, scale and
    /// translation around the layer element centre.
    fn from_affine(affine: Affine, alpha: f32) -> Self {
        let rotate = affine.m10.atan2(affine.m00);
        let scale_x = affine.m00.hypot(affine.m10);
        let determinant = affine.m00 * affine.m11 - affine.m01 * affine.m10;
        let scale_y = if scale_x > f32::EPSILON {
            determinant / scale_x
        } else {
            0.0
        };
        let (cx, cy) = VIEW_CENTER;
        let translate = (
            affine.tx - cx + (affine.m00 * cx + affine.m01 * cy),
            affine.ty - cy + (affine.m10 * cx + affine.m11 * cy),
        );
        Self {
            rotate,
            scale: (scale_x, scale_y),
            translate,
            alpha,
        }
    }
}

/// State of a running blink.
#[derive(Debug, Clone, Copy)]
struct Blink {
    started_at: f32,
    duration: f32,
    min_factor: f32,
}

/// State of a running ear twitch.
#[derive(Debug, Clone, Copy)]
struct Twitch {
    started_at: f32,
    left: bool,
}

/// Pure animation model of the «Слухач» cat face.
#[derive(Debug, Clone)]
pub struct CatAnimation {
    elapsed: f32,
    breath_phase: f32,
    pause_blend: f32,
    pause_elapsed: f32,
    silence_elapsed: f32,
    paused: bool,
    next_blink_at: f32,
    blink: Option<Blink>,
    blink_index: u32,
    next_twitch_at: f32,
    twitch: Option<Twitch>,
    twitch_index: u32,
    pose: CatPose,
}

impl Default for CatAnimation {
    fn default() -> Self {
        Self::new()
    }
}

impl CatAnimation {
    /// Creates the animation in its drooped, closed-eyed starting pose.
    #[must_use]
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            breath_phase: 0.0,
            pause_blend: 0.0,
            pause_elapsed: 0.0,
            silence_elapsed: 0.0,
            paused: false,
            next_blink_at: WAKE_SECONDS + blink_interval(0, false),
            blink: None,
            blink_index: 1,
            next_twitch_at: WAKE_SECONDS + twitch_interval(0),
            twitch: None,
            twitch_index: 1,
            pose: CatPose {
                breathe_scale: 1.0,
                head_tilt_deg: 0.0,
                head_scale: HEAD_DROOP_SCALE,
                head_dy: HEAD_DROOP_DY,
                ear_l_deg: -EAR_DROOP_DEG,
                ear_r_deg: EAR_DROOP_DEG,
                ear_dy: EAR_DROOP_DY,
                eye_open: EYE_WAKE_OPEN,
                eyes_open_alpha: 0.0,
                eyes_closed_alpha: 1.0,
                pupil_dx: 0.0,
                pupil_scale: 1.0,
                whisker_scale: 1.0,
                arc_alpha: 0.0,
                blush_alpha: 0.0,
            },
        }
    }

    /// Pose from the latest [`CatAnimation::update`].
    #[must_use]
    pub fn pose(&self) -> CatPose {
        self.pose
    }

    /// Advances the animation and returns the pose for this tick.
    pub fn update(&mut self, dt: Duration, phase: FacePhase, voice_level: f32) -> CatPose {
        let dt = dt.as_secs_f32().clamp(0.0, MAX_STEP_SECONDS);
        let level = if voice_level.is_finite() {
            voice_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.elapsed += dt;

        if matches!(phase, FacePhase::Finalizing) {
            self.breath_phase = (self.breath_phase + dt / BREATH_SECONDS).rem_euclid(1.0);
            let breathe_scale = breathe_scale(self.breath_phase);
            self.pose = CatPose {
                breathe_scale,
                head_tilt_deg: 0.0,
                head_scale: 1.0,
                head_dy: 0.0,
                ear_l_deg: -FINAL_EAR_DEG,
                ear_r_deg: FINAL_EAR_DEG,
                ear_dy: FINAL_EAR_DY,
                eye_open: FINAL_EYE_OPEN,
                eyes_open_alpha: 1.0,
                eyes_closed_alpha: 0.0,
                pupil_dx: 0.0,
                pupil_scale: 1.0,
                whisker_scale: 1.0,
                arc_alpha: 0.0,
                blush_alpha: FINAL_BLUSH_ALPHA,
            };
            return self.pose;
        }

        self.update_pause_state(dt, level);
        self.update_blink();
        self.update_twitch();

        let breath_period = if self.paused {
            PAUSE_BREATH_SECONDS
        } else {
            BREATH_SECONDS
        };
        self.breath_phase = (self.breath_phase + dt / breath_period).rem_euclid(1.0);

        let wake_ear = spring_ease(self.elapsed / WAKE_EAR_SECONDS);
        let wake_head = spring_ease(self.elapsed / WAKE_HEAD_SECONDS);
        let eye_time = (self.elapsed - WAKE_EYES_DELAY).max(0.0);
        let wake_eye = spring_ease(eye_time / WAKE_EYES_SECONDS);
        let eyes_open_alpha = if eye_time <= 0.0 {
            0.0
        } else {
            (eye_time / (WAKE_EYES_FADE * WAKE_EYES_SECONDS)).clamp(0.0, 1.0)
        };
        let eyes_closed_alpha = (1.0 - eye_time / WAKE_CLOSED_FADE).clamp(0.0, 1.0);
        let awake = smoothstep(self.elapsed / WAKE_SECONDS);

        let listen_ear_l = -EAR_DROOP_DEG * (1.0 - wake_ear) - EAR_REACT_DEG * level * awake;
        let listen_ear_r = EAR_DROOP_DEG * (1.0 - wake_ear) + EAR_REACT_DEG * level * awake;
        let (twitch_l, twitch_r) = self.twitch_angles();
        let listen_ear_l = listen_ear_l + twitch_l;
        let listen_ear_r = listen_ear_r + twitch_r;

        let scan = (TAU * self.pause_elapsed / PAUSE_SCAN_SECONDS).cos();
        let pause_ear_l = -PAUSE_EAR_MID_DEG - PAUSE_EAR_SWING_DEG * scan;
        let pause_ear_r = PAUSE_EAR_MID_DEG + PAUSE_EAR_SWING_DEG * scan;
        let pause_ear_dy = PAUSE_EAR_DY + PAUSE_EAR_DY_SWING * scan;
        let gaze = (TAU * self.pause_elapsed / PAUSE_GAZE_SECONDS).cos();
        let pause_pupil_dx = -PAUSE_GAZE_DX * gaze;

        let blend = self.pause_blend.clamp(0.0, 1.0);
        let ear_dy_base = EAR_DROOP_DY * (1.0 - wake_ear);
        let head_dy = HEAD_DROOP_DY * (1.0 - wake_head);
        let head_scale = 1.0 - (1.0 - HEAD_DROOP_SCALE) * (1.0 - wake_head);
        let eye_open_base = EYE_WAKE_OPEN + (1.0 - EYE_WAKE_OPEN) * wake_eye;
        let blink_factor = self.blink_factor();
        let eye_open = (lerp(eye_open_base, PAUSE_EYE_OPEN, blend) * blink_factor).max(0.0);
        let pupil_scale = lerp(1.0 + PUPIL_REACT_SCALE * level * awake, 1.0, blend);
        let whisker_scale = lerp(1.0 + WHISKER_REACT_SCALE * level * awake, 1.0, blend);
        let arc_alpha = (ARC_BASE_ALPHA + ARC_REACT_ALPHA * level) * awake * (1.0 - blend);
        let blush_alpha = lerp(BLUSH_REACT_ALPHA * level * awake, PAUSE_BLUSH_ALPHA, blend);

        self.pose = CatPose {
            breathe_scale: breathe_scale(self.breath_phase),
            head_tilt_deg: PAUSE_HEAD_TILT_DEG * blend,
            head_scale,
            head_dy,
            ear_l_deg: lerp(listen_ear_l, pause_ear_l, blend),
            ear_r_deg: lerp(listen_ear_r, pause_ear_r, blend),
            ear_dy: lerp(ear_dy_base, pause_ear_dy, blend),
            eye_open,
            eyes_open_alpha,
            eyes_closed_alpha,
            pupil_dx: lerp(0.0, pause_pupil_dx, blend),
            pupil_scale,
            whisker_scale,
            arc_alpha,
            blush_alpha,
        };
        self.pose
    }

    fn update_pause_state(&mut self, dt: f32, level: f32) {
        if self.elapsed >= WAKE_SECONDS {
            if self.paused {
                if level > RESUME_THRESHOLD {
                    self.paused = false;
                    self.pause_elapsed = 0.0;
                    self.silence_elapsed = 0.0;
                }
            } else if level < SILENCE_THRESHOLD {
                self.silence_elapsed += dt;
                if self.silence_elapsed >= PAUSE_DELAY {
                    self.paused = true;
                    self.pause_elapsed = 0.0;
                }
            } else {
                self.silence_elapsed = 0.0;
            }
        }
        if self.paused {
            self.pause_elapsed += dt;
        }
        let target = if self.paused { 1.0 } else { 0.0 };
        let step = 1.0 - (-dt / PAUSE_BLEND_SECONDS).exp();
        self.pause_blend += (target - self.pause_blend) * step;
        if (target - self.pause_blend).abs() < PAUSE_BLEND_SNAP {
            self.pause_blend = target;
        }
    }

    fn update_blink(&mut self) {
        if self.elapsed < WAKE_SECONDS {
            return;
        }
        if let Some(blink) = self.blink {
            if self.elapsed - blink.started_at >= blink.duration {
                self.blink = None;
                self.next_blink_at = self.elapsed + blink_interval(self.blink_index, self.paused);
                self.blink_index = self.blink_index.wrapping_add(1);
            }
        } else if self.elapsed >= self.next_blink_at {
            self.blink = Some(if self.paused {
                Blink {
                    started_at: self.elapsed,
                    duration: PAUSE_BLINK_SECONDS,
                    min_factor: PAUSE_BLINK_EYE_FACTOR,
                }
            } else {
                Blink {
                    started_at: self.elapsed,
                    duration: BLINK_SECONDS,
                    min_factor: BLINK_EYE_FACTOR,
                }
            });
        }
    }

    fn update_twitch(&mut self) {
        if let Some(twitch) = self.twitch {
            if self.elapsed - twitch.started_at >= TWITCH_SECONDS {
                self.twitch = None;
            }
            return;
        }
        if self.elapsed < WAKE_SECONDS {
            return;
        }
        if self.paused {
            if self.elapsed >= self.next_twitch_at {
                self.next_twitch_at = self.elapsed + twitch_interval(self.twitch_index);
                self.twitch_index = self.twitch_index.wrapping_add(1);
            }
            return;
        }
        if self.elapsed >= self.next_twitch_at {
            let left = hash_unit(self.twitch_index.wrapping_mul(11) + 53) < 0.5;
            self.twitch = Some(Twitch {
                started_at: self.elapsed,
                left,
            });
            self.next_twitch_at = self.elapsed + twitch_interval(self.twitch_index);
            self.twitch_index = self.twitch_index.wrapping_add(1);
        }
    }

    fn blink_factor(&self) -> f32 {
        match self.blink {
            Some(blink) => {
                let progress = ((self.elapsed - blink.started_at) / blink.duration).clamp(0.0, 1.0);
                let dip = (PI * progress).sin();
                1.0 - (1.0 - blink.min_factor) * dip
            }
            None => 1.0,
        }
    }

    fn twitch_angles(&self) -> (f32, f32) {
        let Some(twitch) = self.twitch else {
            return (0.0, 0.0);
        };
        let progress = (self.elapsed - twitch.started_at) / TWITCH_SECONDS;
        if progress >= 1.0 {
            return (0.0, 0.0);
        }
        let angle = twitch_angle(progress);
        if twitch.left {
            (angle, 0.0)
        } else {
            (0.0, -angle)
        }
    }
}

/// Breathing scale for a phase in `0.0..1.0` of the breathing cycle.
fn breathe_scale(phase: f32) -> f32 {
    1.0 + BREATH_AMPLITUDE * (0.5 - 0.5 * (TAU * phase).cos())
}

/// Ease-out curve with a spring-like overshoot, from 0 to 1.
fn spring_ease(progress: f32) -> f32 {
    const OVERSHOOT: f32 = 1.70158;
    let u = progress.clamp(0.0, 1.0) - 1.0;
    1.0 + (OVERSHOOT + 1.0) * u * u * u + OVERSHOOT * u * u
}

/// Linear interpolation from `start` to `end`.
fn lerp(start: f32, end: f32, amount: f32) -> f32 {
    start + (end - start) * amount
}

/// Cubic smoothstep clamped to `0.0..=1.0`.
fn smoothstep(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Signed ear angle for a left-ear twitch at `progress` from 0 to 1.
fn twitch_angle(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress < 0.3 {
        lerp(0.0, -TWITCH_DEG, progress / 0.3)
    } else if progress < 0.6 {
        lerp(-TWITCH_DEG, TWITCH_DEG / 3.0, (progress - 0.3) / 0.3)
    } else {
        lerp(TWITCH_DEG / 3.0, 0.0, (progress - 0.6) / 0.4)
    }
}

/// Deterministic pseudo-random unit value in `0.0..=1.0` for schedule seeds.
fn hash_unit(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 13;
    value = value.wrapping_mul(0x5BD1_E995);
    value ^= value >> 16;
    (value & 0xFFFF) as f32 / 65_535.0
}

fn blink_interval(index: u32, paused: bool) -> f32 {
    if paused {
        PAUSE_BLINK_INTERVAL_MIN + hash_unit(index.wrapping_mul(7) + 31) * PAUSE_BLINK_INTERVAL_SPAN
    } else {
        BLINK_INTERVAL_MIN + hash_unit(index.wrapping_mul(7) + 3) * BLINK_INTERVAL_SPAN
    }
}

fn twitch_interval(index: u32) -> f32 {
    TWITCH_INTERVAL_MIN + hash_unit(index.wrapping_mul(5) + 101) * TWITCH_INTERVAL_SPAN
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(
        animation: &mut CatAnimation,
        steps: usize,
        phase: FacePhase,
        level: f32,
    ) -> CatPose {
        let mut pose = animation.pose();
        for _ in 0..steps {
            pose = animation.update(Duration::from_millis(20), phase, level);
        }
        pose
    }

    fn neutral_pose() -> CatPose {
        CatPose {
            breathe_scale: 1.0,
            head_tilt_deg: 0.0,
            head_scale: 1.0,
            head_dy: 0.0,
            ear_l_deg: 0.0,
            ear_r_deg: 0.0,
            ear_dy: 0.0,
            eye_open: 1.0,
            eyes_open_alpha: 1.0,
            eyes_closed_alpha: 0.0,
            pupil_dx: 0.0,
            pupil_scale: 1.0,
            whisker_scale: 1.0,
            arc_alpha: 0.0,
            blush_alpha: 0.0,
        }
    }

    /// Mirrors GPUI's `Transformation` matrix around the layer bounds centre.
    fn apply_gpui(pose: LayerPose, point: (f32, f32)) -> (f32, f32) {
        let (cx, cy) = VIEW_CENTER;
        let (sin, cos) = pose.rotate.sin_cos();
        let dx = (point.0 - cx) * pose.scale.0;
        let dy = (point.1 - cy) * pose.scale.1;
        (
            cx + pose.translate.0 + cos * dx - sin * dy,
            cy + pose.translate.1 + sin * dx + cos * dy,
        )
    }

    fn rotate_about(point: (f32, f32), pivot: (f32, f32), degrees: f32) -> (f32, f32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (dx, dy) = (point.0 - pivot.0, point.1 - pivot.1);
        (pivot.0 + cos * dx - sin * dy, pivot.1 + sin * dx + cos * dy)
    }

    fn assert_near(actual: (f32, f32), expected: (f32, f32), label: &str) {
        assert!(
            (actual.0 - expected.0).abs() < 1e-3 && (actual.1 - expected.1).abs() < 1e-3,
            "{label}: got {actual:?}, expected {expected:?}"
        );
    }

    #[test]
    fn wake_starts_drooped_and_settles_open_with_overshoot() {
        let mut animation = CatAnimation::new();
        let start = animation.pose();
        assert!(start.ear_l_deg < -30.0 && start.ear_r_deg > 30.0);
        assert_eq!(start.eyes_closed_alpha, 1.0);
        assert_eq!(start.eyes_open_alpha, 0.0);
        assert!(start.eye_open < 0.1);

        let mut early_animation = CatAnimation::new();
        let early = advance(&mut early_animation, 10, FacePhase::Recording, 0.0);
        assert!(
            early.ear_l_deg > start.ear_l_deg,
            "ears must start moving before the eyes open"
        );
        assert_eq!(early.eyes_open_alpha, 0.0);
        assert_eq!(early.eyes_closed_alpha, 1.0);

        let mut max_ear_l = f32::MIN;
        for _ in 0..50 {
            let pose = animation.update(Duration::from_millis(20), FacePhase::Recording, 0.0);
            max_ear_l = max_ear_l.max(pose.ear_l_deg);
        }
        let settled = animation.pose();
        assert!(
            max_ear_l > 1.0,
            "ears must overshoot upright, peak {max_ear_l}"
        );
        assert!(settled.ear_l_deg.abs() < 0.01 && settled.ear_r_deg.abs() < 0.01);
        assert!((settled.eye_open - 1.0).abs() < 0.01);
        assert_eq!(settled.eyes_open_alpha, 1.0);
        assert_eq!(settled.eyes_closed_alpha, 0.0);
        assert!(settled.head_dy.abs() < 0.01);
        assert!((settled.head_scale - 1.0).abs() < 0.01);
        assert!((settled.arc_alpha - ARC_BASE_ALPHA).abs() < 1e-5);
    }

    #[test]
    fn listening_reacts_to_voice_level() {
        let mut quiet = CatAnimation::new();
        let _ = advance(&mut quiet, 60, FacePhase::Recording, 0.0);
        let quiet_pose = quiet.update(Duration::from_millis(20), FacePhase::Recording, 0.0);

        let mut loud = CatAnimation::new();
        let _ = advance(&mut loud, 60, FacePhase::Recording, 0.0);
        let loud_pose = loud.update(Duration::from_millis(20), FacePhase::Recording, 1.0);

        assert!(loud_pose.ear_l_deg < quiet_pose.ear_l_deg - 3.0);
        assert!(loud_pose.ear_r_deg > quiet_pose.ear_r_deg + 3.0);
        assert!(loud_pose.pupil_scale > quiet_pose.pupil_scale + 0.1);
        assert!(loud_pose.whisker_scale > quiet_pose.whisker_scale + 0.04);
        assert!(loud_pose.arc_alpha > quiet_pose.arc_alpha + 0.6);
        assert!(loud_pose.blush_alpha > quiet_pose.blush_alpha + 0.3);

        let nan_pose = loud.update(Duration::from_millis(20), FacePhase::Recording, f32::NAN);
        assert!(nan_pose.ear_l_deg.is_finite() && nan_pose.arc_alpha.is_finite());
    }

    #[test]
    fn silence_pauses_after_delay_and_speech_resumes() {
        let mut animation = CatAnimation::new();
        let _ = advance(&mut animation, 60, FacePhase::Recording, 0.4);
        assert!(!animation.paused);

        let _ = advance(&mut animation, 35, FacePhase::Recording, 0.0);
        assert!(
            !animation.paused,
            "pause must wait for about 0.8 s of silence"
        );

        let paused = advance(&mut animation, 45, FacePhase::Recording, 0.0);
        assert!(animation.paused);
        assert!(
            paused.head_tilt_deg < -2.5,
            "head tilt {}",
            paused.head_tilt_deg
        );
        assert!(
            paused.arc_alpha < 0.02,
            "arcs must hide in pause, got {}",
            paused.arc_alpha
        );
        assert!(paused.eye_open > 0.05 && paused.eye_open < 0.72);
        assert!(
            paused.ear_l_deg < -3.5 && paused.ear_l_deg > -17.0,
            "left ear scan {}",
            paused.ear_l_deg
        );
        assert!(paused.ear_l_deg < 0.0 && paused.ear_r_deg > 0.0);
        assert!(
            paused.pupil_dx.abs() > 0.1,
            "pupils glance sideways: {}",
            paused.pupil_dx
        );

        let _ = animation.update(Duration::from_millis(20), FacePhase::Recording, 0.3);
        assert!(!animation.paused);
        let resumed = advance(&mut animation, 25, FacePhase::Recording, 0.3);
        assert!(
            resumed.arc_alpha > 0.3,
            "arcs must return on speech, got {}",
            resumed.arc_alpha
        );
        assert!(
            resumed.head_tilt_deg.abs() < 0.3,
            "head tilt {}",
            resumed.head_tilt_deg
        );
        assert!(
            resumed.pupil_scale > 1.03,
            "pupils react again: {}",
            resumed.pupil_scale
        );
        assert!(
            resumed.ear_l_deg < -0.5 && resumed.ear_r_deg > 0.5,
            "ears react again: {} {}",
            resumed.ear_l_deg,
            resumed.ear_r_deg
        );
    }

    #[test]
    fn pause_hysteresis_ignores_mid_levels_and_speech_resets_silence() {
        let mut animation = CatAnimation::new();
        let _ = advance(&mut animation, 60, FacePhase::Recording, 0.3);

        let _ = advance(&mut animation, 30, FacePhase::Recording, 0.0);
        assert!(!animation.paused);
        let _ = advance(&mut animation, 5, FacePhase::Recording, 0.1);
        assert!(!animation.paused);
        let _ = advance(&mut animation, 30, FacePhase::Recording, 0.0);
        assert!(
            !animation.paused,
            "mid-level input must reset the silence timer"
        );
        let _ = advance(&mut animation, 15, FacePhase::Recording, 0.0);
        assert!(animation.paused);

        let _ = advance(&mut animation, 20, FacePhase::Recording, 0.12);
        assert!(animation.paused, "hysteresis keeps the pause pose");
        let _ = animation.update(
            Duration::from_millis(20),
            FacePhase::Recording,
            RESUME_THRESHOLD + 0.01,
        );
        assert!(!animation.paused);
    }

    #[test]
    fn finalizing_shows_the_concentrating_pose_regardless_of_level() {
        let mut animation = CatAnimation::new();
        let _ = advance(&mut animation, 80, FacePhase::Recording, 0.6);
        let quiet = animation.update(Duration::from_millis(33), FacePhase::Finalizing, 0.0);
        let loud = animation.update(Duration::from_millis(33), FacePhase::Finalizing, 1.0);

        for pose in [quiet, loud] {
            assert_eq!(pose.eye_open, FINAL_EYE_OPEN);
            assert_eq!(pose.head_tilt_deg, 0.0);
            assert_eq!(pose.head_scale, 1.0);
            assert_eq!(pose.head_dy, 0.0);
            assert_eq!(pose.ear_l_deg, -FINAL_EAR_DEG);
            assert_eq!(pose.ear_r_deg, FINAL_EAR_DEG);
            assert_eq!(pose.ear_dy, FINAL_EAR_DY);
            assert_eq!(pose.eyes_open_alpha, 1.0);
            assert_eq!(pose.eyes_closed_alpha, 0.0);
            assert_eq!(pose.pupil_dx, 0.0);
            assert_eq!(pose.pupil_scale, 1.0);
            assert_eq!(pose.whisker_scale, 1.0);
            assert_eq!(pose.arc_alpha, 0.0);
            assert_eq!(pose.blush_alpha, FINAL_BLUSH_ALPHA);
        }
    }

    #[test]
    fn idle_listening_blinks_twitches_and_breathes() {
        let mut animation = CatAnimation::new();
        let mut min_eye = f32::MAX;
        let mut max_ear = f32::MIN;
        let mut min_breathe = f32::MAX;
        let mut max_breathe = f32::MIN;
        for step in 0..500 {
            let pose = animation.update(Duration::from_millis(20), FacePhase::Recording, 0.12);
            if step >= 60 {
                min_eye = min_eye.min(pose.eye_open);
                max_ear = max_ear.max(pose.ear_l_deg.abs().max(pose.ear_r_deg.abs()));
                min_breathe = min_breathe.min(pose.breathe_scale);
                max_breathe = max_breathe.max(pose.breathe_scale);
            }
        }
        assert!(!animation.paused);
        assert!(min_eye < 0.3, "blink must close the eyes, min {min_eye}");
        assert!(max_ear > 2.5, "twitch must move an ear, max {max_ear}");
        assert!(max_breathe > min_breathe + 0.005);
    }

    #[test]
    fn rotation_keeps_the_ear_pivot_fixed() {
        let mut pose = neutral_pose();
        pose.ear_l_deg = -30.0;
        let layer = pose.layer(FacePart::EarLeft, 1.0);
        assert_near(
            apply_gpui(layer, EAR_L_PIVOT),
            EAR_L_PIVOT,
            "ear base must stay fixed",
        );
        let expected = rotate_about((42.0, 9.0), EAR_L_PIVOT, -30.0);
        assert_near(
            apply_gpui(layer, (42.0, 9.0)),
            expected,
            "ear tip follows the rotation",
        );
        assert!((layer.rotate - (-30.0_f32).to_radians()).abs() < 1e-4);
    }

    #[test]
    fn scale_and_offset_keep_the_chosen_pivots_fixed() {
        let mut pose = neutral_pose();
        pose.eye_open = 0.5;
        let eyes = pose.layer(FacePart::Eyes, 1.0);
        assert_near(
            apply_gpui(eyes, EYES_PIVOT),
            EYES_PIVOT,
            "eye pivot must stay fixed",
        );
        assert_near(
            apply_gpui(eyes, (58.0, 64.0)),
            (58.0, 63.5),
            "eye squashes about y = 63",
        );
        assert!((eyes.scale.1 - 0.5).abs() < 1e-4);

        pose.ear_dy = 4.0;
        let ear = pose.layer(FacePart::EarLeft, 1.0);
        assert_near(
            apply_gpui(ear, EAR_L_PIVOT),
            (52.0, 47.0),
            "ear dip moves the pivot down",
        );

        let shadow = pose.layer(FacePart::Shadow, 0.4);
        assert_eq!(shadow.translate, (0.0, 0.0));
        assert_eq!(shadow.scale, (1.0, 1.0));
        assert_eq!(shadow.alpha, 0.4);
    }

    #[test]
    fn pupils_follow_eye_squash_and_their_own_scale_and_glance() {
        let mut pose = neutral_pose();
        pose.eye_open = 0.5;
        pose.pupil_scale = 1.1;
        pose.pupil_dx = 2.0;
        let left = pose.layer(FacePart::PupilLeft, 1.0);
        assert_near(
            apply_gpui(left, PUPIL_L_CENTER),
            (60.0, 64.0),
            "left pupil glances right then squashes with the eye",
        );
        assert!((left.scale.0 - 1.1).abs() < 1e-4);
        assert!((left.scale.1 - 0.55).abs() < 1e-4);

        let right = pose.layer(FacePart::PupilRight, 1.0);
        assert_near(
            apply_gpui(right, PUPIL_R_CENTER),
            (104.0, 64.0),
            "right pupil glances right then squashes with the eye",
        );
    }

    #[test]
    fn head_tilt_turns_the_whole_face_about_the_neck_pivot() {
        let mut pose = neutral_pose();
        pose.head_tilt_deg = -3.2;
        let head = pose.layer(FacePart::Head, 1.0);
        assert_near(
            apply_gpui(head, HEAD_PIVOT),
            HEAD_PIVOT,
            "neck pivot must stay fixed",
        );
        assert_near(
            apply_gpui(head, (80.0, 34.0)),
            rotate_about((80.0, 34.0), HEAD_PIVOT, -3.2),
            "crown follows the head tilt",
        );
        let ear = pose.layer(FacePart::EarLeft, 1.0);
        assert_near(
            apply_gpui(ear, EAR_L_PIVOT),
            rotate_about(EAR_L_PIVOT, HEAD_PIVOT, -3.2),
            "ear base follows the head tilt",
        );

        pose.breathe_scale = 1.012;
        pose.head_scale = 0.98;
        pose.eye_open = 0.5;
        let eyes = pose.layer(FacePart::Eyes, 1.0);
        assert!((eyes.rotate - (-3.2_f32).to_radians()).abs() < 1e-4);
        assert!((eyes.scale.0 - 1.012 * 0.98).abs() < 1e-4);
        assert!((eyes.scale.1 - 1.012 * 0.98 * 0.5).abs() < 1e-4);
    }

    #[test]
    fn spring_ease_overshoots_and_twitch_returns_to_rest() {
        assert!(spring_ease(0.0).abs() < 1e-5);
        assert!((spring_ease(1.0) - 1.0).abs() < 1e-5);
        assert!(spring_ease(0.6) > 1.0);
        assert!(twitch_angle(0.0).abs() < 1e-5);
        assert!((twitch_angle(0.3) + TWITCH_DEG).abs() < 1e-4);
        assert!((twitch_angle(0.6) - TWITCH_DEG / 3.0).abs() < 1e-4);
        assert!(twitch_angle(1.0).abs() < 1e-5);
    }
}
