//! Mirrors the app's own egui view into the SteamVR compositor.
use crate::{egui, App};
use eframe::glow::{self, HasContext};
use libloading::Library;
use std::{
    ffi::c_void,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex},
    time::{Duration, Instant},
};

pub(crate) static VR_LOCK: Mutex<()> = Mutex::new(());
pub(crate) static OVERLAY_OWNS_VR: AtomicBool = AtomicBool::new(false);
const PANEL: [u32; 2] = [960, 700];
const INTRO: [u32; 2] = [1260, 930];
const INTRO_PIXELS_PER_POINT: f32 = 3.0;
const PANEL_WIDTH_METERS: [f32; 3] = [1.90, 2.12, 2.34];
type Shutdown = unsafe extern "C" fn();
extern "C" {
    pub(crate) fn rr_server() -> i32;
    fn rr_create(api: *mut c_void, main: *mut u64, icon: *mut u64) -> i32;
    fn rr_destroy(api: *mut c_void, main: u64, icon: u64);
    fn rr_raw(api: *mut c_void, handle: u64, rgba: *const u8, w: u32, h: u32) -> i32;
    fn rr_texture(api: *mut c_void, handle: u64, id: u32) -> i32;
    fn rr_width(api: *mut c_void, handle: u64, width: f32) -> i32;
    fn rr_intro_tracking(api: *mut c_void) -> i32;
    fn rr_dashboard_open(api: *mut c_void) -> i32;
    fn rr_visible(api: *mut c_void, handle: u64) -> i32;
    fn rr_active(api: *mut c_void, main: u64) -> i32;
    fn rr_event(api: *mut c_void, main: u64, x: *mut f32, y: *mut f32, text: *mut u8) -> i32;
    fn rr_splash_create(api: *mut c_void, handle: *mut u64) -> i32;
    fn rr_splash_show(api: *mut c_void, handle: u64) -> i32;
    fn rr_splash_hide(api: *mut c_void, handle: u64);
}

struct Session {
    _lib: Library, stop: Shutdown, table: *mut c_void, system: *mut c_void,
    main: u64, icon: u64, splash: u64, attached: Instant, splash_started: Option<Instant>,
    splash_done: bool, splash_visibility_logged: bool, initialized: bool, width: Option<u8>, room_ready: Option<Instant>, dashboard_seen: bool,
}
impl Session {
    // All OpenVR calls and shutdown happen under VR_LOCK on the app thread.
    fn open() -> Option<Self> {
        unsafe {
            if rr_server() == 0 { return None; }
            let lib = Library::new(crate::battery::runtime_dll().ok()?).ok()?;
            let init = *lib.get::<unsafe extern "C" fn(*mut i32, i32) -> u32>(b"VR_InitInternal\0").ok()?;
            let stop = *lib.get::<Shutdown>(b"VR_ShutdownInternal\0").ok()?;
            let get = *lib.get::<unsafe extern "C" fn(*const u8, *mut i32) -> *mut c_void>(b"VR_GetGenericInterface\0").ok()?;
            let mut error = 0;
            init(&mut error, 2);
            if error != 0 { return None; }
            let table = get(c"FnTable:IVROverlay_029".as_ptr().cast(), &mut error);
            let overlay_error = error;
            let system = get(c"FnTable:IVRSystem_026".as_ptr().cast(), &mut error);
            let system = if error == 0 { system } else { std::ptr::null_mut() };
            let mut s = Self { _lib: lib, stop, table, system, main: 0, icon: 0, splash: 0,
                attached: Instant::now(), splash_started: None, splash_done: false, splash_visibility_logged: false, initialized: false, width: None, room_ready: None, dashboard_seen: false };
            if table.is_null() || overlay_error != 0 || rr_create(table, &mut s.main, &mut s.icon) != 0 { return None; }
            if rr_raw(table, s.icon, include_bytes!("icon.rgba").as_ptr(), 32, 32) != 0 { return None; }
            trace("dashboard created");
            OVERLAY_OWNS_VR.store(true, Ordering::Release);
            Some(s)
        }
    }

    fn stop_splash(&mut self) {
        unsafe { rr_splash_hide(self.table, self.splash); }
        self.splash = 0;
        self.splash_done = true;
        self.splash_started = None;
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if !self.table.is_null() {
                self.stop_splash();
                rr_destroy(self.table, self.main, self.icon);
            }
            (self.stop)();
        }
        OVERLAY_OWNS_VR.store(false, Ordering::Release);
    }
}

