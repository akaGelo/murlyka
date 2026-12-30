//! GPUI record window: rendering, keyboard handling, focus and session wiring.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, Div, FocusHandle, FontWeight, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, QuitMode, Render, ScrollEvent, ScrollHandle, Svg, TitlebarOptions,
    Transformation, Window, WindowBounds, WindowDecorations, WindowKind, WindowOptions, div,
    linear_color_stop, linear_gradient, point, px, radians, relative, size, svg,
};
use murlyka_core::insert::InsertError;
use murlyka_core::lifecycle::{AppState, RecordPhase};
use murlyka_core::model;
use murlyka_core::state::{Config, PasteShortcut};

use crate::assets::Assets;
use crate::audio::{self, Capture, InputDevice};
use crate::cat_face::{self, CatAnimation, CatPose, FacePart, FacePhase};
use crate::config;
use crate::engine::{self, EngineCommand, EngineEvent};
use crate::focus::{self, FocusReturn};
use crate::insert::{InsertionContext, PreparedInsertion};
use crate::model_store;
use crate::session::{Effect, Key, Session, SessionEvent, download_megabytes, download_percent};
use crate::theme::{Fonts, Theme};
use crate::wayland;

/// Logical width of the record window.
const WINDOW_WIDTH: f32 = 408.0;
/// Logical height of the record window.
const WINDOW_HEIGHT: f32 = 468.0;
/// Size of the model package in decimal megabytes shown in the download copy.
const MODEL_SIZE_MEGABYTES: u64 = 259;
/// Foreground ticker interval for face animation, timers and event draining.
const TICK_INTERVAL: Duration = Duration::from_millis(33);
/// How long the empty-draft hint stays before returning to the phase placeholder.
const HINT_DURATION: Duration = Duration::from_millis(1_300);
/// How long typing must pause before held partials merge into the draft.
const TYPING_PAUSE: Duration = Duration::from_millis(800);
/// Draft hint text after the Backspace key cap.
const RECORD_HINT: &str = "стереть · печатай, что не выговорить";
/// Welcome intro paragraph.
const WELCOME_LEAD: &str = "Привет! Это Мурлыка — я слушаю тебя и бережно записываю каждое слово, а что не выговорить — можно напечатать: я не перестану слушать.";
/// Display width of the cat face on the record screen.
const CAT_FACE_WIDTH: f32 = 112.0;
/// Display height of the cat face preserving its view box aspect ratio.
const CAT_FACE_HEIGHT: f32 = CAT_FACE_WIDTH * cat_face::VIEW_BOX.1 / cat_face::VIEW_BOX.0;
/// Height of the fixed cat stage above the draft.
const CAT_STAGE_HEIGHT: f32 = 94.0;
/// Top inset of the draft text inside the draft area.
const DRAFT_TEXT_TOP: f32 = 5.0;
/// Bottom inset of the draft text inside the draft area.
const DRAFT_TEXT_BOTTOM: f32 = 2.0;
/// Right inset of the draft text leaving room for the scrollbar.
const DRAFT_TEXT_RIGHT: f32 = 10.0;
/// Bottom padding inside the scroll viewport above the Backspace hint.
const DRAFT_TEXT_BOTTOM_PADDING: f32 = 12.0;
/// Width of the draft scrollbar in logical pixels.
const SCROLLBAR_WIDTH: f32 = 3.0;
/// Minimum height of the draft scrollbar thumb in logical pixels.
const SCROLLBAR_MIN_THUMB: f32 = 24.0;
/// Time constant of the eased draft follow scroll.
const DRAFT_FOLLOW_TIME_CONSTANT: Duration = Duration::from_millis(70);
/// Remaining distance below which the follow scroll snaps to the end.
const DRAFT_FOLLOW_SNAP: f32 = 0.5;
/// Tolerance between the scroll offset and the end of the draft.
const DRAFT_END_TOLERANCE: f32 = 1.0;

/// Colour role of one cat face layer in the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaceInk {
    Fill,
    Line,
    Ear,
    Shadow,
    Surface,
    Whisker,
}

impl FaceInk {
    fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Fill => theme.cat_fill,
            Self::Line => theme.cat_line,
            Self::Ear => theme.cat_ear,
            Self::Shadow => theme.cat_shadow,
            Self::Surface => theme.surface,
            Self::Whisker => theme.cat_line.opacity(0.55),
        }
    }
}

/// Pose value that controls the opacity of a cat face layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaceAlpha {
    Full,
    Blush,
    EyesOpen,
    EyesClosed,
    Arcs,
}

impl FaceAlpha {
    fn value(self, pose: &CatPose) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::Blush => pose.blush_alpha,
            Self::EyesOpen => pose.eyes_open_alpha,
            Self::EyesClosed => pose.eyes_closed_alpha,
            Self::Arcs => pose.arc_alpha,
        }
    }
}

/// One embedded layer of the «Слухач» cat face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CatFaceLayer {
    path: &'static str,
    part: FacePart,
    ink: FaceInk,
    alpha: FaceAlpha,
}

/// Layers of the cat face in paint order, back to front.
const CAT_FACE_LAYERS: &[CatFaceLayer] = &[
    CatFaceLayer {
        path: "assets/cat-face-shadow.svg",
        part: FacePart::Shadow,
        ink: FaceInk::Shadow,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-l-fill.svg",
        part: FacePart::EarLeft,
        ink: FaceInk::Fill,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-l-line.svg",
        part: FacePart::EarLeft,
        ink: FaceInk::Line,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-l-inner.svg",
        part: FacePart::EarLeft,
        ink: FaceInk::Ear,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-r-fill.svg",
        part: FacePart::EarRight,
        ink: FaceInk::Fill,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-r-line.svg",
        part: FacePart::EarRight,
        ink: FaceInk::Line,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-ear-r-inner.svg",
        part: FacePart::EarRight,
        ink: FaceInk::Ear,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-head-fill.svg",
        part: FacePart::Head,
        ink: FaceInk::Fill,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-head-line.svg",
        part: FacePart::Head,
        ink: FaceInk::Line,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-blush.svg",
        part: FacePart::Head,
        ink: FaceInk::Ear,
        alpha: FaceAlpha::Blush,
    },
    CatFaceLayer {
        path: "assets/cat-face-eyes-white.svg",
        part: FacePart::Eyes,
        ink: FaceInk::Surface,
        alpha: FaceAlpha::EyesOpen,
    },
    CatFaceLayer {
        path: "assets/cat-face-eyes-line.svg",
        part: FacePart::Eyes,
        ink: FaceInk::Line,
        alpha: FaceAlpha::EyesOpen,
    },
    CatFaceLayer {
        path: "assets/cat-face-pupil-l.svg",
        part: FacePart::PupilLeft,
        ink: FaceInk::Line,
        alpha: FaceAlpha::EyesOpen,
    },
    CatFaceLayer {
        path: "assets/cat-face-pupil-r.svg",
        part: FacePart::PupilRight,
        ink: FaceInk::Line,
        alpha: FaceAlpha::EyesOpen,
    },
    CatFaceLayer {
        path: "assets/cat-face-eyes-closed.svg",
        part: FacePart::ClosedEyes,
        ink: FaceInk::Line,
        alpha: FaceAlpha::EyesClosed,
    },
    CatFaceLayer {
        path: "assets/cat-face-nose.svg",
        part: FacePart::Head,
        ink: FaceInk::Ear,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-mouth.svg",
        part: FacePart::Head,
        ink: FaceInk::Line,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-whiskers-l.svg",
        part: FacePart::WhiskersLeft,
        ink: FaceInk::Whisker,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-whiskers-r.svg",
        part: FacePart::WhiskersRight,
        ink: FaceInk::Whisker,
        alpha: FaceAlpha::Full,
    },
    CatFaceLayer {
        path: "assets/cat-face-arcs.svg",
        part: FacePart::Arcs,
        ink: FaceInk::Line,
        alpha: FaceAlpha::Arcs,
    },
];

/// PNG icon embedded for X11 window managers.
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon-256.png");

/// Decodes the embedded window icon for X11 window managers.
///
/// Returns `None` if the embedded PNG cannot be decoded so window startup
/// still succeeds; the unit test guards the asset itself.
fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(WINDOW_ICON_PNG)
        .ok()
        .map(|icon| Arc::new(icon.to_rgba8()))
}

/// Session facts resolved before the window starts.
pub struct WindowSetup {
    /// Startup lifecycle state.
    pub state: AppState,
    /// Loaded user configuration.
    pub config: Config,
    /// Config directory for `config.toml`.
    pub config_dir: PathBuf,
    /// Verified model directory.
    pub model_dir: PathBuf,
    /// Base URL for the model download.
    pub base_url: String,
}

