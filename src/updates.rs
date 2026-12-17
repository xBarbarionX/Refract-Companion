use eframe::egui;
use std::{
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
};
const GITHUB: &str = "https://github.com/xBarbarionX/Refract-Companion/releases/latest/download";
const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ReleaseReader.exe"));
fn config() -> PathBuf {
    crate::path().with_file_name("updates.json")
}
fn work() -> PathBuf {
    crate::path().with_file_name("updates")
}
fn reader() -> std::io::Result<Command> {
    let dir = work();
    fs::create_dir_all(&dir)?;
    let path = dir.join(concat!("ReleaseReader-", env!("CARGO_PKG_VERSION"), ".exe"));
    fs::write(&path, HELPER)?;
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000);
    Ok(cmd)
}
#[derive(Default, serde::Serialize, serde::Deserialize, Clone, PartialEq)]
struct Settings {
    source: String,
    auto: bool,
}
enum Event {
    Current(String),
    Progress(u64, u64),
    Ready(String, String),
    Restart,
    Error(String),
}
#[derive(Default)]
pub struct Updates {
    saved: Settings,
    draft: Settings,
    job: Option<Receiver<Event>>,
    pub installing: bool,
    ready: Option<String>,
    status: String,
    progress: Option<(u64, u64)>,
    notes: String,
    show: bool,
    silent: bool,
    deferred: bool,
    ack: Option<String>,
    pub welcome: bool,
}
fn valid(s: &str) -> bool {
    !s.contains(['?', '#', '@', '\n', '\r'])
        && (s
            .strip_prefix("https://")
            .is_some_and(|v| !v.starts_with('/') && !v.is_empty() && !v.contains(' '))
            || std::path::Path::new(s).is_absolute())
}
fn failure(stderr: &[u8]) -> Event {
    let text = String::from_utf8_lossy(stderr);
    Event::Error(
        text.lines()
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("The update helper stopped unexpectedly.")
            .chars()
            .take(220)
            .collect(),
    )
}
fn settings(data: std::io::Result<Vec<u8>>) -> Settings {
    match data {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings {
            source: GITHUB.into(),
            auto: true,
        },
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => Settings::default(),
    }
}
fn persist(s: &Settings) -> std::io::Result<()> {
    fs::create_dir_all(config().parent().unwrap())?;
    fs::write(config(), serde_json::to_vec(s)?)
}
fn progress(line: &str) -> Option<Event> {
    let mut fields = line.strip_prefix("P ")?.split_whitespace();
    Some(Event::Progress(
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    ))
}
impl Updates {
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let mut saved = settings(fs::read(config()));
        if migrate_test_link(&mut saved) {
            let _ = persist(&saved);
        }
        let ack = std::env::args().find_map(|a| {
            a.strip_prefix("--updated=")
                .filter(|s| s.len() == 32 && s.bytes().all(|v| v.is_ascii_hexdigit()))
                .map(str::to_owned)
        });
        let welcome = ack.is_some()
            || (config().exists()
                && !work().join("last-version").exists()
                && work().join("ReleaseReader.exe").is_file());
        let mut u = Self {
            draft: saved.clone(),
            saved,
            ack,
            welcome,
            ..Default::default()
        };
        if std::env::args().any(|a| a == "--recovered") {
            u.status = "The previous version was restored. Automatic downloads are paused.".into();
            u.saved.auto = false;
            u.draft.auto = false;
            let _ = persist(&u.saved);
            return u;
        }
        if u.ack.is_none()
            && u.saved.auto
            && valid(&u.saved.source)
            && !std::env::args().any(|a| a.starts_with("--benchmark-"))
        {
            u.start(false);
            u.silent = true;
        }
        u
    }
    pub fn acknowledge_startup(&mut self) {
        if cfg!(test) {
            return;
        }
        if let Some(token) = self.ack.take() {
            let _ = fs::write(work().join(format!("started-{token}")), b"ok");
        }
    }
    pub fn started(&mut self) {
        if cfg!(test) { return; }
        self.acknowledge_startup();
        if self.welcome {
            let _ = fs::write(work().join("last-version"), env!("CARGO_PKG_VERSION"));
            self.welcome = false;
        }
    }
    fn start(&mut self, install: bool) {
        if self.job.is_some() {
            return;
        }
        self.silent = false;
        self.deferred = false;
        self.progress = None;
        self.show = false;
        let source = self.saved.source.clone();
        let version = self.ready.clone();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.installing = install;
        self.status = if install {
            "Preparing to restart..."
        } else {
            "Checking for a signed release..."
        }
        .into();
        std::thread::spawn(move || {
            let run = || -> std::io::Result<Event> {
                let mut cmd = reader()?;
                if install {
                    let mut child = cmd
                        .arg("install")
                        .arg(std::env::current_exe()?)
                        .arg(std::process::id().to_string())
                        .arg(version.unwrap())
                        .stderr(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn()?;
                    let mut line = String::new();
                    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
                    if line.trim() == "READY" {
                        return Ok(Event::Restart);
                    }
                    let out = child.wait_with_output()?;
                    return Ok(failure(&out.stderr));
                } else {
                    let mut child = cmd
                        .arg(source)
                        .arg(concat!(env!("CARGO_PKG_VERSION"), ".0"))
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()?;
                    let mut version = None;
                    let mut notes = String::new();
                    let mut current = None;
                    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
                        let line = line?;
                        if let Some(event) = progress(&line) {
                            let _ = tx.send(event);
                        } else if let Some(v) = line.strip_prefix("Current ") {
                            current = Some(v.to_owned());
                        } else if let Some(v) = line.strip_prefix("V ") {
                            version = Some(v.to_owned());
                        } else if let Some(n) = line.strip_prefix("N ") {
                            notes = n.chars().take(600).collect();
                        }
                    }
                    let out = child.wait_with_output()?;
                    if !out.status.success() {
                        return Ok(failure(&out.stderr));
                    }
                    if let Some(v) = current {
                        return Ok(Event::Current(v));
                    }
                    if let Some(v) = version {
                        return Ok(Event::Ready(v, notes));
                    }
                }
                Ok(failure(&[]))
            };
            let _ = tx.send(run().unwrap_or_else(|e| {
                Event::Error(format!("Could not run the update helper ({e})."))
            }));
        });
    }
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<String> {
        if !self.installing && self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        let ev = loop {
            match self.job.as_ref()?.try_recv() {
                Ok(Event::Progress(bytes, total)) => {
                    if self.progress.is_none() {
                        self.show = true;
                    }
                    self.progress = Some((bytes, total));
                }
                Ok(v) => break v,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(_) => break failure(&[]),
            }
        };
        self.progress = None;
        self.job = None;
        self.installing = false;
        self.status = match ev {
            Event::Restart => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return None;
            }
            Event::Progress(..) => unreachable!(),
            Event::Current(v) => format!(
                "No newer update found. Installed v{}   /   Published v{v}",
                env!("CARGO_PKG_VERSION")
            ),
            Event::Ready(v, notes) => {
                self.notes = notes;
                if !self.deferred {
                    self.show = true;
                }
                self.ready = Some(v.clone());
                format!("Version {v} verified. Open About to restart and update.")
            }
            Event::Error(reason) => {
                self.show = false;
                self.silent = false;
                format!("{reason} Your app is unchanged.")
            }
        };
        if self.silent || self.show {
            None
        } else {
            Some(self.status.clone())
        }
    }
    fn details(&mut self, ui: &mut egui::Ui, safe: bool, popup: bool) {
        if let Some((bytes, total)) = self.progress {
            let mib = bytes as f32 / 1048576.;
            if total > 0 {
                let f = (bytes as f32 / total as f32).min(1.);
                ui.add(egui::ProgressBar::new(f).text(format!("{:.0}%    {mib:.1} MiB", f * 100.)));
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Downloaded {mib:.1} MiB"));
                });
            }
            ui.label(if bytes == total && total > 0 {
                "Verifying download..."
            } else {
                "Downloading in the background..."
            });
        } else if let Some(v) = &self.ready {
            ui.strong(format!("Version {v}  /  Verified"));
            ui.label("What's new");
            ui.label(if self.notes.is_empty() {
                "No notes supplied for this version."
            } else {
                &self.notes
            });
            if !safe {
                ui.label("Save changes and finish active tasks before restarting.");
            }
            ui.label("Companion removes the temporary backup after a successful restart.");
        }
        ui.horizontal_wrapped(|ui| {
            if self.ready.is_some()
                && ui
                    .add_enabled(
                        safe && self.job.is_none(),
                        egui::Button::new("Update now").fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked()
            {
                self.start(true);
            }
            if popup && ui.button("Remind me later").clicked() {
                self.show = false;
                self.deferred = true;
                self.silent = true;
                self.status = "Available in About. Check again on the next launch.".into();
            }
        });
    }
    pub fn popup(&mut self, ctx: &egui::Context, safe: bool) {
        let id = egui::Id::new("update-notice");
        let a = ctx.animate_bool_with_time(id, self.show, 0.26);
        if !self.show {
            return;
        }
        egui::Window::new("Update available")
            .id(id.with("window"))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16., 48. + 12. * a))
            .fixed_size(egui::vec2(318., 0.))
            .show(ctx, |ui| {
                ui.multiply_opacity(a);
                ui.set_width(318.);
                ui.heading("Update available");
                ui.separator();
                self.details(ui, safe, true);
            });
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, safe: bool) {
        ui.strong(concat!("What's new in ", env!("CARGO_PKG_VERSION")));
        ui.label(include_str!("whats-new.txt"));
        ui.separator();
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.label(if self.saved.source == GITHUB {
                "Official GitHub updates"
            } else if self.saved.source.is_empty() {
                "Updates disconnected"
            } else {
                "Custom release folder"
            });
            let mut auto = self.saved.auto;
            if ui
                .checkbox(&mut auto, "Check and download updates on launch")
                .changed()
            {
                let mut next = self.saved.clone();
                next.auto = auto;
                if next.source.is_empty() {
                    next.source = GITHUB.into();
                }
                if persist(&next).is_ok() {
                    self.saved = next.clone();
                    self.draft = next;
                } else {
                    self.status = "Could not save your preference.".into();
                }
            }
            if ui.button("Check for updates").clicked() {
                if self.saved.source.is_empty() {
                    self.saved.source = GITHUB.into();
                    self.draft = self.saved.clone();
                }
                self.ready = None;
                self.start(false);
            }
            ui.collapsing("Advanced update settings", |ui| {
                ui.text_edit_singleline(&mut self.draft.source);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Use GitHub").clicked() {
                        self.draft.source = GITHUB.into();
                    }
                    if ui.button("Save and check").clicked() {
                        self.draft.source = self.draft.source.trim().to_owned();
                        if !valid(&self.draft.source) {
                            self.status = "Enter an HTTPS folder or full folder path.".into();
                        } else if persist(&self.draft).is_err() {
                            self.status = "Could not save the source.".into();
                        } else {
                            self.saved = self.draft.clone();
                            self.ready = None;
                            self.start(false);
                        }
                    }
                    if ui.button("Disconnect").clicked() {
                        if persist(&Settings::default()).is_ok() {
                            *self = Self::default();
                        } else {
                            self.status = "Could not disconnect.".into();
                        }
                    }
                });
            });
        });
        if !self.show && (self.ready.is_some() || self.progress.is_some()) {
            self.details(ui, safe, false);
        } else if !self.status.is_empty() && !self.show {
            ui.label(&self.status);
        }
    }
}
#[test]
fn defaults_and_opt_out() {
    let d = settings(Err(std::io::ErrorKind::NotFound.into()));
    assert!(d.auto && d.source == GITHUB);
    assert!(!settings(Ok(serde_json::to_vec(&Settings::default()).unwrap())).auto);
    assert!(!settings(Ok(b"bad".to_vec())).auto);
}
#[test]
fn download_state() {
    let mut u = Updates::default();
    let (tx, rx) = mpsc::channel();
    u.job = Some(rx);
    tx.send(progress("P 10 20").unwrap()).unwrap();
    let ctx = egui::Context::default();
    u.poll(&ctx);
    assert_eq!(u.progress, Some((10, 20)));
    assert!(u.show);
    u.deferred = true;
    u.show = false;
    tx.send(Event::Ready("2.1.31".into(), "Changes".into()))
        .unwrap();
    u.poll(&ctx);
    assert!(!u.show && u.ready.is_some());
    assert_eq!(u.notes, "Changes");
}
#[test]
fn sources() {
    assert!(valid("https://example.org/releases"));
    assert!(valid(r"C:\Release folder"));
    assert!(!valid("http://example.org"));
    assert!(!valid(""));
    assert!(!valid("https://a:b@example.org"));
}