struct Target {
    gl: Arc<glow::Context>, painter: egui_glow::Painter,
    framebuffer: glow::Framebuffer, texture: glow::Texture,
    ctx: egui::Context, size: [u32; 2], raster_scale: f32,
}
impl Target {
    fn new(gl: Arc<glow::Context>, size: [u32; 2]) -> Result<Self, String> {
        Self::with_density(gl, size, 1.)
    }

    fn with_density(gl: Arc<glow::Context>, size: [u32; 2], raster_scale: f32) -> Result<Self, String> {
        unsafe {
            let mut painter = egui_glow::Painter::new(gl.clone(), "", None, false)
                .map_err(|e| e.to_string())?;
            let texture = match gl.create_texture() {
                Ok(t) => t, Err(e) => { painter.destroy(); return Err(e); }
            };
            let framebuffer = match gl.create_framebuffer() {
                Ok(f) => f, Err(e) => { gl.delete_texture(texture); painter.destroy(); return Err(e); }
            };
            let previous = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0] as i32, size[1] as i32,
                0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
            gl.bind_texture(glow::TEXTURE_2D, None);
            if !complete {
                gl.delete_framebuffer(framebuffer);
                gl.delete_texture(texture);
                painter.destroy();
                return Err("SteamVR framebuffer is incomplete".into());
            }
            let ctx = egui::Context::default();
            crate::surface::install_fonts(&ctx);
            Ok(Self { gl, painter, framebuffer, texture, ctx, size, raster_scale })
        }
    }

    fn render(&mut self, events: Vec<egui::Event>, draw: impl FnMut(&egui::Context)) -> egui::PlatformOutput {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO,
                egui::vec2(self.size[0] as f32, self.size[1] as f32)
                    / (self.raster_scale * self.ctx.zoom_factor()))),
            events,
            ..Default::default()
        };
        // Rasterize glyphs at the target density instead of enlarging a low-res
        // texture. The original logical layout, fade and logo path stay identical.
        if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(self.raster_scale);
        }
        let result = self.ctx.run(input, draw);
        let shapes = self.ctx.tessellate(result.shapes, result.pixels_per_point);
        unsafe {
            let previous = self.gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            self.painter.clear(self.size, [0.; 4]);
            self.painter.paint_and_update_textures(self.size, result.pixels_per_point, &shapes, &result.textures_delta);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
            self.gl.flush();
        }
        result.platform_output
    }

    fn destroy(mut self) {
        unsafe { self.gl.delete_framebuffer(self.framebuffer); self.gl.delete_texture(self.texture); }
        self.painter.destroy();
    }
}

type StyleKey = (bool, [u8; 3], u8, bool, u32, u32);
#[derive(Default)]
pub(crate) struct Host {
    session: Option<Session>, next: Option<Instant>, panel: Option<Target>,
    intro_target: Option<Target>, intro_view: Option<crate::surface::Guide>,
    style: Option<StyleKey>, was_active: bool, intro_played: bool, renderer_error: bool, pointer_down: bool, last_pointer: Option<egui::Pos2>, release_next: Option<egui::Pos2>, manual_until: Option<Instant>,
}
impl Host {
    pub(crate) fn shutdown(&mut self) {
        let _lock = VR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        self.session.take();
        if let Some(t) = self.panel.take() { t.destroy(); }
        if let Some(t) = self.intro_target.take() { t.destroy(); }
        self.intro_view = None;
        self.style = None;
        self.was_active = false;
        self.pointer_down = false;
        self.last_pointer = None;
        self.release_next = None;
        self.manual_until = None;
        self.next = None;
    }

    pub(crate) fn needs_fast_tick(&self) -> bool {
        !self.renderer_error && (self.was_active
            || self.session.as_ref().is_some_and(|s| s.splash_started.is_some()))
    }