/// Starts the GPUI application with the single record window.
///
/// # Errors
///
/// Returns an error when the window cannot be opened.
pub fn run(setup: WindowSetup) -> anyhow::Result<()> {
    let open_error: Arc<Mutex<Option<anyhow::Error>>> = Arc::new(Mutex::new(None));
    let error_slot = Arc::clone(&open_error);
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            // Capture the focused target before our window opens so Windows
            // and macOS never remember murlyka itself.
            let focus_return = FocusReturn::capture();
            let terminal_target = focus_return.is_terminal();
            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("мурлыка".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                focus: true,
                show: true,
                kind: WindowKind::PopUp,
                app_id: Some("murlyka".into()),
                window_decorations: Some(WindowDecorations::Client),
                icon: window_icon(),
                ..Default::default()
            };
            let opening = cx.open_window(options, move |window, cx| {
                #[cfg(target_os = "macos")]
                window.set_native_titlebar_visibility(false);
                let view = cx.new(|cx| SessionView::new(cx, setup, focus_return, terminal_target));
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
                view.update(cx, |view, cx| {
                    view.start_ticker(window, cx);
                    view.start_initial(window, cx);
                });
                window
                    .observe_window_appearance(|_, cx| cx.refresh_windows())
                    .detach();
                view
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    if let Ok(mut slot) = error_slot.lock() {
                        *slot = Some(error);
                    }
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
    let error = open_error.lock().ok().and_then(|mut slot| slot.take());
    match error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Download thread events delivered to the window.
enum DownloadEvent {
    /// Cumulative progress in bytes.
    Progress {
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    /// Every model file is downloaded and verified.
    Finished,
    /// Download or verification failed.
    Failed,
}

/// Live capture and recognition engine owned while recording or finalizing.
struct Runtime {
    capture: Option<Capture>,
    commands: Option<mpsc::Sender<EngineCommand>>,
    events: Option<mpsc::Receiver<EngineEvent>>,
    stop: Arc<AtomicBool>,
}

/// Root GPUI view of the record window.
struct SessionView {
    session: Session,
    initial_effects: Vec<Effect>,
    focus_handle: FocusHandle,
    focus_return: Option<FocusReturn>,
    terminal_target: bool,
    fonts: Fonts,
    config_dir: PathBuf,
    model_dir: PathBuf,
    base_url: String,
    intro_seen: bool,
    microphone: Option<String>,
    paste_shortcut: PasteShortcut,
    wayland: bool,
    wayland_restore_token: Option<String>,
    devices: Vec<InputDevice>,
    download_rx: Option<mpsc::Receiver<DownloadEvent>>,
    runtime: Option<Runtime>,
    record_started: Option<Instant>,
    timer_secs: u64,
    hint_deadline: Option<Instant>,
    typing_deadline: Option<Instant>,
    initial_focus_done: bool,
    window_removed: bool,
    inserting_in_flight: bool,
    draft_scroll: ScrollHandle,
    draft_follow: DraftFollow,
    last_draft_tick: Option<Instant>,
    cat: CatAnimation,
    cat_pose: CatPose,
    last_cat_tick: Option<Instant>,
}

impl SessionView {
    fn new(
        cx: &mut Context<Self>,
        setup: WindowSetup,
        focus_return: FocusReturn,
        terminal_target: bool,
    ) -> Self {
        let WindowSetup {
            state,
            config,
            config_dir,
            model_dir,
            base_url,
        } = setup;
        let (session, initial_effects) = Session::new(state);
        let cat = CatAnimation::new();
        let cat_pose = cat.pose();
        let fonts = Fonts::resolve(&cx.text_system().all_font_names());
        let devices = if matches!(state, AppState::Record(_) | AppState::NoMic) {
            list_devices()
        } else {
            Vec::new()
        };
        Self {
            session,
            initial_effects,
            focus_handle: cx.focus_handle(),
            focus_return: Some(focus_return),
            terminal_target,
            fonts,
            config_dir,
            model_dir,
            base_url,
            intro_seen: config.intro_seen,
            microphone: config.microphone,
            paste_shortcut: config.paste_shortcut,
            wayland: cfg!(target_os = "linux") && wayland::is_wayland_session(),
            wayland_restore_token: config.wayland_restore_token,
            devices,
            download_rx: None,
            runtime: None,
            record_started: matches!(state, AppState::Record(_)).then(Instant::now),
            timer_secs: 0,
            hint_deadline: None,
            typing_deadline: None,
            initial_focus_done: false,
            window_removed: false,
            inserting_in_flight: false,
            draft_scroll: ScrollHandle::new(),
            draft_follow: DraftFollow::default(),
            last_draft_tick: None,
            cat,
            cat_pose,
            last_cat_tick: None,
        }
    }

    fn start_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                let keep_going = this
                    .update_in(cx, |view, window, cx| view.on_tick(window, cx))
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_initial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let effects = std::mem::take(&mut self.initial_effects);
        let exited = self.apply_effects(effects, window, cx);
        self.sync_hint();
        if !exited && !self.window_removed {
            cx.notify();
        }
    }

    fn on_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.window_removed {
            return false;
        }
        if !self.initial_focus_done {
            window.focus(&self.focus_handle, cx);
            self.initial_focus_done = focus::give_keyboard_focus(window);
        }
        let mut changed = false;

        let mut download_events = Vec::new();
        if let Some(receiver) = self.download_rx.take() {
            let mut disconnected = false;
            let mut terminal = false;
            loop {
                match receiver.try_recv() {
                    Ok(event) => {
                        terminal |=
                            matches!(event, DownloadEvent::Finished | DownloadEvent::Failed);
                        download_events.push(event);
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if disconnected {
                if !terminal && matches!(self.session.state(), AppState::Download { .. }) {
                    download_events.push(DownloadEvent::Failed);
                }
            } else {
                self.download_rx = Some(receiver);
            }
        }
        for event in download_events {
            if self.handle_download_event(event, window, cx) {
                return false;
            }
            changed = true;
        }

        let mut engine_events = Vec::new();
        let mut engine_disconnected = false;
        if let Some(runtime) = &self.runtime
            && let Some(receiver) = &runtime.events
        {
            loop {
                match receiver.try_recv() {
                    Ok(event) => engine_events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        engine_disconnected = true;
                        break;
                    }
                }
            }
        }
        let engine_terminal = engine_events
            .iter()
            .any(|event| matches!(event, EngineEvent::ModelFailed | EngineEvent::Final(_)));
        for event in engine_events {
            if self.handle_engine_event(event, window, cx) {
                return false;
            }
            changed = true;
        }

        if engine_disconnected && !engine_terminal && self.runtime.is_some() {
            let state = self.session.state();
            let exited = if matches!(state, AppState::Record(RecordPhase::Preparing)) {
                self.dispatch_event(SessionEvent::ModelFailed, window, cx)
            } else if matches!(state, AppState::Record(_) | AppState::Finalizing) {
                // The engine died after the model was ready; there is no final
                // text coming, so cancel instead of waiting forever.
                self.run_session(window, cx, |session| session.press(Key::Escape))
            } else {
                false
            };
            if exited {
                return false;
            }
            changed = true;
        }

        if self.window_removed {
            return false;
        }

        let capture_error = self
            .runtime
            .as_ref()
            .and_then(|runtime| runtime.capture.as_ref())
            .and_then(Capture::try_error);
        if let Some(error) = capture_error {
            eprintln!("murlyka: microphone capture: {error}");
            if self.dispatch_event(SessionEvent::NoMic, window, cx) {
                return false;
            }
            changed = true;
        }

        if let Some(deadline) = self.hint_deadline
            && Instant::now() >= deadline
        {
            self.hint_deadline = None;
            if self.dispatch_event(SessionEvent::HintExpired, window, cx) {
                return false;
            }
            changed = true;
        }

        if let Some(deadline) = self.typing_deadline
            && Instant::now() >= deadline
        {
            self.typing_deadline = None;
            if self.dispatch_event(SessionEvent::TypingPaused, window, cx) {
                return false;
            }
            changed = true;
        }

        if matches!(self.session.state(), AppState::Record(_))
            && let Some(started) = self.record_started
        {
            let secs = started.elapsed().as_secs();
            if secs != self.timer_secs {
                self.timer_secs = secs;
                changed = true;
            }
        }

        let phase = match self.display_state() {
            AppState::Record(_) => Some(FacePhase::Recording),
            AppState::Finalizing => Some(FacePhase::Finalizing),
            _ => None,
        };
        if let Some(phase) = phase {
            let now = Instant::now();
            let elapsed = self
                .last_cat_tick
                .map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
            self.last_cat_tick = Some(now);
            let voice_level = self
                .runtime
                .as_ref()
                .and_then(|runtime| runtime.capture.as_ref())
                .map_or(0.0, Capture::voice_level);
            self.cat_pose = self.cat.update(elapsed, phase, voice_level);
        } else {
            self.last_cat_tick = None;
        }

        let scroll_changed = self.advance_draft_scroll(Instant::now());
        let animating = matches!(
            self.display_state(),
            AppState::Record(_) | AppState::Finalizing
        );
        if changed || animating || scroll_changed {
            cx.notify();
        }
        !matches!(self.session.state(), AppState::Closed(_))
    }

    /// Advances the eased follow scroll one tick and returns whether the
    /// window needs a repaint.
    fn advance_draft_scroll(&mut self, now: Instant) -> bool {
        let elapsed = self
            .last_draft_tick
            .map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        self.last_draft_tick = Some(now);
        if !matches!(
            self.display_state(),
            AppState::Record(_) | AppState::Finalizing
        ) {
            return false;
        }
        if self.session.draft_is_empty() {
            let moved = reset_draft_scroll(&self.draft_scroll);
            let resumed = self.draft_follow.reset();
            return moved || resumed;
        }
        let offset = self.draft_scroll.offset();
        let max_offset = self.draft_scroll.max_offset();
        let offset_y = f32::from(offset.y);
        let max_offset_y = f32::from(max_offset.y);
        let resumed = self.draft_follow.settle(offset_y, max_offset_y);
        if !self.draft_follow.following() {
            return resumed;
        }
        let next_y = eased_follow_offset(offset_y, -max_offset_y, elapsed);
        let moved = next_y != offset_y;
        if moved {
            self.draft_scroll.set_offset(point(offset.x, px(next_y)));
        }
        resumed || moved
    }

    fn handle_download_event(
        &mut self,
        event: DownloadEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match event {
            DownloadEvent::Progress {
                downloaded_bytes,
                total_bytes,
            } => self.dispatch_event(
                SessionEvent::DownloadProgress {
                    downloaded_bytes,
                    total_bytes,
                },
                window,
                cx,
            ),
            DownloadEvent::Finished => self.dispatch_event(
                SessionEvent::DownloadFinished {
                    intro_seen: self.intro_seen,
                },
                window,
                cx,
            ),
            DownloadEvent::Failed => self.dispatch_event(SessionEvent::DownloadFailed, window, cx),
        }
    }

    fn handle_engine_event(
        &mut self,
        event: EngineEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match event {
            EngineEvent::ModelReady => self.dispatch_event(SessionEvent::ModelReady, window, cx),
            EngineEvent::ModelFailed => self.dispatch_event(SessionEvent::ModelFailed, window, cx),
            EngineEvent::Partial(text) => {
                self.dispatch_event(SessionEvent::Partial(text), window, cx)
            }
            EngineEvent::Final(text) => self.complete_final(text, window, cx),
        }
    }

    fn dispatch_event(
        &mut self,
        event: SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.run_session(window, cx, |session| session.event(event))
    }

    fn complete_final(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = self.session.state();
        let effects = self.session.event(SessionEvent::Final(text));
        let after = self.session.state();
        self.on_state_change(before, after);
        self.sync_hint();
        if !matches!(after, AppState::Record(_) | AppState::Finalizing) {
            self.stop_runtime();
        }
        let exited = self.apply_effects(effects, window, cx);
        if !exited && after == AppState::Inserting {
            self.attempt_insertion(window, cx);
        }
        if !exited && !self.window_removed {
            cx.notify();
        }
        exited
    }

    /// Prepares insertion with the session's final text on a background task.
    ///
    /// The window stays on the finalizing screen while the clipboard state and
    /// injector are prepared. A preparation failure keeps the window visible
    /// with the failure screen; success hides the window, restores focus and
    /// runs the timed paste task.
    fn attempt_insertion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.state() != AppState::Inserting || self.inserting_in_flight {
            return;
        }
        let Some(text) = self.session.final_text().map(str::to_owned) else {
            debug_assert!(false, "inserting state without final text");
            eprintln!("murlyka: inserting text: missing final text");
            self.session.insertion_failed(InsertError::PasteFailed);
            cx.notify();
            return;
        };
        self.inserting_in_flight = true;
        let context = InsertionContext {
            terminal: self.terminal_target,
            wayland: self.wayland,
            paste_shortcut: self.paste_shortcut,
            restore_token: self.wayland_restore_token.clone(),
            config_dir: self.config_dir.clone(),
        };
        cx.spawn_in(window, async move |this, cx| {
            let prepared = cx
                .background_executor()
                .spawn(async move { PreparedInsertion::prepare(&text, &context) })
                .await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.complete_preparation(prepared, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn complete_preparation(
        &mut self,
        prepared: Result<PreparedInsertion, InsertError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.inserting_in_flight = false;
        if self.window_removed || self.session.state() != AppState::Inserting {
            return;
        }
        match prepared {
            Ok(prepared) => {
                // The window is removed now, so the last-window quit policy
                // must not stop the event loop before the clipboard is restored.
                cx.set_quit_mode(QuitMode::Explicit);
                self.spawn_insertion(prepared, cx);
                self.close_window(window);
            }
            Err(error) => {
                self.refresh_restore_token();
                eprintln!("murlyka: inserting text: {error}");
                self.session.insertion_failed(error);
                cx.notify();
            }
        }
    }

    /// Reloads the portal restore token persisted by a failed preparation so a
    /// retry can reuse it without asking for permission again.
    fn refresh_restore_token(&mut self) {
        if self.wayland
            && let Ok(config) = config::load(&self.config_dir)
        {
            self.wayland_restore_token = config.wayland_restore_token;
        }
    }

    /// Runs the timed paste and restore sequence after the window is gone, then
    /// quits explicitly so the process lives until the clipboard owner is done.
    fn spawn_insertion(&self, prepared: PreparedInsertion, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            match prepared.finish(&executor).await {
                Ok(()) => {
                    let _ = this.update(cx, |view, _cx| view.session.insertion_done());
                }
                Err(error) => eprintln!("murlyka: inserting text: {error}"),
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    }

    fn run_session(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Session) -> Vec<Effect>,
    ) -> bool {
        let before = self.session.state();
        let effects = action(&mut self.session);
        let after = self.session.state();
        self.on_state_change(before, after);
        self.sync_hint();
        if !matches!(after, AppState::Record(_) | AppState::Finalizing) {
            self.stop_runtime();
        }
        let exited = self.apply_effects(effects, window, cx);
        if !exited && !self.window_removed {
            cx.notify();
        }
        exited
    }

    fn apply_effects(
        &mut self,
        effects: Vec<Effect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut exited = false;
        for effect in effects {
            match effect {
                Effect::StartDownload => {
                    self.download_rx = Some(spawn_download(
                        self.model_dir.clone(),
                        self.base_url.clone(),
                    ));
                }
                Effect::PersistIntro => {
                    if let Err(error) = config::mark_intro_seen(&self.config_dir) {
                        eprintln!("murlyka: saving config: {error:#}");
                    }
                    self.intro_seen = true;
                }
                Effect::StartRecording => self.start_recording(window, cx),
                Effect::FinishRecognition => self.finish_recording(),
                Effect::PersistMicrophone(device_id) => {
                    if let Err(error) = config::set_microphone(&self.config_dir, Some(&device_id)) {
                        eprintln!("murlyka: saving config: {error:#}");
                    }
                    self.microphone = Some(device_id);
                }
                Effect::PersistPasteShortcut(shortcut) => {
                    if let Err(error) = config::set_paste_shortcut(&self.config_dir, shortcut) {
                        eprintln!("murlyka: saving config: {error:#}");
                    }
                    self.paste_shortcut = shortcut;
                }
                Effect::RestartCapture => self.restart_capture(window, cx),
                Effect::Exit => {
                    self.stop_runtime();
                    self.close_window(window);
                    cx.quit();
                    exited = true;
                }
            }
        }
        exited
    }

    fn on_state_change(&mut self, before: AppState, after: AppState) {
        if before == after {
            return;
        }
        if !matches!(after, AppState::Record(_)) {
            self.typing_deadline = None;
        }
        if matches!(after, AppState::Record(_) | AppState::NoMic)
            && !matches!(before, AppState::Record(_) | AppState::NoMic)
        {
            self.refresh_devices();
        }
        if matches!(after, AppState::Record(RecordPhase::Preparing))
            && !matches!(before, AppState::Record(RecordPhase::Preparing))
        {
            self.record_started = Some(Instant::now());
            self.timer_secs = 0;
            self.cat = CatAnimation::new();
            self.cat_pose = self.cat.pose();
            self.last_cat_tick = None;
        }
        if matches!(before, AppState::Record(_))
            && matches!(after, AppState::Finalizing)
            && let Some(started) = self.record_started
        {
            self.timer_secs = started.elapsed().as_secs();
        }
    }

    fn sync_hint(&mut self) {
        if self.session.empty_hint() {
            if self.hint_deadline.is_none() {
                self.hint_deadline = Some(Instant::now() + HINT_DURATION);
            }
        } else {
            self.hint_deadline = None;
        }
    }

    fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_runtime();
        match self.begin_runtime() {
            Some(runtime) => self.runtime = Some(runtime),
            None => {
                self.dispatch_event(SessionEvent::NoMic, window, cx);
            }
        }
    }

    fn begin_runtime(&self) -> Option<Runtime> {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let audio_tx = command_tx.clone();
        let capture = match Capture::start(self.microphone.as_deref(), move |samples| {
            let _ = audio_tx.send(EngineCommand::Audio(samples.to_vec()));
        }) {
            Ok(capture) => capture,
            Err(error) => {
                eprintln!("murlyka: microphone capture: {error}");
                return None;
            }
        };
        drop(engine::spawn(
            self.model_dir.clone(),
            command_rx,
            event_tx,
            Arc::clone(&stop),
        ));
        Some(Runtime {
            capture: Some(capture),
            commands: Some(command_tx),
            events: Some(event_rx),
            stop,
        })
    }

    fn restart_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let commands = match self.runtime.as_mut() {
            Some(runtime) => {
                runtime.capture = None;
                runtime.commands.clone()
            }
            None => {
                self.start_recording(window, cx);
                return;
            }
        };
        let Some(commands) = commands else {
            self.stop_runtime();
            self.dispatch_event(SessionEvent::NoMic, window, cx);
            return;
        };
        let capture = Capture::start(self.microphone.as_deref(), move |samples| {
            let _ = commands.send(EngineCommand::Audio(samples.to_vec()));
        });
        match capture {
            Ok(capture) => {
                if let Some(runtime) = self.runtime.as_mut() {
                    runtime.capture = Some(capture);
                }
            }
            Err(error) => {
                eprintln!("murlyka: microphone capture: {error}");
                self.stop_runtime();
                self.dispatch_event(SessionEvent::NoMic, window, cx);
            }
        }
    }

    fn finish_recording(&mut self) {
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        runtime.capture = None;
        if let Some(commands) = runtime.commands.take() {
            let _ = commands.send(EngineCommand::Finish);
        }
    }

    fn stop_runtime(&mut self) {
        let Some(mut runtime) = self.runtime.take() else {
            return;
        };
        runtime.stop.store(true, Ordering::Relaxed);
        if let Some(commands) = runtime.commands.take() {
            let _ = commands.send(EngineCommand::Stop);
        }
        runtime.capture = None;
        runtime.events = None;
    }

    fn close_window(&mut self, window: &mut Window) {
        if self.window_removed {
            return;
        }
        self.window_removed = true;
        if let Some(focus_return) = self.focus_return.take() {
            focus_return.restore();
        }
        window.remove_window();
    }

    fn refocus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        let _ = focus::give_keyboard_focus(window);
    }

    fn handle_key(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let exited = self.run_session(window, cx, |session| session.press(key));
        if exited || self.window_removed {
            return;
        }
        if typing_edit_key(key) && self.session.partials_paused() {
            self.typing_deadline = Some(Instant::now() + TYPING_PAUSE);
        }
        if key == Key::Enter && self.session.empty_hint() {
            self.hint_deadline = Some(Instant::now() + HINT_DURATION);
        }
    }

    fn refresh_devices(&mut self) {
        self.devices = list_devices();
    }

    fn click_try(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, Session::try_start);
        self.finish_click(window, cx);
    }

    fn click_retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, Session::retry);
        self.finish_click(window, cx);
    }

    fn click_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, |session| session.press(Key::Escape));
        self.finish_click(window, cx);
    }

    fn click_retry_microphone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_devices();
        self.run_session(window, cx, Session::retry_microphone);
        self.finish_click(window, cx);
    }

    fn click_retry_insertion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session.retry_insertion();
        self.attempt_insertion(window, cx);
        self.finish_click(window, cx);
    }

    fn click_microphone_chip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.session.state(), AppState::Record(_) | AppState::NoMic)
            && !self.session.mic_popover_open()
        {
            self.refresh_devices();
        }
        self.run_session(window, cx, |session| {
            session.toggle_microphone_popover();
            Vec::new()
        });
        self.finish_click(window, cx);
    }

    fn click_choose_microphone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_devices();
        self.run_session(window, cx, |session| {
            session.open_microphone_popover();
            Vec::new()
        });
        self.finish_click(window, cx);
    }

    fn click_close_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, |session| {
            session.close_microphone_popover();
            Vec::new()
        });
        self.finish_click(window, cx);
    }

    fn click_microphone(&mut self, device_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, |session| session.choose_microphone(&device_id));
        self.finish_click(window, cx);
    }

    fn click_no_microphone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, Session::no_microphone);
        self.finish_click(window, cx);
    }

    fn click_paste_chip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, |session| {
            session.toggle_paste_popover();
            Vec::new()
        });
        self.finish_click(window, cx);
    }

    fn click_close_paste_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_session(window, cx, |session| {
            session.close_paste_popover();
            Vec::new()
        });
        self.finish_click(window, cx);
    }

    fn click_paste_shortcut(
        &mut self,
        shortcut: PasteShortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_session(window, cx, |session| {
            session.choose_paste_shortcut(shortcut)
        });
        self.finish_click(window, cx);
    }

    fn finish_click(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.window_removed {
            self.refocus(window, cx);
        }
    }

    fn render_window(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.render_header(theme);
        let body = self.render_body(theme, cx);
        let footer = self.render_footer(theme, cx);
        let popover = if self.session.mic_popover_open() {
            Some(self.render_popover(theme, cx))
        } else if self.session.paste_popover_open() {
            Some(self.render_paste_popover(theme, cx))
        } else {
            None
        };

        let mut root = div()
            .id("root")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.surface)
            .text_color(theme.text)
            .font_family(self.fonts.ui.clone())
            .border_1()
            .border_color(theme.border)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key(map_keystroke(&event.keystroke), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.refocus(window, cx);
                }),
            )
            .child(header)
            .child(body)
            .child(footer);
        if let Some(popover) = popover {
            root = root.child(popover);
        }
        root
    }

    fn render_header(&self, theme: &Theme) -> Div {
        let status = status_for(self.display_state(), self.shows_insert_failure());
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .pt(px(17.))
            .px(px(20.))
            .pb(px(9.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(icon("assets/brand-cat.svg", 17.0, theme.accent))
                    .child("мурлыка"),
            )
            .child(status_chip(status, theme, &self.fonts))
    }

    fn render_body(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let state = self.display_state();
        let screen = match state {
            AppState::Download {
                downloaded_bytes,
                total_bytes,
                failed: false,
            } => self.render_download_screen(downloaded_bytes, total_bytes, theme, cx),
            AppState::Download { failed: true, .. } | AppState::Error => {
                self.render_error_screen(theme, cx)
            }
            AppState::Welcome => self.render_welcome_screen(theme, cx),
            AppState::Record(_) | AppState::Finalizing => self.render_record_screen(theme, cx),
            AppState::NoMic => self.render_no_mic_screen(theme, cx),
            AppState::Inserting if self.shows_insert_failure() => {
                self.render_insert_error_screen(theme, cx)
            }
            AppState::Inserting | AppState::Closed(_) => div(),
        };
        div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .overflow_hidden()
            .child(screen)
    }

    fn render_download_screen(
        &self,
        downloaded_bytes: u64,
        total_bytes: u64,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let megabytes = download_megabytes(downloaded_bytes);
        let percent = download_percent(downloaded_bytes, total_bytes);
        let fraction = f32::from(u8::try_from(percent.min(100)).unwrap_or(100)) / 100.0;
        centered_view()
            .child(cat_art(124.0, theme).mb(px(6.)))
            .child(kicker("ПЕРВЫЙ ЗАПУСК", theme))
            .child(heading("Учусь слушать", theme, &self.fonts))
            .child(lead(
                "Скачиваю слух для распознавания: модель GigaAM-v4, 259 МБ. Один раз — дальше всё локально.",
                theme,
            ))
            .child(
                div()
                    .w_full()
                    .max_w(px(292.))
                    .mt(px(17.))
                    .child(
                        div()
                            .w_full()
                            .h(px(8.))
                            .rounded(px(99.))
                            .bg(theme.track)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h(relative(1.0))
                                    .w(relative(fraction))
                                    .rounded(px(99.))
                                    .bg(linear_gradient(
                                        90.,
                                        linear_color_stop(theme.accent, 0.0),
                                        linear_color_stop(theme.accent_strong, 1.0),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .mt(px(7.))
                            .text_size(px(11.5))
                            .text_color(theme.muted)
                            .child(format!("{megabytes} из {MODEL_SIZE_MEGABYTES} МБ"))
                            .child(format!("{percent}%")),
                    ),
            )
            .child(fine(
                "можно не смотреть — я мурлыкну, когда буду готова",
                theme,
                &self.fonts,
            ))
            .child(
                button_row().child(
                    button("Позже", false, theme, &self.fonts)
                        .id("download-later")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.click_later(window, cx);
                        })),
                ),
            )
    }

    fn render_welcome_screen(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        centered_view()
            .child(cat_art(100.0, theme).mb(px(2.)))
            .child(kicker("ЗНАКОМСТВО", theme))
            .child(heading("Давай познакомимся", theme, &self.fonts))
            .child(lead(WELCOME_LEAD, theme))
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .text_size(px(11.5))
                    .text_color(theme.muted)
                    .child(kbd_cap("Enter", theme, &self.fonts))
                    .child("— вставить ·")
                    .child(kbd_cap("Esc", theme, &self.fonts))
                    .child("— отмена"),
            )
            .child(
                button_row().child(
                    button("Попробовать", true, theme, &self.fonts)
                        .id("welcome-try")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.click_try(window, cx);
                        })),
                ),
            )
    }

    fn render_no_mic_screen(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        centered_view()
            .child(state_icon("assets/mic-off.svg", theme))
            .child(heading("Не слышу микрофон", theme, &self.fonts))
            .child(lead(
                "Проверь доступ в системе или выбери другой микрофон — я подожду.",
                theme,
            ))
            .child(
                button_row()
                    .child(
                        button("Выбрать микрофон", true, theme, &self.fonts)
                            .id("nomic-choose")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_choose_microphone(window, cx);
                            })),
                    )
                    .child(
                        button("Повторить", false, theme, &self.fonts)
                            .id("nomic-retry")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_retry_microphone(window, cx);
                            })),
                    ),
            )
    }

    fn render_error_screen(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        centered_view()
            .child(state_icon("assets/cloud-error.svg", theme))
            .child(heading("Слух не скачался", theme, &self.fonts))
            .child(lead(
                "Не удалось загрузить модель GigaAM-v4. Проверь соединение — и попробуем ещё раз.",
                theme,
            ))
            .child(
                button_row()
                    .child(
                        button("Попробовать снова", true, theme, &self.fonts)
                            .id("retry-download")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_retry(window, cx);
                            })),
                    )
                    .child(
                        button("Позже", false, theme, &self.fonts)
                            .id("error-later")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_later(window, cx);
                            })),
                    ),
            )
    }

    fn render_insert_error_screen(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        centered_view()
            .child(state_icon("assets/cloud-error.svg", theme))
            .child(heading("Не получилось вставить", theme, &self.fonts))
            .child(lead(
                "Проверь доступ к буферу обмена и разрешение на управление вводом (Accessibility / Input Monitoring на macOS) — и попробуем ещё раз.",
                theme,
            ))
            .child(
                button_row().child(
                    button("Попробовать снова", true, theme, &self.fonts)
                        .id("insert-retry")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.click_retry_insertion(window, cx);
                        })),
                ),
            )
    }

    fn shows_insert_failure(&self) -> bool {
        matches!(self.session.state(), AppState::Inserting) && self.session.insert_error().is_some()
    }

    /// State used for rendering: the window stays on the finalizing screen
    /// while insertion is prepared asynchronously.
    fn display_state(&self) -> AppState {
        match self.session.state() {
            AppState::Inserting if !self.shows_insert_failure() => AppState::Finalizing,
            state => state,
        }
    }

    fn render_record_screen(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let draft = self.session.draft();
        let has_draft = !draft.is_empty();
        let placeholder = if has_draft {
            None
        } else {
            let (text, hint) = empty_placeholder(self.session.empty_hint());
            Some((text, if hint { theme.rec } else { theme.muted_2 }, !hint))
        };
        let scroll_thumb = if has_draft {
            draft_scroll_thumb(&self.draft_scroll)
        } else {
            None
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(22.))
            .pt(px(5.))
            .pb(px(10.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted)
                    .child("ЧЕРНОВИК")
                    .child(
                        div()
                            .font_family(self.fonts.mono.clone())
                            .text_size(px(10.5))
                            .text_color(theme.muted)
                            .child(format_timer(self.timer_secs)),
                    ),
            )
            .child(self.render_cat_face(theme))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        div()
                            .id("draft-text")
                            .absolute()
                            .top(px(DRAFT_TEXT_TOP))
                            .left(px(0.))
                            .right(px(DRAFT_TEXT_RIGHT))
                            .bottom(px(DRAFT_TEXT_BOTTOM))
                            .overflow_y_scroll()
                            .track_scroll(&self.draft_scroll)
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                                // Positive delta scrolls toward the top; without
                                // overflow there is no position to hold.
                                let delta = event.delta.pixel_delta(window.line_height());
                                if this.draft_scroll.max_offset().y > px(0.)
                                    && this.draft_follow.wheel(f32::from(delta.y))
                                {
                                    cx.notify();
                                }
                            }))
                            .pb(px(DRAFT_TEXT_BOTTOM_PADDING))
                            .font_family(self.fonts.serif.clone())
                            .text_size(px(21.))
                            .line_height(relative(1.46))
                            .text_color(theme.text)
                            .child(draft),
                    )
                    .when_some(placeholder, |parent, (text, color, italic)| {
                        parent.child(
                            div()
                                .absolute()
                                .top(px(8.))
                                .left(px(0.))
                                .right(px(0.))
                                .font_family(self.fonts.serif.clone())
                                .text_size(px(21.))
                                .line_height(relative(1.46))
                                .text_center()
                                .text_color(color)
                                .when(italic, |placeholder| placeholder.italic())
                                .child(text),
                        )
                    })
                    .when_some(scroll_thumb, |parent, thumb| {
                        parent.child(
                            div()
                                .absolute()
                                .top(px(DRAFT_TEXT_TOP + thumb.top))
                                .right(px(0.))
                                .w(px(SCROLLBAR_WIDTH))
                                .h(px(thumb.height))
                                .rounded(px(SCROLLBAR_WIDTH / 2.0))
                                .bg(theme.border),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .mt(px(8.))
                    .text_size(px(11.))
                    .text_color(theme.muted)
                    .opacity(if has_draft { 1.0 } else { 0.55 })
                    .child(kbd_cap("Backspace", theme, &self.fonts))
                    .child(RECORD_HINT),
            )
    }

    fn render_cat_face(&self, theme: &Theme) -> Div {
        let unit = CAT_FACE_WIDTH / cat_face::VIEW_BOX.0;
        let mut face = div()
            .relative()
            .w(px(CAT_FACE_WIDTH))
            .h(px(CAT_FACE_HEIGHT));
        for layer in CAT_FACE_LAYERS {
            let pose = self
                .cat_pose
                .layer(layer.part, layer.alpha.value(&self.cat_pose));
            face = face.child(
                svg()
                    .path(layer.path)
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(CAT_FACE_WIDTH))
                    .h(px(CAT_FACE_HEIGHT))
                    .text_color(layer.ink.color(theme))
                    .with_transformation(
                        Transformation::default()
                            .with_translation(point(
                                px(pose.translate.0 * unit),
                                px(pose.translate.1 * unit),
                            ))
                            .with_rotation(radians(pose.rotate))
                            .with_scaling(size(pose.scale.0, pose.scale.1))
                            .with_alpha(pose.alpha),
                    ),
            );
        }
        div()
            .flex_none()
            .h(px(CAT_STAGE_HEIGHT))
            .mt(px(2.))
            .mb(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .child(face)
    }

    fn render_footer(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let state = self.session.state();
        let insert_failed = self.shows_insert_failure();
        let visible = matches!(state, AppState::Record(_) | AppState::NoMic) || insert_failed;
        let mut footer = div()
            .flex_none()
            .h(px(58.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pt(px(10.))
            .pr(px(14.))
            .pb(px(12.))
            .pl(px(15.));
        if !visible {
            return footer;
        }
        footer = footer.border_t_1().border_color(theme.border_soft);
        if insert_failed {
            footer = footer.child(div());
        } else {
            let mut left = div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(self.render_mic_chip(theme, cx));
            if paste_chip_visible(self.wayland, insert_failed) {
                left = left.child(self.render_paste_chip(theme, cx));
            }
            footer = footer.child(left);
        }
        let hints = if matches!(state, AppState::NoMic) || insert_failed {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(key_hint("Esc", "закрыть", theme, &self.fonts))
        } else {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(11.))
                .text_color(theme.muted)
                .child(key_hint("Enter", "вставить", theme, &self.fonts))
                .child(key_hint("Esc", "отмена", theme, &self.fonts))
        };
        footer.child(hints)
    }

    fn render_mic_chip(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let label = active_device_label(&self.devices, self.microphone.as_deref());
        div()
            .id("mic-chip")
            .cursor_pointer()
            .min_w(px(0.))
            .max_w(px(188.))
            .flex_shrink_1()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(9.))
            .text_size(px(12.))
            .text_color(theme.muted)
            .child(icon("assets/microphone.svg", 15.0, theme.muted))
            .child(
                div()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .truncate()
                    .child(label),
            )
            .child(icon("assets/chevron.svg", 12.0, theme.muted.opacity(0.65)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.click_microphone_chip(window, cx);
            }))
    }

    fn render_paste_chip(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("paste-chip")
            .cursor_pointer()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(9.))
            .text_size(px(12.))
            .text_color(theme.muted)
            .child(icon("assets/keyboard.svg", 15.0, theme.muted))
            .child(self.paste_shortcut.label())
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.click_paste_chip(window, cx);
            }))
    }

    fn render_popover(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let selected = active_device_id(&self.devices, self.microphone.as_deref());
        let mut list = div()
            .id("mic-list")
            .flex()
            .flex_col()
            .gap(px(3.))
            .max_h(px(252.))
            .overflow_y_scroll();
        for (index, device) in self.devices.iter().enumerate() {
            let is_selected = selected == Some(device.id.as_str());
            let device_id = device.id.clone();
            let row = div()
                .id(("mic-option", index))
                .cursor_pointer()
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(9.))
                .py(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(if is_selected {
                    theme.border_soft
                } else {
                    gpui::transparent_black()
                })
                .when(is_selected, |row| row.bg(theme.hover))
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(99.))
                        .border_1()
                        .border_color(if is_selected {
                            theme.accent_strong
                        } else {
                            theme.border
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_selected, |radio| {
                            radio.child(div().size(px(7.)).rounded(px(99.)).bg(theme.accent_strong))
                        }),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .child(device.label.clone()),
                        )
                        .when(device.is_default, |copy| {
                            copy.child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_2)
                                    .child("по умолчанию"),
                            )
                        }),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.click_microphone(device_id.clone(), window, cx);
                }));
            list = list.child(row);
        }

        div()
            .absolute()
            .left(px(14.))
            .bottom(px(56.))
            .w(px(278.))
            .p(px(12.))
            .rounded(px(16.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .mx(px(2.))
                    .mb(px(8.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted)
                    .child("ОТКУДА СЛУШАТЬ?")
                    .child(
                        div()
                            .id("mic-close")
                            .cursor_pointer()
                            .size(px(24.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.))
                            .line_height(relative(1.0))
                            .text_color(theme.muted)
                            .child("×")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_close_popover(window, cx);
                            })),
                    ),
            )
            .child(list)
            .child(
                div()
                    .id("mic-none")
                    .cursor_pointer()
                    .w_full()
                    .mt(px(7.))
                    .pt(px(6.))
                    .px(px(4.))
                    .pb(px(2.))
                    .text_size(px(11.5))
                    .text_color(theme.muted)
                    .underline()
                    .child("Не вижу микрофон")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.click_no_microphone(window, cx);
                    })),
            )
    }

    fn render_paste_popover(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let mut list = div().id("paste-list").flex().flex_col().gap(px(3.));
        for (index, (shortcut, caption)) in [
            (PasteShortcut::CtrlV, "окна"),
            (PasteShortcut::CtrlShiftV, "терминалы"),
        ]
        .into_iter()
        .enumerate()
        {
            let is_selected = self.paste_shortcut == shortcut;
            let row = div()
                .id(("paste-option", index))
                .cursor_pointer()
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(9.))
                .py(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(if is_selected {
                    theme.border_soft
                } else {
                    gpui::transparent_black()
                })
                .when(is_selected, |row| row.bg(theme.hover))
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(99.))
                        .border_1()
                        .border_color(if is_selected {
                            theme.accent_strong
                        } else {
                            theme.border
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_selected, |radio| {
                            radio.child(div().size(px(7.)).rounded(px(99.)).bg(theme.accent_strong))
                        }),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .text_size(px(12.5))
                        .text_color(theme.text)
                        .child(format!("{} — {caption}", shortcut.label())),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.click_paste_shortcut(shortcut, window, cx);
                }));
            list = list.child(row);
        }

        div()
            .absolute()
            .left(px(14.))
            .bottom(px(56.))
            .w(px(278.))
            .p(px(12.))
            .rounded(px(16.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .mx(px(2.))
                    .mb(px(8.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted)
                    .child("КАК ВСТАВЛЯТЬ")
                    .child(
                        div()
                            .id("paste-close")
                            .cursor_pointer()
                            .size(px(24.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.))
                            .line_height(relative(1.0))
                            .text_color(theme.muted)
                            .child("×")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.click_close_paste_popover(window, cx);
                            })),
                    ),
            )
            .child(list)
    }
}

