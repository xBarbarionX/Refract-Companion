use crate::desktop::{Desktop, State};
use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        SystemInformation::GetLocalTime,
        Threading::{GetActiveProcessorCount, GetCurrentProcess, GetProcessTimes},
    },
};
type Result<T> = std::result::Result<T, String>;
const WARM: u64 = 5;
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
pub fn root() -> PathBuf {
    crate::path().with_file_name("benchmarks")
}
pub(crate) fn now() -> String {
    let mut d = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut d) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute, d.wSecond
    )
}
struct Reading {
    cpu: f64,
    ws: f64,
    private: f64,
}
fn counters() -> Result<Reading> {
    unsafe {
        let proc = GetCurrentProcess();
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        m.cb = std::mem::size_of_val(&m) as u32;
        if GetProcessTimes(proc, &mut t[0], &mut t[1], &mut t[2], &mut t[3]) == 0
            || GetProcessMemoryInfo(
                proc,
                (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                m.cb,
            ) == 0
        {
            return Err(format!(
                "Process counters unavailable ({})",
                std::io::Error::last_os_error()
            ));
        }
        let ticks = |x: FILETIME| (x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64;
        Ok(Reading {
            cpu: (ticks(t[2]) + ticks(t[3])) as f64 / 1e7,
            ws: m.WorkingSetSize as f64 / 1048576.,
            private: m.PrivateUsage as f64 / 1048576.,
        })
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct Sample {
    pub(crate) seconds: f64,
    pub(crate) cpu_percent: f64,
    working_set_mib: f64,
    private_mib: f64,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Stats {
    pub seconds: f64,
    pub count: usize,
    pub avg: [f64; 3],
    pub peak: [f64; 3],
    pub hidden_pass: Option<bool>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Phase {
    pub mode: State,
    pub stats: Stats,
    pub(crate) rows: Vec<Sample>,
}
impl Phase {
    fn record(&mut self, elapsed: f64, delta: f64, r: &Reading, cores: u32) {
        let s = &mut self.stats;
        let cpu = delta * 100. / ((elapsed - s.seconds) * cores as f64);
        self.rows.push(Sample {
            seconds: elapsed,
            cpu_percent: cpu,
            working_set_mib: r.ws,
            private_mib: r.private,
        });
        s.seconds = elapsed;
        s.count += 1;
        for (i, x) in [cpu, r.ws, r.private].into_iter().enumerate() {
            s.avg[i] += (x - s.avg[i]) / s.count as f64;
            s.peak[i] = s.peak[i].max(x);
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Plan {
    Full,
    Visible,
    Hidden,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Report {
    pub version: String,
    pub date: String,
    pub status: String,
    pub plan: Plan,
    pub duration_per_phase_s: u64,
    pub system: String,
    pub logical_processors: u32,
    pub phases: Vec<Phase>,
}
impl Report {
    fn new(plan: Plan, secs: u64) -> Self {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        sys.refresh_cpu_all();
        let cpu = sys
            .cpus()
            .first()
            .map(|c| c.brand())
            .unwrap_or("CPU unavailable");
        let system = format!(
            "{} | {} | {} | {:.1} GiB RAM",
            sysinfo::System::long_os_version().unwrap_or_default(),
            std::env::consts::ARCH,
            cpu.trim(),
            sys.total_memory() as f64 / 1073741824.
        );
        Self {
            version: env!("CARGO_PKG_VERSION").into(),
            date: now(),
            status: "Running".into(),
            plan,
            duration_per_phase_s: secs,
            system,
            logical_processors: unsafe { GetActiveProcessorCount(0xffff) }.max(1),
            phases: vec![],
        }
    }
    pub fn title(&self) -> String {
        format!(
            "{}   v{}   {:?}   {}",
            self.date, self.version, self.plan, self.status
        )
    }
    pub fn summary(&self) -> String {
        let mut out=format!("Refract Companion {}\n{} | {} logical processors\n{} s per phase | 5 s settling | 2 s sampling\n",self.title(),self.system,self.logical_processors,self.duration_per_phase_s);
        for p in &self.phases {
            let s = &p.stats;
            out += &format!(
                "\n{:?}   {:.2} s   {} samples\n",
                p.mode, s.seconds, s.count
            );
            if s.count > 0 {
                out+=&format!("Average / peak\nCPU {:.3}% / {:.3}%\nWorking set {:.2} / {:.2} MiB\nPrivate {:.2} / {:.2} MiB\n",s.avg[0],s.peak[0],s.avg[1],s.peak[1],s.avg[2],s.peak[2]);
            }
            if let Some(pass) = s.hidden_pass {
                out += if pass {
                    "PASS - hidden average below 1%\n"
                } else {
                    "MISS - hidden average at least 1%\n"
                }
            }
        }
        out
    }
    fn write(&self, folder: &Path) -> std::io::Result<()> {
        fs::create_dir_all(folder)?;
        let id = stamp().to_string();
        let temp = folder.join(format!(".{id}.partial"));
        fs::create_dir(&temp)?;
        for p in &self.phases {
            let mut csv = String::from("Mode,Seconds,CPUPercent,WorkingSetMiB,PrivateMiB\r\n");
            for r in &p.rows {
                csv += &format!(
                    "{:?},{:.4},{:.5},{:.3},{:.3}\r\n",
                    p.mode, r.seconds, r.cpu_percent, r.working_set_mib, r.private_mib
                );
            }
            fs::write(temp.join(format!("{:?}.csv", p.mode)), csv)?;
        }
        fs::write(temp.join("Summary.txt"), self.summary())?;
        fs::write(temp.join("Report.json"), serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, folder.join(id))
    }
}
fn history(dir: &Path) -> Vec<(String, Report)> {
    let mut list = vec![];
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if !id.bytes().all(|x| x.is_ascii_digit()) || !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            if let Some(report) = fs::read(e.path().join("Report.json"))
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
            {
                list.push((id, report))
            }
        }
    }
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list
}
fn delete(dir: &Path, id: &str) -> std::io::Result<()> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let path = dir.join(id);
    if !path.symlink_metadata()?.is_dir() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    // Do not partially erase a report when a folder contains the user's own files.
    for entry in fs::read_dir(&path)? {
        let entry = entry?;
        if !entry.file_type()?.is_file()
            || !matches!(
                entry.file_name().to_str(),
                Some("Hidden.csv" | "Visible.csv" | "Summary.txt" | "Report.json")
            )
        {
            return Err(std::io::Error::other(
                "This folder contains extra files. Move them elsewhere before deleting the report.",
            ));
        }
    }
    for name in ["Hidden.csv", "Visible.csv", "Summary.txt", "Report.json"] {
        if let Err(e) = fs::remove_file(path.join(name)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    fs::remove_dir(path)
}
pub fn open(path: &Path) -> Result<String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok("Opened results folder".into())
}
struct Run {
    report: Report,
    entered: Instant,
    baseline: Option<(Instant, f64)>,
}
impl Run {
    fn begin(&mut self, mode: State) {
        self.entered = Instant::now();
        self.baseline = None;
        self.report.phases.push(Phase {
            mode,
            stats: Stats::default(),
            rows: vec![],
        });
    }
    fn mode(&self) -> State {
        self.report.phases.last().unwrap().mode
    }
    fn remaining(&self) -> f64 {
        match self.baseline {
            None => WARM as f64 - self.entered.elapsed().as_secs_f64(),
            Some((start, _)) => {
                self.report.duration_per_phase_s as f64 - start.elapsed().as_secs_f64()
            }
        }
        .max(0.)
    }
    fn step(&mut self, ctx: &Context, d: &impl Dashboard) -> Result<bool> {
        let mode = self.mode();
        let actual = d.state();
        if actual != mode {
            if mode == State::Hidden && actual == State::Visible {
                return Err("Cancelled".into());
            }
            return Err(format!("Expected {mode:?}, detected {actual:?}"));
        }
        let delay = if let Some((start, prev)) = self.baseline {
            let p = self.report.phases.last_mut().unwrap();
            let elapsed = start.elapsed().as_secs_f64();
            let target = (p.stats.seconds + 2.).min(self.report.duration_per_phase_s as f64);
            if elapsed >= target {
                if elapsed - p.stats.seconds > 5. {
                    return Err("Sampling interrupted".into());
                }
                let r = counters()?;
                p.record(elapsed, r.cpu - prev, &r, self.report.logical_processors);
                self.baseline = Some((start, r.cpu));
                if elapsed >= self.report.duration_per_phase_s as f64 {
                    if mode == State::Hidden {
                        p.stats.hidden_pass = Some(p.stats.avg[0] < 1.);
                    }
                    if mode == State::Visible && self.report.plan == Plan::Full {
                        self.begin(State::Hidden);
                        d.present(ctx, true)?;
                        return Ok(false);
                    }
                    return Ok(true);
                }
                2_f64.min(self.report.duration_per_phase_s as f64 - elapsed)
            } else {
                target - elapsed
            }
        } else if self.entered.elapsed() >= Duration::from_secs(WARM) {
            self.baseline = Some((Instant::now(), counters()?.cpu));
            2.
        } else {
            self.remaining()
        };
        ctx.request_repaint_after(Duration::from_secs_f64(
            delay.min(if mode == State::Visible { 1. } else { 2. }),
        ));
        Ok(false)
    }
}
pub struct Panel {
    pub seconds: u64,
    pub records: Vec<(String, Report)>,
    pub selected: usize,
    pub compare: Option<usize>,
    pub confirm: bool,
    run: Option<Run>,
    auto: Option<u64>,
    loaded: bool,
    pub unsaved: Option<Report>,
}
impl Default for Panel {
    fn default() -> Self {
        let auto = std::env::args()
            .find_map(|s| s.strip_prefix("--benchmark-full=")?.parse::<u64>().ok())
            .filter(|n| (10..=600).contains(n));
        Self {
            seconds: auto.unwrap_or(60),
            records: vec![],
            selected: 0,
            compare: None,
            confirm: false,
            run: None,
            auto,
            loaded: false,
            unsaved: None,
        }
    }
}
impl Panel {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }
    pub fn load(&mut self) {
        if !self.loaded {
            self.records = history(&root());
            self.loaded = true;
        }
    }
    pub fn progress(&self) -> Option<(String, f32)> {
        let r = self.run.as_ref()?;
        let settling = r.baseline.is_none();
        let remaining = r.remaining();
        let length = r.report.duration_per_phase_s as f64 + WARM as f64;
        let total = if r.report.plan == Plan::Full { 2 } else { 1 };
        let phase = r.report.phases.len();
        let left = remaining
            + if settling {
                r.report.duration_per_phase_s as f64
            } else {
                0.
            }
            + (total - phase) as f64 * length;
        Some((
            format!(
                "{:?}   {}   {phase}/{total}   {:.0} s remaining",
                r.mode(),
                if settling { "Settling" } else { "Measuring" },
                left.ceil()
            ),
            (1. - left / (total as f64 * length)) as f32,
        ))
    }
    pub fn start(&mut self, ctx: &Context, d: &Desktop, plan: Plan) -> Result<()> {
        if self.run.is_some() {
            return Err("Benchmark already running".into());
        }
        if !plan.available(d.tray_ready()) {
            return Err("System tray unavailable. Run Visible Benchmark or reopen Companion from your Windows desktop.".into());
        }
        self.load();
        self.confirm = false;
        let mut r = Run {
            report: Report::new(plan, self.seconds),
            entered: Instant::now(),
            baseline: None,
        };
        r.begin(if plan == Plan::Hidden {
            State::Hidden
        } else {
            State::Visible
        });
        self.run = Some(r);
        if let Err(e) = d.present(ctx, plan == Plan::Hidden) {
            return self.finish(ctx, d, Err(e)).map(|_| ());
        }
        Ok(())
    }
    pub fn finish(&mut self, ctx: &Context, d: &Desktop, result: Result<()>) -> Result<String> {
        let mut report = self.run.take().ok_or("No active benchmark")?.report;
        let restored = d.present(ctx, false).and_then(|_| {
            if d.state() == State::Visible {
                Ok(())
            } else {
                Err("Dashboard restoration failed".into())
            }
        });
        let outcome = restored.and(result);
        report.status = match &outcome {
            Ok(()) => "Completed".into(),
            Err(s) if s == "Cancelled" => s.clone(),
            Err(e) => format!("Failed - {e}"),
        };
        self.selected = 0;
        self.compare = None;
        self.confirm = false;
        if let Err(e) = report.write(&root()) {
            self.unsaved = Some(report);
            return Err(format!("Could not save results: {e}"));
        }
        self.unsaved = None;
        self.records = history(&root());
        match outcome {
            Err(s) if s == "Cancelled" => Ok("Benchmark cancelled. Partial results saved.".into()),
            other => other.map(|_| "Benchmark complete. Results saved.".into()),
        }
    }
    pub fn tick(&mut self, ctx: &Context, d: &Desktop) -> Option<Result<String>> {
        if self.auto.is_some() && d.state() == State::Visible {
            self.auto = None;
            if let Err(e) = self.start(ctx, d, Plan::Full) {
                return Some(Err(e));
            }
        }
        let step = self.run.as_mut()?.step(ctx, d);
        match step {
            Ok(false) => None,
            other => Some(self.finish(ctx, d, other.map(|_| ()))),
        }
    }
    pub fn remove(&mut self) -> Result<String> {
        let id = &self.records.get(self.selected).ok_or("Select a report")?.0;
        delete(&root(), id).map_err(|e| e.to_string())?;
        self.records.remove(self.selected);
        self.selected = 0;
        self.confirm = false;
        self.compare = None;
        Ok("Benchmark deleted".into())
    }
    pub fn export(&self) -> Result<String> {
        let report = &self.records.get(self.selected).ok_or("Select a report")?.1;
        let dest = root().join("Exports");
        report.write(&dest).map_err(|e| e.to_string())?;
        open(&dest)?;
        Ok("Report exported to the Exports folder".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn phase(mode: State) -> Phase {
        Phase {
            mode,
            stats: Stats::default(),
            rows: vec![],
        }
    }
    #[test]
    fn normalised_cpu_memory_and_peaks() {
        let mut p = phase(State::Hidden);
        p.record(
            2.,
            0.16,
            &Reading {
                cpu: 0.,
                ws: 120.,
                private: 100.,
            },
            8,
        );
        p.record(
            4.,
            0.32,
            &Reading {
                cpu: 0.,
                ws: 80.,
                private: 120.,
            },
            8,
        );
        assert_eq!(p.stats.avg, [1.5, 100., 110.]);
        assert_eq!(p.stats.peak, [2., 120., 120.]);
        assert_eq!(p.stats.count, 2);
        let live = counters().unwrap();
        assert!(live.ws > 0. && live.private > 0. && live.cpu >= 0.);
    }
    #[test]
    fn reports_persist_export_and_delete() {
        let dir = std::env::temp_dir().join(format!(
            "refract-reports-{}-{}",
            std::process::id(),
            stamp()
        ));
        let dest = dir.join("Exports");
        let mut r = Report::new(Plan::Full, 60);
        r.status = "Completed".into();
        for mode in [State::Visible, State::Hidden] {
            let mut p = phase(mode);
            p.record(
                2.,
                0.01,
                &Reading {
                    cpu: 0.,
                    ws: 120.,
                    private: 100.,
                },
                8,
            );
            r.phases.push(p);
        }
        r.write(&dir).unwrap();
        let list = history(&dir);
        assert_eq!(list.len(), 1);
        let (id, saved) = &list[0];
        assert_eq!(saved.summary(), r.summary());
        saved.write(&dest).unwrap();
        let copy = history(&dest);
        for name in ["Visible.csv", "Hidden.csv", "Report.json", "Summary.txt"] {
            assert_eq!(
                fs::read(dir.join(id).join(name)).unwrap(),
                fs::read(dest.join(&copy[0].0).join(name)).unwrap()
            );
        }
        assert!(delete(&dir, "../").is_err());
        let notes = dir.join(id).join("notes.txt");
        fs::write(&notes, "keep").unwrap();
        assert!(delete(&dir, id).is_err());
        assert!(dir.join(id).join("Report.json").exists());
        fs::remove_file(notes).unwrap();
        delete(&dir, id).unwrap();
        assert!(history(&dir).is_empty());
        assert_eq!(history(&dest).len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn overlap_rejected() {
        let ctx = Context::default();
        let mut b = Panel::default();
        assert_eq!(b.seconds, 60);
        let mut r = Run {
            report: Report::new(Plan::Full, 60),
            entered: Instant::now(),
            baseline: None,
        };
        r.begin(State::Visible);
        b.run = Some(r);
        let d = Desktop::new(&ctx);
        assert_eq!(
            b.start(&ctx, &d, Plan::Hidden).unwrap_err(),
            "Benchmark already running"
        );
        assert_eq!(b.run.unwrap().mode(), State::Visible);
    }
    #[test]
    fn independent_tool_requires_dashboard_identity() {
        let s = include_str!("../scripts/Benchmark.ps1");
        assert!(!s.contains("MainWindowHandle"));
        for key in [
            "RefractCompanion.Dashboard.v1",
            "IsIconic",
            "IsWindowVisible",
            "GetWindowThreadProcessId",
            "Confirm-WindowMode",
        ] {
            assert!(s.contains(key));
        }
    }
}

// Keep the scheduler independent from window creation for deterministic transition tests.
trait Dashboard {
    fn state(&self) -> State;
    fn present(&self, ctx: &Context, hidden: bool) -> Result<()>;
}
impl Dashboard for Desktop {
    fn state(&self) -> State {
        Desktop::state(self)
    }
    fn present(&self, ctx: &Context, hidden: bool) -> Result<()> {
        Desktop::present(self, ctx, hidden)
    }
}
#[test]
fn transitions_cancel_and_state_mismatch() {
    use std::cell::Cell;
    struct Fake(Cell<State>);
    impl Dashboard for Fake {
        fn state(&self) -> State {
            self.0.get()
        }
        fn present(&self, _: &Context, hidden: bool) -> Result<()> {
            self.0.set(if hidden {
                State::Hidden
            } else {
                State::Visible
            });
            Ok(())
        }
    }
    let ctx = Context::default();
    let d = Fake(Cell::new(State::Visible));
    let mut r = Run {
        report: Report::new(Plan::Full, 2),
        entered: Instant::now(),
        baseline: None,
    };
    r.begin(State::Visible);
    assert!(!r.step(&ctx, &d).unwrap());
    assert!(r.baseline.is_none());
    r.entered -= Duration::from_secs(6);
    assert!(!r.step(&ctx, &d).unwrap());
    r.baseline.as_mut().unwrap().0 -= Duration::from_secs(2);
    assert!(!r.step(&ctx, &d).unwrap());
    assert_eq!(d.state(), State::Hidden);
    assert!(r.baseline.is_none());
    d.0.set(State::Minimised);
    assert!(r.step(&ctx, &d).unwrap_err().contains("Minimised"));
    d.0.set(State::Visible);
    assert_eq!(r.step(&ctx, &d).unwrap_err(), "Cancelled");
    d.0.set(State::Hidden);
    r.baseline = Some((
        Instant::now() - Duration::from_secs(2),
        counters().unwrap().cpu,
    ));
    assert!(r.step(&ctx, &d).unwrap());
    assert_eq!(r.report.phases.len(), 2);
    assert!(r.report.phases[1].stats.hidden_pass.is_some());
}

impl Plan {
    pub fn available(self, tray: bool) -> bool {
        tray || self == Self::Visible
    }
}
#[test]
fn tray_preflight() {
    assert!(Plan::Visible.available(false));
    for plan in [Plan::Hidden, Plan::Full] {
        assert!(!plan.available(false));
        assert!(plan.available(true));
    }
}