    pub(crate) fn tick(&mut self, app: &mut App, desktop: &egui::Context, frame: &eframe::Frame) {
        if !app.theme.steamvr_dashboard {
            if self.session.is_some() || self.panel.is_some() { self.shutdown(); }
            self.renderer_error = false;
            return;
        }
        if self.renderer_error { return; }
        let now = Instant::now();
        let requested_replay = std::mem::take(&mut app.steamvr_replay);
        if requested_replay {
            self.manual_until = Some(now + Duration::from_secs(30));
            self.next = None;
        }
        if let Some(next) = self.next.filter(|n| *n > now) {
            desktop.request_repaint_after(next - now);
            return;
        }
        let _lock = VR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if self.session.is_none() { self.session = Session::open(); }
        let Some(mut s) = self.session.take() else {
            self.next = Some(now + Duration::from_secs(2));
            desktop.request_repaint_after(Duration::from_secs(2));
            return;
        };
        let Some(gl) = frame.gl() else { return; };
        let active = unsafe { rr_active(s.table, s.main) };
        let mut lost = active < 0;
        let size = app.theme.steamvr_size.min(2);
        if !lost && s.width != Some(size) {
            let code = unsafe { rr_width(s.table, s.main, PANEL_WIDTH_METERS[size as usize]) };
            if code != 0 { trace(&format!("dashboard width rejected: {code}")); }
            s.width = Some(size);
        }
        if requested_replay {
            s.stop_splash();
            s.splash_done = false;
            s.splash_visibility_logged = false;
            s.room_ready = None;
        }
        let mut events = Vec::new();
        if !self.was_active && active == 1 {
            if self.pointer_down {
                if self.last_pointer.is_some() {
                    events.push(egui::Event::PointerButton { pos: egui::pos2(-1., -1.), button: egui::PointerButton::Primary,
                        pressed: false, modifiers: egui::Modifiers::NONE });
                }
                self.pointer_down = false;
            }
            events.push(egui::Event::PointerGone);
        }
        if let Some(pos) = self.release_next.take() {
            if active == 1 && self.was_active {
                events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary,
                    pressed: false, modifiers: egui::Modifiers::NONE });
                self.pointer_down = false;
            }
        }
        let mut pressed_this_tick = false;
        let zoom = self.panel.as_ref().map_or(1., |t| t.ctx.zoom_factor());
        for _ in 0..64 {
            let (mut x, mut y, mut text) = (0., 0., [0u8; 8]);
            let event = unsafe { rr_event(s.table, s.main, &mut x, &mut y, text.as_mut_ptr()) };
            if event < 0 { lost = true; break; }
            if event == 0 { break; }
            if active != 1 { continue; }
            let pos = egui::pos2(x / zoom, y / zoom);
            match event {
                2 => match events.last_mut() {
                    Some(egui::Event::PointerMoved(last)) => *last = pos,
                    _ => events.push(egui::Event::PointerMoved(pos)),
                },
                3 | 4 => {
                    if event == 4 && !self.pointer_down { continue; }
                    if defer_release(event, pressed_this_tick) {
                        // Give egui one pass with the trigger down; don't let a quick tap vanish.
                        self.release_next = Some(pos);
                        break;
                    }
                    if event == 3 { pressed_this_tick = true; }
                    self.pointer_down = event == 3;
                    self.last_pointer = Some(pos);
                    events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary,
                        pressed: self.pointer_down, modifiers: egui::Modifiers::NONE });
                },
                5 => events.push(egui::Event::PointerGone),
                6 => events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(x * 40., y * 40.), modifiers: egui::Modifiers::NONE }),
                7 => if let Ok(value) = std::str::from_utf8(text.split(|&c| c == 0).next().unwrap_or(&[])) {
                    for c in value.chars() {
                        let key = match c { '\u{8}' => Some(egui::Key::Backspace), '\r' | '\n' => Some(egui::Key::Enter), _ => None };
                        if let Some(key) = key {
                            for pressed in [true, false] { events.push(egui::Event::Key { key, physical_key: None, pressed,
                                repeat: false, modifiers: egui::Modifiers::NONE }); }
                        } else if !c.is_control() { events.push(egui::Event::Text(c.to_string())); }
                    }
                },
                _ => {}
            }
        }

        if !lost && (active == 1 || !s.initialized) {
            if self.panel.is_none() {
                match Target::new(gl.clone(), PANEL) {
                    Ok(t) => self.panel = Some(t),
                    Err(e) => { app.toast(format!("SteamVR dashboard unavailable: {e}"), true); self.renderer_error = true; return; }
                }
            }
            let target = self.panel.as_mut().unwrap();
            std::mem::swap(&mut self.style, &mut app.applied_style);
            let output = target.render(events, |ctx| {
                if active == 1 { app.draw_surface(ctx, true); }
            });
            std::mem::swap(&mut self.style, &mut app.applied_style);
            for command in output.commands {
                match command {
                    egui::OutputCommand::CopyText(s) => desktop.copy_text(s),
                    egui::OutputCommand::OpenUrl(url) => desktop.open_url(url),
                    _ => {}
                }
            }
            let code = unsafe { rr_texture(s.table, s.main, target.texture.0.get()) };
            if code != 0 {
                let message = format!("SteamVR rejected the dashboard texture (error {code})");
                trace(&message);
                app.toast(message, true);
                self.renderer_error = true; // Don't flicker through a reconnect loop.
                return;
            }
            if !s.initialized { trace("dashboard GPU texture accepted"); }
            s.initialized = true;
        }

        if !lost {
            if let Some(started) = s.splash_started {
                // A successfully shown splash marks autoplay as consumed, not its current playback as done.
                let elapsed = started.elapsed().as_secs_f32();
                if !s.splash_visibility_logged && elapsed >= 0.45 {
                    trace(&format!("startup logo visible flag: {}", unsafe { rr_visible(s.table, s.splash) }));
                    s.splash_visibility_logged = true;
                }
                if let (Some(intro), Some(target)) = (self.intro_view.as_ref(), self.intro_target.as_mut()) {
                    let step = playback_step(Some(elapsed), intro.reveal(), self.intro_played,
                        app.theme.steamvr_reduce_motion, false, false);
                    if matches!(step, LogoStep::Fade(_)) {
                        let palette = crate::surface::Palette::new(&app.theme);
                        target.render(Vec::new(), |ctx| intro.logo(ctx, palette, elapsed, false));
                        let code = unsafe { rr_texture(s.table, s.splash, target.texture.0.get()) };
                        if code != 0 { trace(&format!("intro texture failed: {code}")); s.stop_splash(); }
                    } else { s.stop_splash(); trace("intro animation completed"); }
                } else { s.stop_splash(); }
            } else if !s.splash_done || self.manual_until.is_some() {
                let manual = self.manual_until.is_some();
                let mode = if manual { IntroMode::Replay } else if launched_by_steamvr() {
                    IntroMode::SteamVr
                } else { IntroMode::Ordinary };
                let deadline = self.manual_until.unwrap_or(s.attached + intro_timeout(mode));
                let dashboard_open = unsafe { rr_dashboard_open(s.table) } != 0;
                s.dashboard_seen |= dashboard_open;
                let tracking = if mode == IntroMode::SteamVr && !dashboard_open {
                    unsafe { rr_intro_tracking(s.system) }
                } else { 0 };
                if !intro_room_available(mode, dashboard_open, s.dashboard_seen, tracking) {
                    s.room_ready = None;
                } else if s.room_ready.is_none() { s.room_ready = Some(now); }
                let ready = s.room_ready.is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_millis(600));
                let status = playback_step(None, 1.95, self.intro_played, app.theme.steamvr_reduce_motion, manual, ready);
                if now >= deadline || matches!(status, LogoStep::Stop) {
                    if manual { app.toast("Logo replay expired. Try again with the dashboard closed.", true); }
                    if now >= deadline { trace("intro skipped: SteamVR room never became ready"); }
                    self.manual_until = None;
                    s.stop_splash();
                } else if matches!(status, LogoStep::Show) {
                    self.manual_until = None;
                    if self.intro_target.is_none() {
                        self.intro_target = Target::with_density(gl.clone(), INTRO, INTRO_PIXELS_PER_POINT)
                            .map_err(|error| trace(&format!("intro renderer failed: {error}"))).ok();
                    }
                    let (step, code) = if let Some(target) = self.intro_target.as_mut() {
                        let intro = app.guide.startup_snapshot();
                        let palette = crate::surface::Palette::new(&app.theme);
                        target.render(Vec::new(), |ctx| intro.logo(ctx, palette, 0.0, false));
                        self.intro_view = Some(intro);
                        unsafe {
                            let code = rr_splash_create(s.table, &mut s.splash);
                            if code != 0 { ("create/placement", code) } else {
                                let code = rr_texture(s.table, s.splash, target.texture.0.get());
                                if code != 0 { ("texture", code) }
                                else { ("show", rr_splash_show(s.table, s.splash)) }
                            }
                        }
                    } else { ("create renderer", -1) };
                    trace(&format!("{} logo {step}: {code}", if manual { "replayed" } else { "startup" }));
                    if code == 0 {
                        s.splash_done = false;
                        s.splash_started = Some(Instant::now());
                        s.splash_visibility_logged = false;
                        self.intro_played = true;
                    } else {
                        s.stop_splash();
                        if manual { app.toast(format!("SteamVR couldn't {step} the logo ({code})."), true); }
                    }
                }
            }
        }
        self.was_active = !lost && active == 1;
        let delay = Duration::from_millis(if lost { 1800 } else if self.was_active || (s.splash_started.is_some() && !s.splash_done) { 16 } else { 225 });
        if !lost { self.session = Some(s); } else { self.release_next = None; }
        self.next = Some(now + delay);
        desktop.request_repaint_after(delay);
    }
}