impl Render for SessionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_appearance(window.appearance());
        if matches!(self.session.state(), AppState::Closed(_)) || self.window_removed {
            div().size_full().bg(theme.surface).into_any_element()
        } else {
            self.render_window(&theme, cx).into_any_element()
        }
    }
}

fn list_devices() -> Vec<InputDevice> {
    match audio::list_input_devices() {
        Ok(devices) => devices,
        Err(error) => {
            eprintln!("murlyka: listing microphones: {error}");
            Vec::new()
        }
    }
}

/// The paste-shortcut chip shows only in Wayland sessions and never on the
/// insertion failure footer.
fn paste_chip_visible(wayland: bool, insert_failed: bool) -> bool {
    wayland && !insert_failed
}

/// Sticky end-follow state of the live draft scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DraftFollow {
    following: bool,
}

impl Default for DraftFollow {
    fn default() -> Self {
        Self { following: true }
    }
}

impl DraftFollow {
    /// Pauses following on an upward wheel gesture; returns whether it changed.
    fn wheel(&mut self, delta_y: f32) -> bool {
        let changed = delta_y > 0.0 && self.following;
        if changed {
            self.following = false;
        }
        changed
    }

    /// Resumes following once the scroll offset returns to the draft end.
    fn settle(&mut self, offset_y: f32, max_offset_y: f32) -> bool {
        let changed = !self.following && draft_at_end(offset_y, max_offset_y);
        if changed {
            self.following = true;
        }
        changed
    }

