#![cfg_attr(all(windows, any(not(debug_assertions), feature = "dashboard-preview")), windows_subsystem = "windows")]
use eframe::egui;
mod battery;
#[cfg(windows)]
mod steamvr_dashboard;
#[cfg(windows)]
mod steamvr_startup;
#[cfg(any(windows, test))]
mod steamvr_lifecycle;
mod bench;
mod desktop;
mod hardware;
mod notifications;
mod journal;
mod placement;
mod surface;
mod updates;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::mpsc::Receiver, time::Duration};
use std::{fs, path::PathBuf};
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Theme {
    live_transport: bool,
    steamvr_dashboard: bool,
    steamvr_reduce_motion: bool,
    steamvr_size: u8,
    temperature_alerts: bool,
    battery: battery::Config,
    dark: bool,
    accent: [u8; 3],
    scale: f32,
    spacing: f32,
    rounding: u8,
    memory_used: bool,
    compact: bool,
    visible: [bool; 8],
    gpu_colour: [u8; 3],
    graph: usize,
    graph_height: f32,
    history_samples: usize,
    cpu_limit: f64,
    gpu_limit: f64,
    minimise_to_tray: bool,
    start_in_tray: bool,
    start_in_tray_only_with_steamvr: bool,
    cooldown_secs: u64,
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            live_transport: false,
            steamvr_dashboard: cfg!(feature = "dashboard-preview"),
            steamvr_reduce_motion: false,
            steamvr_size: 1,
            temperature_alerts: false,
            battery: Default::default(),
            dark: true,
            accent: [73, 106, 255],
            scale: 1.0,
            spacing: 10.0,
            rounding: 8,
            memory_used: false,
            compact: false,
            visible: [true; 8],
            gpu_colour: [45, 190, 145],
            graph: 0,
            graph_height: 190.0,
            history_samples: 120,
            cpu_limit: 85.0,
            gpu_limit: 85.0,
            minimise_to_tray: true,
            start_in_tray: false,
            start_in_tray_only_with_steamvr: false,
            cooldown_secs: 120,
        }
    }
}
fn should_start_in_tray(enabled: bool, steamvr_only: bool, steamvr_launch: bool, tray_ready: bool) -> bool {
    enabled && tray_ready && (!steamvr_only || steamvr_launch)
}