#[test]
fn github_diagnostics() {
    assert!(valid(GITHUB));
    assert!(matches!(failure(b"Server returned HTTP 404 for release.txt.
"),Event::Error(s) if s.contains("404")));
    assert!(matches!(failure(b""),Event::Error(s) if !s.is_empty()));
}

fn migrate_test_link(s: &mut Settings) -> bool {
    if s.source.trim_end_matches('/')=="https://raw.githubusercontent.com/xBarbarionX/Refract-Companion/main" || s.source.trim_end_matches('/')=="https://raw.githubusercontent.com/xBarbarionX/Refract-Companion/f4e13b63fd14b7f1986e15898115c4ef678bbad5"{
        s.source=GITHUB.into();return true
    }
    false
}
#[test]
fn temporary_feed_returns_to_releases() {
    let mut s=Settings{source:"https://raw.githubusercontent.com/xBarbarionX/Refract-Companion/f4e13b63fd14b7f1986e15898115c4ef678bbad5".into(),auto:false};
    assert!(migrate_test_link(&mut s));
    assert!(!s.auto && s.source == GITHUB);
    s.source = "https://example.org/custom".into();
    assert!(!migrate_test_link(&mut s));
}

#[test]
fn migrates_official_raw_only() {
    let mut s = Settings {
        source: "https://raw.githubusercontent.com/xBarbarionX/Refract-Companion/main/".into(),
        auto: true,
    };
    assert!(migrate_test_link(&mut s));
    assert!(s.auto && s.source == GITHUB);
    assert!(!migrate_test_link(&mut s));
}