    /// Restores following when the draft becomes empty.
    fn reset(&mut self) -> bool {
        let changed = !self.following;
        self.following = true;
        changed
    }

    fn following(&self) -> bool {
        self.following
    }
}

/// Whether the scroll offset is within one pixel of the draft end.
fn draft_at_end(offset_y: f32, max_offset_y: f32) -> bool {
    (offset_y + max_offset_y).abs() <= DRAFT_END_TOLERANCE
}

/// Moves the scroll offset toward the target with an exponential ease.
fn eased_follow_offset(current: f32, target: f32, elapsed: Duration) -> f32 {
    let remaining = target - current;
    if remaining.abs() < DRAFT_FOLLOW_SNAP {
        return target;
    }
    let alpha = 1.0 - (-elapsed.as_secs_f32() / DRAFT_FOLLOW_TIME_CONSTANT.as_secs_f32()).exp();
    let next = current + remaining * alpha;
    if (target - next).abs() < DRAFT_FOLLOW_SNAP {
        target
    } else {
        next
    }
}

/// Scrollbar thumb position and height in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScrollThumb {
    top: f32,
    height: f32,
}

/// Computes the scrollbar thumb for the draft viewport, hiding it when the
/// draft fits without overflow.
fn scrollbar_thumb(viewport_height: f32, offset_y: f32, max_offset_y: f32) -> Option<ScrollThumb> {
    if viewport_height <= 0.0 || max_offset_y <= 0.0 {
        return None;
    }
    let content_height = viewport_height + max_offset_y;
    let min_height = SCROLLBAR_MIN_THUMB.min(viewport_height);
    let height =
        (viewport_height * viewport_height / content_height).clamp(min_height, viewport_height);
    let progress = (-offset_y / max_offset_y).clamp(0.0, 1.0);
    Some(ScrollThumb {
        top: progress * (viewport_height - height),
        height,
    })
}