pub(crate) fn launched_by_steamvr() -> bool {
    static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| std::env::args_os().any(|arg| arg == "--steamvr-autostart"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntroMode { Ordinary, SteamVr, Replay }

fn intro_timeout(mode: IntroMode) -> Duration {
    Duration::from_secs(match mode {
        IntroMode::Ordinary => 12,
        IntroMode::SteamVr => 600,
        IntroMode::Replay => 30,
    })
}

fn intro_room_available(mode: IntroMode, dashboard_open: bool, dashboard_seen: bool, tracking: i32) -> bool {
    if dashboard_open { return false; }
    if mode != IntroMode::SteamVr { return true; }
    // A dashboard dismissal is direct interaction. Without it, do not play
    // merely because vrserver is running or a headset is parked and tracked.
    tracking == 2 || (dashboard_seen && tracking != 0)
}

// Helpers exercised without SteamVR so timing and short presses can regress safely.
#[derive(Debug, PartialEq)]
enum LogoStep { Wait, Show, Fade(f32), Stop }
fn playback_step(elapsed: Option<f32>, duration: f32, played: bool, reduced: bool, manual: bool, ready: bool) -> LogoStep {
    if let Some(t) = elapsed {
        if t >= duration { return LogoStep::Stop; }
        return LogoStep::Fade(logo_alpha(t, duration));
    }
    if !manual && (played || reduced) { LogoStep::Stop }
    else if ready { LogoStep::Show }
    else { LogoStep::Wait }
}
fn defer_release(event: i32, pressed_this_tick: bool) -> bool {
    event == 4 && pressed_this_tick
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    #[test]
    fn autoplay_keeps_fading_after_it_is_marked_played() {
        assert_eq!(playback_step(None, 1.95, false, false, false, true), LogoStep::Show);
        assert!(matches!(playback_step(Some(0.016), 1.95, true, false, false, true), LogoStep::Fade(a) if a > 0.0));
        assert_eq!(playback_step(Some(0.7), 1.95, true, false, false, true), LogoStep::Fade(1.0));
        assert_eq!(playback_step(Some(2.), 1.95, true, false, false, true), LogoStep::Stop);
        assert_eq!(playback_step(None, 1.95, true, false, false, true), LogoStep::Stop);
    }
    #[test]
    fn explicit_replay_waits_for_clear_room_and_bypasses_skip_at_startup() {
        assert_eq!(playback_step(None, 1.95, false, true, false, true), LogoStep::Stop);
        assert_eq!(playback_step(None, 1.95, true, true, true, false), LogoStep::Wait);
        assert_eq!(playback_step(None, 1.95, true, true, true, true), LogoStep::Show);
    }
    #[test]
    fn steamvr_autostart_waits_past_the_old_cutoff_for_the_room() {
        assert!(intro_timeout(IntroMode::SteamVr) > Duration::from_secs(120));
        assert!(!intro_room_available(IntroMode::SteamVr, true, true, 2));
        assert!(!intro_room_available(IntroMode::SteamVr, false, false, 1));
        assert!(!intro_room_available(IntroMode::SteamVr, false, true, 0));
        assert!(intro_room_available(IntroMode::SteamVr, false, true, 1));
        assert!(intro_room_available(IntroMode::SteamVr, false, false, 2));
        assert!(intro_room_available(IntroMode::Replay, false, false, 0));
    }
    #[test]
    fn quick_press_gets_a_distinct_release_frame() {
        assert!(defer_release(4, true));
        assert!(!defer_release(4, false));
        assert!(!defer_release(3, true));
    }
}

// The same fade timings as the desktop's normal startup, with no title card.
fn logo_alpha(elapsed: f32, duration: f32) -> f32 {
    let smooth = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    smooth(elapsed / 0.38) * (1. - smooth((elapsed - (duration - 0.42)) / 0.42))
}

fn trace(message: &str) {
    if !cfg!(feature = "dashboard-preview") { return; }
    use std::io::Write;
    let path = crate::path().with_file_name("steamvr-preview.log");
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        if f.metadata().is_ok_and(|m| m.len() < 48 * 1024) {
            let _ = writeln!(f, "{:?} {message}", std::time::SystemTime::now());
        }
    }
}