impl Theme {
    fn clean(mut self) -> Self {
        self.battery.clean();
        self.steamvr_size = self.steamvr_size.min(2);
        self.scale = self.scale.clamp(0.8, 1.5);
        self.spacing = self.spacing.clamp(4.0, 20.0);
        self.rounding = self.rounding.min(20);
        self.cooldown_secs = self.cooldown_secs.clamp(15, 3600);
        self.graph = self.graph.min(surface::ALL_GRAPHS);
        self.graph_height = self.graph_height.clamp(100.0, 320.0);
        self.history_samples = self.history_samples.clamp(30, 300);
        self.cpu_limit = self.cpu_limit.clamp(40.0, 110.0);
        self.gpu_limit = self.gpu_limit.clamp(40.0, 110.0);
        self
    }
}
#[cfg(test)]
fn path() -> PathBuf {
    std::env::temp_dir()
        .join(format!(
            "refract-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
        .join("theme.json")
}
#[cfg(not(test))]
fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(if cfg!(feature = "dashboard-preview") { "RefractCompanionSteamVRPreview" } else { "RefractCompanionRust" })
        .join("theme.json")
}
fn read_theme(p: &std::path::Path) -> Option<Theme> {
    fs::read(p)
        .ok()
        .and_then(|v| serde_json::from_slice::<Theme>(&v).ok())
        .map(Theme::clean)
}
fn load() -> Theme {
    let p = path();
    read_theme(&p)
        .or_else(|| read_theme(&p.with_extension("json.bak")))
        .unwrap_or_default()
}
fn save(t: &Theme) -> Result<(), String> {
    save_at(&path(), t).map_err(|e| e.to_string())
}
fn save_at(p: &std::path::Path, t: &Theme) -> std::io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(p.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Missing settings directory",
        )
    })?)?;
    let tmp = p.with_extension("json.tmp");
    let backup = p.with_extension("json.bak");
    let bytes = serde_json::to_vec_pretty(t).map_err(std::io::Error::other)?;
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    drop(f);
    if read_theme(p).is_some() {
        fs::copy(p, &backup)?;
    }
    fs::rename(&tmp, p)
}
type Reply = Result<(String, Option<notifications::Socket>), String>;
struct Pending {
    rx: Receiver<Reply>,
    manual: bool,
    deadline: std::time::Instant,
}
#[derive(Default)]
enum HeadsetTest {
    #[default]
    Ready,
    Sending,
    Finished { transport: Result<(), String>, seen: Option<bool> },
}
struct App {
    journal: journal::History,
    updates: updates::Updates,
    overlay: surface::Overlay,
    motion: surface::PageMotion,
    guide: surface::Guide,
    placement: placement::Placement,
    bench: bench::Panel,
    monitor: battery::Monitor,
    #[cfg(windows)]
    steamvr: steamvr_dashboard::Host,
    #[cfg(windows)]
    steamvr_replay: bool,
    #[cfg(windows)]
    vr_startup: steamvr_startup::Control,
    #[cfg(windows)]
    vr_lifecycle: steamvr_lifecycle::windows::Lifecycle,
    #[cfg(windows)]
    socket: Option<notifications::Socket>,
    expires: Option<std::time::Instant>,
    toasts: VecDeque<(String, bool, std::time::Instant, std::time::Instant)>,
    applied_style: Option<(bool, [u8; 3], u8, bool, u32, u32)>,
    saved: Theme,
    replacement: Option<Theme>,
    theme: Theme,
    page: usize,
    status: String,
    json: String,
    rx: hardware::Worker,
    sample: hardware::Sample,
    history: VecDeque<hardware::Sample>,
    title: String,
    body: String,
    level: usize,
    duration: f32,
    live: bool,
    last_id: Option<String>,
    pending: Option<Pending>,
    headset_test: HeadsetTest,
    note: String,
    alerts: bool,
    cpu_limit: f64,
    gpu_limit: f64,
    last_alert: [Option<std::time::Instant>; 2],
    desktop: desktop::Desktop,
    start_hidden: bool,
}
impl App {
    fn new(ctx: &egui::Context) -> Self {
        surface::install_fonts(ctx);
        let theme = load();
        let cpu_limit = theme.cpu_limit;
        let gpu_limit = theme.gpu_limit;
        let desktop = desktop::Desktop::new(ctx);
        #[cfg(windows)]
        let steamvr_launch = steamvr_dashboard::launched_by_steamvr();
        #[cfg(not(windows))]
        let steamvr_launch = false;
        let start_hidden = cfg!(windows) && !cfg!(test) && should_start_in_tray(
            theme.start_in_tray,
            theme.start_in_tray_only_with_steamvr,
            steamvr_launch,
            desktop.tray_ready(),
        );
        if start_hidden {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("refract.start-hidden"), true));
        }
        Self {
            journal: journal::History::load(),
            updates: updates::Updates::load(),
            bench: bench::Panel::default(),
            motion: Default::default(),
            overlay: Default::default(),
            guide: if cfg!(test) {
                Default::default()
            } else {
                surface::Guide::new()
            },
            monitor: Default::default(),
            #[cfg(windows)]
            steamvr: Default::default(),
            #[cfg(windows)]
            steamvr_replay: false,
            #[cfg(windows)]
            vr_startup: Default::default(),
            #[cfg(windows)]
            vr_lifecycle: Default::default(),
            #[cfg(windows)]
            socket: None,
            expires: None,
            toasts: Default::default(),
            applied_style: None,
            placement: Default::default(),
            live: theme.live_transport,
            alerts: theme.temperature_alerts,
            saved: theme.clone(),
            replacement: None,
            theme,
            page: 0,
            status: String::new(),
            json: String::new(),
            rx: hardware::start(ctx.clone()),
            sample: Default::default(),
            history: VecDeque::new(),
            title: "Test notification".into(),
            body: "Hello from Refract Companion".into(),
            level: 0,
            duration: 8.0,

            last_id: None,
            pending: None,
            headset_test: HeadsetTest::Ready,
            note: String::new(),

            cpu_limit,
            gpu_limit,
            last_alert: [None; 2],
            desktop,
            start_hidden,
        }
    }
}
impl App {
    fn toast(&mut self, msg: impl Into<String>, error: bool) {
        let msg = msg.into();
        let now = std::time::Instant::now();
        let end = now + Duration::from_secs(if error { 7 } else { 4 });
        self.toasts.retain(|t| t.3 > now);
        if let Some(t) = self.toasts.iter_mut().find(|t| t.0 == msg && t.1 == error) {
            t.3 = end;
            return;
        }
        if self.toasts.len() >= 3 {
            self.toasts.pop_front();
        }
        self.toasts.push_back((msg, error, now, end));
    }
    fn report(&mut self, r: Result<String, String>) {
        let error = r.is_err();
        self.status = r.unwrap_or_else(|e| e);
        self.toast(self.status.clone(), error);
    }
    fn reset_target(&mut self) {
        self.socket = None;
        self.last_id = None;
        self.expires = None;
    }
    fn dispatch(&mut self, p: serde_json::Value, manual: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let live = self.live;
        self.journal.begin(&p,manual,live);
        let deadline = std::time::Instant::now()
            + Duration::from_secs_f64(p["duration"].as_f64().unwrap_or(8.));
        let previous = if manual {
            let old = self.socket.take();
            self.reset_target();
            old
        } else {
            None
        };
        self.pending = Some(Pending {
            rx,
            manual,
            deadline,
        });
        self.note = "Sending…".into();
        std::thread::spawn(move || {
            let _ = tx.send(if manual {
                notifications::manual(p, live, previous)
            } else {
                notifications::send(p, live).map(|id| (id, None))
            });
        });
    }
    fn send_headset_test(&mut self, start: impl FnOnce(serde_json::Value) -> Receiver<Reply>) {
        if !self.live || self.pending.is_some() || !matches!(self.headset_test, HeadsetTest::Ready) {
            return;
        }
        let payload = notifications::payload(
            "Refract Companion headset test",
            "This is a test notification. Confirm what you saw in Companion.",
            "info",
            8.0,
            None,
        ).expect("fixed headset test payload is valid");
        self.headset_test = HeadsetTest::Sending;
        self.pending = Some(Pending {
            rx: start(payload),
            manual: false,
            deadline: std::time::Instant::now() + Duration::from_secs(8),
        });
    }
    #[cfg(windows)]
    fn service_steamvr(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let mut host = std::mem::replace(&mut self.steamvr, steamvr_dashboard::Host::default());
        host.tick(self, ctx, frame);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("refract.active-vr-surface"), host.needs_fast_tick()));
        self.steamvr = host;
    }
    fn temperature_warning(&mut self, now: std::time::Instant) -> Option<serde_json::Value> {
        let mut hot = Vec::new();
        for (i, (name, reading, limit)) in [
            ("CPU", self.sample.cpu_temp, self.cpu_limit),
            ("GPU", self.sample.gpu_temp, self.gpu_limit),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(value) = reading.filter(|v| v.is_finite() && *v >= limit) else {
                continue;
            };
            if self.last_alert[i].is_some_and(|last| {
                now.saturating_duration_since(last) < Duration::from_secs(self.theme.cooldown_secs)
            }) {
                continue;
            }
            self.last_alert[i] = Some(now);
            hot.push((name, format!("{value:.1} °C (limit {limit:.0} °C)")));
        }
        let (name, body) = hot.first()?;
        let (title, message) = if hot.len() == 1 {
            (format!("{name} temperature"), body.clone())
        } else {
            (
                "CPU and GPU temperature".into(),
                format!("CPU {body} / GPU {}", hot[1].1),
            )
        };
        notifications::payload(&title, &message, "warning", 8., None).ok()
    }
    fn service(&mut self) {
        if let Some(job) = &self.pending {
            let result = match job.rx.try_recv() {
                Ok(r) => Some(r),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Notification worker disconnected".into()))
                }
                _ => None,
            };
            if let Some(result) = result {
                if matches!(self.headset_test, HeadsetTest::Sending) {
                    self.pending = None;
                    self.headset_test = HeadsetTest::Finished {
                        transport: result.map(|_| ()),
                        seen: None,
                    };
                } else {
                    self.journal.finish(match &result {
                        Ok(_)=>"Acknowledged by Refract",
                        Err(e) if e.starts_with("Connection failed") || e.starts_with("Original connection")=>"Failed",
                        Err(_)=>"Delivery unknown",
                    });
                    let manual = job.manual;
                    if !manual {
                        self.monitor.delivery(result.is_ok());
                    }
                    let deadline = job.deadline;
                    self.pending = None;
                    match result {
                        Ok((id, socket)) => {
                            if manual {
                                self.last_id = Some(id.clone());
                                self.socket = socket;
                                self.expires = Some(deadline);
                            }
                            self.note = if self.live {
                                "Refract received the message. Check your headset for the notification."
                            } else {
                                "Simulated on this PC. Nothing was sent to your headset."
                            }
                            .into();
                            if manual {
                                self.toast(
                                    if self.live {
                                        "Refract acknowledged notification"
                                    } else {
                                        "Notification simulated"
                                    },
                                    false,
                                );
                            }
                        }
                        Err(e) => {
                            self.note = if self.live {
                                format!("Could not confirm delivery. Open Refract on this PC and try Send again. {e}")
                            } else {
                                format!("Preview failed. {e}")
                            };
                            self.toast(self.note.clone(), true);
                        }
                    }
                }
            }
        }
        if self.expires.is_some_and(|d| std::time::Instant::now() >= d) {
            self.reset_target();
        }
        if let Some(p) = self
            .monitor
            .tick(&self.theme.battery, self.live && self.pending.is_none())
        {
            self.dispatch(p, false);
        }
    }
}
impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(windows)]
        self.steamvr.shutdown();
        let _ = self.placement.flush();
        self.rx.shutdown();
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.desktop.update(ctx, frame, self.theme.minimise_to_tray);
        if let Err(e) = self.placement.update(self.desktop.handle(), ctx, self.start_hidden) {
            self.toast(e, true);
        }
        let was_running = self.bench.running();
        if let Some(result) = self.bench.tick(ctx, &self.desktop) {
            self.page = 5;
            self.report(result);
        } else if !was_running && self.bench.running() {
            self.page = 5;
        }
        while let Ok(s) = self.rx.try_recv() {
            self.sample = s.clone();
            self.history.push_back(s);
        }
        while self.history.len() > self.theme.history_samples {
            self.history.pop_front();
        }
        if let Some(status) = self.updates.poll(ctx) {
            self.toast(status, false);
        }
        if self.updates.installing {
            #[cfg(windows)]
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("refract.active-vr-surface"), false));
            ctx.request_repaint_after(Duration::from_millis(80));
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| ui.heading("Preparing to restart..."));
            });
            return;
        }
        self.service();
        #[cfg(windows)]
        {
            use steamvr_lifecycle::windows::Poll;
            match self.vr_lifecycle.poll(ctx) {
                Poll::Exit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                Poll::Connected => self.vr_startup.refresh(),
                Poll::NoChange => {}
            }
            if self.vr_lifecycle.connected() { self.vr_startup.inspect_if_due(ctx); }
            self.service_steamvr(ctx, frame);
            if let Some(result) = self.vr_startup.service() {
                match result {
                    Ok(message) => self.toast(message, false),
                    Err(message) => self.toast(message, true),
                }
            }
            if self.vr_lifecycle.connected() {
                self.vr_lifecycle.rule.observe(self.vr_startup.take_observed());
            } else {
                let _ = self.vr_startup.take_observed();
            }
        }
        if self.alerts && self.pending.is_none() {
            if let Some(p) = self.temperature_warning(std::time::Instant::now()) {
                if self.live {
                    self.dispatch(p, false);
                } else {
                    self.journal.begin(&p,false,false);
                    let text = format!(
                        "{}: {}",
                        p["title"].as_str().unwrap_or_default(),
                        p["body"].as_str().unwrap_or_default()
                    );
                    self.toast(text, true);
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(if self.pending.is_some() {
            100
        } else {
            2000
        }));
        // Hidden servicing is scheduled by the event loop. Never sleep on the UI thread.
        if self.desktop.backgrounded() {
            if !cfg!(feature = "dashboard-preview") { self.updates.acknowledge_startup(); }
            return;
        }
        self.draw_surface(ctx, false);
        if !cfg!(feature="dashboard-preview") { self.updates.started(); }
    }
}
fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    let _instance = match desktop::Instance::acquire() {
        Ok(v) => v,
        Err(e) => {
            if !e.starts_with("Refract Companion is already running")
                || !steamvr_dashboard::launched_by_steamvr() {
                desktop::show_error(&e);
            }
            return Ok(());
        }
    };
    eframe::run_native(
        if cfg!(feature="dashboard-preview") {"Refract Companion - SteamVR Preview"} else {"Refract Companion"},
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_icon(egui::IconData {
                    rgba: include_bytes!("icon.rgba").to_vec(),
                    width: 32,
                    height: 32,
                })
                .with_inner_size([960.0, 700.0])
                .with_min_inner_size([760.0, 520.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_launch_policy_covers_all_combinations() {
        for (enabled, only_steamvr, launched_by_vr, ready, expected) in [
            (true, true, false, true, false),
            (true, true, true, true, true),
            (true, false, false, true, true),
            (true, false, true, true, true),
            (false, true, true, true, false),
            (false, true, false, true, false),
            (false, false, true, true, false),
            (false, false, false, true, false),
            (true, true, true, false, false),
            (true, false, false, false, false),
        ] {
            assert_eq!(should_start_in_tray(enabled, only_steamvr, launched_by_vr, ready),
                       expected, "enabled={enabled} only={only_steamvr} vr={launched_by_vr} ready={ready}");
        }
    }

    #[test]
    fn tray_launch_preference_migrates_and_roundtrips() {
        let old: Theme = serde_json::from_str(r#"{"start_in_tray":true}"#).unwrap();
        assert!(old.start_in_tray);
        assert!(!old.start_in_tray_only_with_steamvr);
        let new: Theme = serde_json::from_str(
            r#"{"start_in_tray":false,"start_in_tray_only_with_steamvr":true}"#
        ).unwrap();
        let restored: Theme = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert!(!restored.start_in_tray);
        assert!(restored.start_in_tray_only_with_steamvr);
    }

    #[test]
    fn theme_roundtrip() {
        let t = Theme::default();
        let r: Theme = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(r.accent, [73, 106, 255]);
    }
    #[test]
    fn clamp() {
        let t = Theme {
            scale: 9.0,
            rounding: 255,
            ..Default::default()
        }
        .clean();
        assert_eq!(t.scale, 1.5);
        assert_eq!(t.rounding, 20);
    }
}

#[cfg(test)]
mod beta_tests {
    use super::*;
    #[test]
    fn settings_recovery() {
        let dir = std::env::temp_dir().join(format!("refract-beta-test-{}", std::process::id()));
        let p = dir.join("theme.json");
        let _ = fs::remove_dir_all(&dir);
        let t = Theme::default();
        save_at(&p, &t).unwrap();
        let mut changed = t.clone();
        changed.scale = 1.2;
        save_at(&p, &changed).unwrap();
        assert_eq!(read_theme(&p).unwrap().scale, 1.2);
        fs::write(&p, b"invalid").unwrap();
        assert!(read_theme(&p).is_none());
        assert_eq!(
            read_theme(&p.with_extension("json.bak")).unwrap().scale,
            1.0
        );
        save_at(&p, &changed).unwrap();
        assert_eq!(
            read_theme(&p.with_extension("json.bak")).unwrap().scale,
            1.0
        );
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn legacy_settings() {
    let mut t: Theme = serde_json::from_str(r#"{"dark":false,"scale":1.2}"#).unwrap();
    assert!(!t.dark && !t.battery.enabled);
    assert_eq!(
        (t.battery.headset.low, t.battery.headset.critical),
        (20, 10)
    );
    t.battery.headset.low = 0;
    t.battery.headset.critical = 200;
    let c = t.clean().battery.headset;
    assert_eq!((c.low, c.active_critical()), (2, 1));
}

#[test]
fn independent_heat_warnings() {
    let mut a = App::new(&egui::Context::default());
    a.cpu_limit = 80.;
    a.gpu_limit = 80.;
    let now = std::time::Instant::now();
    a.sample.cpu_temp = Some(81.);
    assert_eq!(
        a.temperature_warning(now).unwrap()["title"],
        "CPU temperature"
    );
    a.sample.gpu_temp = Some(88.);
    assert_eq!(
        a.temperature_warning(now).unwrap()["title"],
        "GPU temperature"
    );
    assert!(a.temperature_warning(now).is_none());
    let both = a
        .temperature_warning(now + Duration::from_secs(3601))
        .unwrap();
    assert_eq!(both["title"], "CPU and GPU temperature");
}