fn draft_scroll_thumb(handle: &ScrollHandle) -> Option<ScrollThumb> {
    scrollbar_thumb(
        f32::from(handle.bounds().size.height),
        f32::from(handle.offset().y),
        f32::from(handle.max_offset().y),
    )
}

/// Moves the draft scroll to the top; returns whether it moved.
fn reset_draft_scroll(handle: &ScrollHandle) -> bool {
    let zero = point(px(0.), px(0.));
    if handle.offset() == zero {
        false
    } else {
        handle.set_offset(zero);
        true
    }
}

/// Status chip copy and dot tone for a lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Status {
    text: &'static str,
    tone: Tone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Load,
    Rec,
    Done,
    Error,
}

fn status_for(state: AppState, insert_failed: bool) -> Status {
    match state {
        AppState::Download { failed: false, .. } => Status {
            text: "учусь слушать",
            tone: Tone::Load,
        },
        AppState::Download { failed: true, .. } | AppState::Error => Status {
            text: "осечка",
            tone: Tone::Error,
        },
        AppState::Welcome => Status {
            text: "знакомимся",
            tone: Tone::Done,
        },
        AppState::Record(_) => Status {
            text: "слушаю",
            tone: Tone::Rec,
        },
        AppState::Finalizing => Status {
            text: "собираю слова…",
            tone: Tone::Load,
        },
        AppState::NoMic => Status {
            text: "тишина",
            tone: Tone::Error,
        },
        AppState::Inserting if insert_failed => Status {
            text: "осечка",
            tone: Tone::Error,
        },
        AppState::Inserting | AppState::Closed(_) => Status {
            text: "",
            tone: Tone::Done,
        },
    }
}

/// Copy and whether it is the transient empty-draft hint for an empty record
/// draft.
fn empty_placeholder(empty_hint: bool) -> (&'static str, bool) {
    if empty_hint {
        ("пока пусто — скажи что-нибудь…", true)
    } else {
        ("скажи что-нибудь…", false)
    }
}

fn status_chip(status: Status, theme: &Theme, fonts: &Fonts) -> Div {
    let dot_color = match status.tone {
        Tone::Load => theme.warm,
        Tone::Rec | Tone::Error => theme.rec,
        Tone::Done => theme.accent_strong,
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(4.))
        .rounded(px(999.))
        .border_1()
        .border_color(theme.border_soft)
        .bg(theme.chip)
        .text_color(theme.muted)
        .text_size(px(11.5))
        .line_height(relative(1.2))
        .font_family(fonts.ui.clone())
        .child(div().size(px(7.)).rounded(px(999.)).bg(dot_color))
        .child(status.text)
}

fn centered_view() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_center()
        .px(px(22.))
        .pt(px(3.))
        .pb(px(16.))
}

fn kicker(text: &'static str, theme: &Theme) -> Div {
    div()
        .mb(px(7.))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted_2)
        .child(text)
}

fn heading(text: &'static str, theme: &Theme, fonts: &Fonts) -> Div {
    div()
        .mb(px(8.))
        .font_family(fonts.serif.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(24.))
        .line_height(relative(1.18))
        .text_color(theme.text)
        .child(text)
}

fn lead(text: &'static str, theme: &Theme) -> Div {
    div()
        .max_w(px(305.))
        .text_size(px(13.5))
        .line_height(relative(1.5))
        .text_color(theme.muted)
        .child(text)
}

fn fine(text: &'static str, theme: &Theme, fonts: &Fonts) -> Div {
    div()
        .mt(px(15.))
        .font_family(fonts.serif.clone())
        .italic()
        .text_size(px(12.))
        .line_height(relative(1.45))
        .text_color(theme.muted_2)
        .child(text)
}

fn button_row() -> Div {
    div()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(8.))
        .mt(px(16.))
}

fn button(label: &'static str, primary: bool, theme: &Theme, fonts: &Fonts) -> Div {
    let base = div()
        .flex()
        .items_center()
        .justify_center()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(10.))
        .border_1()
        .cursor_pointer()
        .text_size(px(12.5))
        .line_height(relative(1.2))
        .font_family(fonts.ui.clone())
        .child(label);
    if primary {
        base.bg(theme.accent_strong)
            .border_color(theme.accent_strong)
            .text_color(theme.on_accent)
    } else {
        base.border_color(theme.border).text_color(theme.text_soft)
    }
}

fn kbd_cap(label: &'static str, theme: &Theme, fonts: &Fonts) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(20.))
        .px(px(5.))
        .py(px(1.))
        .border_1()
        .border_color(theme.border)
        .rounded(px(5.))
        .bg(theme.key_bg)
        .text_color(theme.text_soft)
        .font_family(fonts.mono.clone())
        .text_size(px(10.))
        .line_height(relative(1.45))
        .child(label)
}

fn key_hint(cap: &'static str, label: &'static str, theme: &Theme, fonts: &Fonts) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(kbd_cap(cap, theme, fonts))
        .child(div().child(label))
}

fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg().path(path).w(px(size)).h(px(size)).text_color(color)
}

fn cat_art(width: f32, theme: &Theme) -> Div {
    let height = width * 104.0 / 160.0;
    let layer = |path: &'static str, color: Hsla| {
        svg()
            .path(path)
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(width))
            .h(px(height))
            .text_color(color)
    };
    div()
        .relative()
        .w(px(width))
        .h(px(height))
        .child(layer("assets/cat-shadow.svg", theme.cat_shadow))
        .child(layer("assets/cat-fill.svg", theme.cat_fill))
        .child(layer("assets/cat-ear.svg", theme.cat_ear))
        .child(layer("assets/cat-line.svg", theme.cat_line))
        .child(layer("assets/cat-muted.svg", theme.cat_line.opacity(0.55)))
}

fn state_icon(path: &'static str, theme: &Theme) -> Div {
    div()
        .size(px(60.))
        .rounded(px(999.))
        .flex()
        .items_center()
        .justify_center()
        .mb(px(15.))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.border_soft)
        .child(icon(path, 26.0, theme.accent_strong))
}

fn format_timer(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn active_device_label(devices: &[InputDevice], microphone: Option<&str>) -> String {
    if let Some(stored) = microphone
        && let Some(device) = devices.iter().find(|device| device.id == stored)
    {
        return device.label.clone();
    }
    if let Some(default) = devices.iter().find(|device| device.is_default) {
        return default.label.clone();
    }
    if let Some(device) = devices.first() {
        return device.label.clone();
    }
    "микрофон".to_owned()
}

fn active_device_id<'a>(devices: &'a [InputDevice], microphone: Option<&str>) -> Option<&'a str> {
    if let Some(stored) = microphone
        && let Some(device) = devices.iter().find(|device| device.id == stored)
    {
        return Some(device.id.as_str());
    }
    devices
        .iter()
        .find(|device| device.is_default)
        .or_else(|| devices.first())
        .map(|device| device.id.as_str())
}

fn spawn_download(model_dir: PathBuf, base_url: String) -> mpsc::Receiver<DownloadEvent> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let progress_sender = sender.clone();
        let mut last_percent = None;
        let result = model_store::ensure_model(
            &model::GIGAAM_V4_RNNT_640MS,
            &model_dir,
            &base_url,
            |downloaded_bytes, total_bytes| {
                let percent = download_percent(downloaded_bytes, total_bytes);
                if last_percent != Some(percent) {
                    last_percent = Some(percent);
                    let _ = progress_sender.send(DownloadEvent::Progress {
                        downloaded_bytes,
                        total_bytes,
                    });
                }
            },
        );
        let event = match result {
            Ok(()) => DownloadEvent::Finished,
            Err(error) => {
                eprintln!("murlyka: downloading the speech model: {error:#}");
                DownloadEvent::Failed
            }
        };
        let _ = sender.send(event);
    });
    receiver
}

/// Whether a key is a typing edit that resets the typing-pause deadline.
fn typing_edit_key(key: Key) -> bool {
    matches!(key, Key::Char(_) | Key::Backspace)
}

fn map_keystroke(keystroke: &gpui::Keystroke) -> Key {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform {
        return Key::Other;
    }
    match keystroke.key.as_str() {
        "enter" => Key::Enter,
        "space" => Key::Char(' '),
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        _ => {
            let typed = match keystroke.key_char.as_deref() {
                Some(text) if !text.is_empty() => Some(text),
                _ if keystroke.key.len() == 1 && keystroke.key.is_ascii() => {
                    Some(keystroke.key.as_str())
                }
                _ => None,
            };
            match typed.and_then(single_char) {
                Some(ch) if !ch.is_control() => Key::Char(ch),
                _ => Key::Other,
            }
        }
    }
}

fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use gpui::{Keystroke, Modifiers};

    use super::*;

    fn stroke(key: &str, key_char: Option<&str>) -> Keystroke {
        Keystroke {
            key: key.to_owned(),
            key_char: key_char.map(str::to_owned),
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn embedded_window_icon_decodes_to_transparent_256_png() {
        let icon = window_icon().expect("embedded window icon decodes");
        assert_eq!(icon.dimensions(), (256, 256));
        assert_eq!(icon.get_pixel(0, 0).0[3], 0);
        assert_eq!(icon.get_pixel(128, 128).0[3], 255);
    }

    fn device(id: &str, label: &str, is_default: bool) -> InputDevice {
        InputDevice {
            id: id.to_owned(),
            name: label.to_owned(),
            label: label.to_owned(),
            is_default,
        }
    }

    #[test]
    fn maps_named_keys_and_printable_characters_in_us_and_ru_layouts() {
        assert_eq!(map_keystroke(&stroke("enter", None)), Key::Enter);
        assert_eq!(map_keystroke(&stroke("space", Some(" "))), Key::Char(' '));
        assert_eq!(map_keystroke(&stroke("escape", None)), Key::Escape);
        assert_eq!(map_keystroke(&stroke("backspace", None)), Key::Backspace);

        assert_eq!(map_keystroke(&stroke("a", Some("a"))), Key::Char('a'));
        assert_eq!(map_keystroke(&stroke("a", Some("A"))), Key::Char('A'));
        assert_eq!(
            map_keystroke(&stroke("cyrillic_ef", Some("Ф"))),
            Key::Char('Ф')
        );
        assert_eq!(
            map_keystroke(&stroke("cyrillic_a", Some("ф"))),
            Key::Char('ф')
        );
        assert_eq!(map_keystroke(&stroke("1", Some("1"))), Key::Char('1'));
        assert_eq!(map_keystroke(&stroke("a", None)), Key::Char('a'));

        for sign in ['.', ',', '!', '?', ';', ':'] {
            let sign_text = sign.to_string();
            assert_eq!(
                map_keystroke(&stroke(&sign_text, Some(&sign_text))),
                Key::Char(sign),
                "typed sign {sign:?}"
            );
            assert_eq!(
                map_keystroke(&stroke(&sign_text, None)),
                Key::Char(sign),
                "fallback sign {sign:?}"
            );
        }

        assert_eq!(map_keystroke(&stroke("cyrillic_ef", None)), Key::Other);
        assert_eq!(map_keystroke(&stroke("f1", None)), Key::Other);
        assert_eq!(map_keystroke(&stroke("tab", Some("\t"))), Key::Other);
        assert_eq!(map_keystroke(&stroke("a", Some("\u{1}"))), Key::Other);
        assert_eq!(
            map_keystroke(&stroke("a", Some("ab"))),
            Key::Other,
            "multi-character composition is ignored"
        );
    }

    #[test]
    fn modifiers_ignore_shortcuts_and_allow_shift() {
        for modifier in ["control", "alt", "platform"] {
            let mut keystroke = stroke("a", Some("a"));
            match modifier {
                "control" => keystroke.modifiers.control = true,
                "alt" => keystroke.modifiers.alt = true,
                _ => keystroke.modifiers.platform = true,
            }
            assert_eq!(map_keystroke(&keystroke), Key::Other, "modifier {modifier}");
        }
        let mut shifted = stroke("a", Some("A"));
        shifted.modifiers.shift = true;
        assert_eq!(map_keystroke(&shifted), Key::Char('A'));

        let mut shifted_space = stroke("space", Some(" "));
        shifted_space.modifiers.shift = true;
        assert_eq!(map_keystroke(&shifted_space), Key::Char(' '));

        let mut ctrl_space = stroke("space", Some(" "));
        ctrl_space.modifiers.control = true;
        assert_eq!(map_keystroke(&ctrl_space), Key::Other);
    }

    #[test]
    fn typing_pause_is_configured_and_reset_only_by_typing_keys() {
        assert_eq!(TYPING_PAUSE, Duration::from_millis(800));
        assert!(typing_edit_key(Key::Backspace));
        assert!(typing_edit_key(Key::Char('a')));
        assert!(typing_edit_key(Key::Char(' ')));
        assert!(!typing_edit_key(Key::Enter));
        assert!(!typing_edit_key(Key::Escape));
        assert!(!typing_edit_key(Key::Other));
    }

    #[test]
    fn free_typing_copy_matches_spec() {
        assert_eq!(RECORD_HINT, "стереть · печатай, что не выговорить");
        assert_eq!(
            WELCOME_LEAD,
            "Привет! Это Мурлыка — я слушаю тебя и бережно записываю каждое слово, а что не выговорить — можно напечатать: я не перестану слушать."
        );
    }

    #[test]
    fn active_microphone_prefers_stored_then_default_then_first() {
        let devices = [
            device("a", "Mic A", false),
            device("b", "Mic B", true),
            device("c", "Mic C", false),
        ];
        assert_eq!(active_device_label(&devices, Some("c")), "Mic C");
        assert_eq!(active_device_label(&devices, Some("gone")), "Mic B");
        assert_eq!(active_device_label(&devices, None), "Mic B");
        assert_eq!(active_device_label(&[], None), "микрофон");

        assert_eq!(active_device_id(&devices, Some("c")), Some("c"));
        assert_eq!(active_device_id(&devices, Some("gone")), Some("b"));
        assert_eq!(active_device_id(&devices, None), Some("b"));
        assert_eq!(active_device_id(&[], None), None);
    }

    #[test]
    fn timer_formats_minutes_and_seconds() {
        assert_eq!(format_timer(0), "00:00");
        assert_eq!(format_timer(9), "00:09");
        assert_eq!(format_timer(61), "01:01");
        assert_eq!(format_timer(6_000), "100:00");
    }

    #[test]
    fn cat_face_layers_are_embedded_and_unique() {
        let assets = crate::assets::Assets;
        for layer in CAT_FACE_LAYERS {
            let loaded = gpui::AssetSource::load(&assets, layer.path)
                .expect("asset load succeeds")
                .expect("cat face layer is embedded");
            assert!(!loaded.is_empty(), "layer {}", layer.path);
        }
        let mut paths: Vec<&str> = CAT_FACE_LAYERS.iter().map(|layer| layer.path).collect();
        let count = paths.len();
        paths.sort_unstable();
        paths.dedup();
        assert_eq!(paths.len(), count, "layer paths must be unique");
    }

    #[test]
    fn record_screen_copy_never_shows_waking_up() {
        for phase in [RecordPhase::Preparing, RecordPhase::Listening] {
            let status = status_for(AppState::Record(phase), false);
            assert_eq!(
                status,
                Status {
                    text: "слушаю",
                    tone: Tone::Rec,
                }
            );
        }
        assert_eq!(empty_placeholder(false), ("скажи что-нибудь…", false));
        assert_eq!(
            empty_placeholder(true),
            ("пока пусто — скажи что-нибудь…", true)
        );
        let record_copy = [
            status_for(AppState::Record(RecordPhase::Preparing), false).text,
            status_for(AppState::Record(RecordPhase::Listening), false).text,
            status_for(AppState::Finalizing, false).text,
            empty_placeholder(false).0,
            empty_placeholder(true).0,
        ];
        for text in record_copy {
            assert!(
                !text.contains("просыпаюсь"),
                "record copy must not say {text:?}"
            );
        }
    }

    #[test]
    fn paste_chip_is_shown_only_in_wayland_and_not_on_failure() {
        assert!(paste_chip_visible(true, false));
        assert!(!paste_chip_visible(false, false));
        assert!(!paste_chip_visible(true, true));
        assert!(!paste_chip_visible(false, true));
    }

    #[test]
    fn draft_follow_pauses_on_wheel_up_and_resumes_at_end() {
        let mut follow = DraftFollow::default();
        assert!(follow.following());
        assert!(!follow.wheel(-24.0));
        assert!(follow.following());
        assert!(follow.wheel(24.0));
        assert!(!follow.following());
        assert!(!follow.wheel(-24.0));
        assert!(!follow.wheel(24.0));
        assert!(!follow.settle(-250.0, 400.0));
        assert!(!follow.following());
        assert!(follow.settle(-399.5, 400.0));
        assert!(follow.following());
        assert!(!follow.settle(-399.5, 400.0));
    }

    #[test]
    fn empty_draft_resets_scroll_to_top_and_follows_again() {
        let handle = ScrollHandle::new();
        handle.set_offset(point(px(0.), px(-120.)));
        let mut follow = DraftFollow::default();
        assert!(follow.wheel(12.0));
        assert!(reset_draft_scroll(&handle));
        assert_eq!(handle.offset(), point(px(0.), px(0.)));
        assert!(follow.reset());
        assert!(follow.following());
        assert!(!reset_draft_scroll(&handle));
        assert!(!follow.reset());
    }

    #[test]
    fn draft_end_tolerance_is_one_pixel() {
        assert!(draft_at_end(0.0, 0.0));
        assert!(draft_at_end(-400.0, 400.0));
        assert!(draft_at_end(-399.0, 400.0));
        assert!(!draft_at_end(-398.9, 400.0));
        assert!(!draft_at_end(0.0, 10.0));
    }

    #[test]
    fn eased_follow_converges_and_snaps() {
        let target = -240.0;
        let step = Duration::from_millis(33);
        let mut offset = 0.0_f32;
        let mut steps = 0;
        while offset != target {
            let next = eased_follow_offset(offset, target, step);
            assert!(next < offset && next >= target);
            offset = next;
            steps += 1;
            assert!(steps < 60, "follow did not converge in 60 ticks");
        }
        assert!(steps > 1);
        assert_eq!(eased_follow_offset(target, target, step), target);
        assert_eq!(eased_follow_offset(target + 0.4, target, step), target);
        assert_eq!(eased_follow_offset(target - 0.4, target, step), target);
        assert_eq!(eased_follow_offset(0.0, 0.4, step), 0.4);

        let short = eased_follow_offset(0.0, 10.0, Duration::from_millis(33));
        let long = eased_follow_offset(0.0, 10.0, Duration::from_millis(66));
        assert!(short > 0.0 && short < 10.0);
        assert!(long > short && long < 10.0);
        assert_eq!(
            eased_follow_offset(0.0, 10.0, Duration::ZERO),
            0.0,
            "zero elapsed time must not move the offset"
        );

        let shrinking = eased_follow_offset(-300.0, -200.0, step);
        assert!(shrinking > -300.0 && shrinking < -200.0);
    }

    #[test]
    fn scrollbar_thumb_hides_without_overflow_and_clamps_to_minimum() {
        assert_eq!(scrollbar_thumb(220.0, 0.0, 0.0), None);
        assert_eq!(scrollbar_thumb(0.0, -10.0, 10.0), None);

        let content_height = 220.0 + 110.0;
        let expected_height = 220.0 * 220.0 / content_height;
        let top = scrollbar_thumb(220.0, 0.0, 110.0).expect("thumb when draft overflows");
        assert!((top.height - expected_height).abs() < 0.001);
        assert_eq!(top.top, 0.0);

        let middle = scrollbar_thumb(220.0, -55.0, 110.0).expect("thumb in the middle");
        assert!((middle.top - (220.0 - expected_height) / 2.0).abs() < 0.001);

        let bottom = scrollbar_thumb(220.0, -110.0, 110.0).expect("thumb at the draft end");
        assert!((bottom.top - (220.0 - expected_height)).abs() < 0.001);

        let clamped = scrollbar_thumb(220.0, -10_000.0, 10_000.0).expect("clamped thumb");
        assert_eq!(clamped.height, SCROLLBAR_MIN_THUMB);
        assert!((clamped.top - (220.0 - SCROLLBAR_MIN_THUMB)).abs() < 0.001);

        let tiny = scrollbar_thumb(10.0, -100.0, 100.0).expect("thumb in a tiny viewport");
        assert_eq!(tiny.height, 10.0);
        assert_eq!(tiny.top, 0.0);

        let above_top = scrollbar_thumb(220.0, 40.0, 110.0).expect("clamped to the top");
        assert_eq!(above_top.top, 0.0);
    }
}
