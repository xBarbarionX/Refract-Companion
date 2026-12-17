use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thresholds {
    pub low: u8,
    pub critical: u8,
}
impl Default for Thresholds {
    fn default() -> Self {
        Self {
            low: 20,
            critical: 10,
        }
    }
}
impl Thresholds {
    pub fn clean(&mut self) {
        self.low = self.low.clamp(2, 100);
        // Store the user's preference independently of temporary Low edits.
        self.critical = self.critical.clamp(1, 99);
    }
    pub fn active_critical(&self) -> u8 {
        self.critical.min(self.low - 1)
    }
    pub fn edit_critical(&mut self, value: u8) {
        let next = value.clamp(1, self.low - 1);
        if next != self.active_critical() {
            self.critical = next;
        }
    }
}
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredConfig")]
pub struct Config {
    pub excluded: [bool; 3],
    pub enabled: bool,
    pub headset: Thresholds,
    pub controllers: Thresholds,
    pub trackers: Thresholds,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredConfig {
    excluded: [bool; 3],
    enabled: bool,
    low: Option<u8>,
    critical: Option<u8>,
    headset: Option<Thresholds>,
    controllers: Option<Thresholds>,
    trackers: Option<Thresholds>,
}
impl From<StoredConfig> for Config {
    fn from(s: StoredConfig) -> Self {
        let mut legacy = Thresholds::default();
        if let Some(v) = s.low {
            legacy.low = v;
        }
        if let Some(v) = s.critical {
            legacy.critical = v;
        }
        let mut result = Self {
            enabled: s.enabled,
            excluded: s.excluded,
            headset: s.headset.unwrap_or(legacy),
            controllers: s.controllers.unwrap_or(legacy),
            trackers: s.trackers.unwrap_or(legacy),
        };
        result.clean();
        result
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Preset {
    HeadsetOnly,
    HeadsetAndControllers,
    FullBody,
}

impl Preset {
    pub(crate) const ALL: [Self; 3] = [
        Self::HeadsetOnly,
        Self::HeadsetAndControllers,
        Self::FullBody,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::HeadsetOnly => "Headset only",
            Self::HeadsetAndControllers => "Headset + controllers",
            Self::FullBody => "Full body",
        }
    }

    pub(crate) fn preview(self, current: &Config, replace_thresholds: bool) -> Config {
        let mut preview = current.clone();
        preview.enabled = true;
        preview.excluded = match self {
            Self::HeadsetOnly => [false, true, true],
            Self::HeadsetAndControllers => [false, false, true],
            Self::FullBody => [false; 3],
        };
        if replace_thresholds {
            for (excluded, thresholds) in preview.excluded.into_iter().zip([
                &mut preview.headset,
                &mut preview.controllers,
                &mut preview.trackers,
            ]) {
                if !excluded {
                    *thresholds = Thresholds::default();
                }
            }
        }
        preview
    }
}

impl Config {
    fn includes(&self, k: Kind) -> bool {
        self.enabled && !self.excluded[k as usize]
    }
    pub fn clean(&mut self) {
        self.headset.clean();
        self.controllers.clean();
        self.trackers.clean();
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Headset,
    Controller,
    Tracker,
}
struct Reading {
    kind: Kind,
    key: String,
    label: String,
    percent: u8,
    charging: Option<bool>,
}
#[derive(Default, Clone)]
struct Policy {
    seen: HashMap<(Kind, String), (u8, Instant)>,
}
impl Policy {
    fn evaluate(
        &mut self,
        rows: &[Reading],
        cfg: &Config,
        now: Instant,
    ) -> Option<serde_json::Value> {
        if !cfg.enabled {
            return None;
        }
        self.seen
            .retain(|_, (_, t)| now.duration_since(*t) < Duration::from_secs(1800));
        let mut names = Vec::new();
        let mut critical = false;
        for r in rows {
            if !cfg.includes(r.kind) {
                continue;
            }
            let (old, time) = self.seen.entry((r.kind, r.key.clone())).or_insert((0, now));
            *time = now;
            let cfg = match r.kind {
                Kind::Headset => cfg.headset,
                Kind::Controller => cfg.controllers,
                Kind::Tracker => cfg.trackers,
            };
            if r.percent >= cfg.low.saturating_add(3) {
                *old = 0
            } else if *old == 2 && r.percent >= cfg.active_critical().saturating_add(3) {
                *old = 1
            }
            if r.charging != Some(false) {
                continue;
            }
            let level = if r.percent <= cfg.active_critical() {
                2
            } else if r.percent <= cfg.low {
                1
            } else {
                0
            };
            if level > *old {
                *old = level;
                critical |= level == 2;
                names.push(format!("{} {}%", r.label, r.percent));
            }
        }
        if names.is_empty() {
            return None;
        }
        super::notifications::payload(
            if critical {
                "Critical VR battery"
            } else {
                "Low VR battery"
            },
            &names.join(", "),
            if critical { "error" } else { "warning" },
            8.,
            None,
        )
        .ok()
    }
}
type Batch = Result<Vec<Reading>, String>;
#[derive(Default)]
pub struct Monitor {
    excluded: [bool; 3],
    worker: Option<(Receiver<Batch>, mpsc::Sender<()>)>,
    policy: Policy,
    rollback: Option<Policy>,
    pub status: String,
}
impl Monitor {
    fn prepare(&mut self, rows: &[Reading], cfg: &Config) -> Option<serde_json::Value> {
        let previous = self.policy.clone();
        let payload = self.policy.evaluate(rows, cfg, Instant::now())?;
        self.rollback = Some(previous);
        Some(payload)
    }
    pub fn delivery(&mut self, success: bool) {
        if let Some(old) = self.rollback.take() {
            if !success {
                self.policy = old;
            }
        }
    }
    pub fn tick(&mut self, c: &Config, ready: bool) -> Option<serde_json::Value> {
        if self.excluded != c.excluded {
            self.excluded = c.excluded;
            self.policy.seen.retain(|(k, _), _| c.includes(*k));
            if let Some(old) = &mut self.rollback {
                old.seen.retain(|(k, _), _| c.includes(*k));
            }
            self.status = "Updating selected batteries...".into();
        }
        if !c.enabled || c.excluded == [true; 3] {
            self.worker = None;
            self.rollback = None;
            self.policy.seen.clear();
            self.status = if c.enabled {
                "Select at least one device group below.".into()
            } else {
                String::new()
            };
            return None;
        }
        if self.worker.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            let (stop, quit) = mpsc::channel();
            self.worker = Some((rx, stop));
            self.status = "Looking for SteamVR…".into();
            std::thread::spawn(move || loop {
                // A rapid off/on toggle must not initialise OpenVR concurrently.
                static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let batch = {
                    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
                    scan()
                };
                if tx.send(batch).is_err() {
                    break;
                }
                if !matches!(
                    quit.recv_timeout(Duration::from_secs(15)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            });
        }
        match self.worker.as_ref()?.0.try_recv() {
            Ok(Ok(mut rows)) => {
                rows.retain(|r| c.includes(r.kind));
                self.status = if rows.is_empty() {
                    "No selected devices reporting charge. Check SteamVR and device connections."
                        .into()
                } else {
                    rows.iter()
                        .map(|r| {
                            format!(
                                "{} {}%{}",
                                r.label,
                                r.percent,
                                match r.charging {
                                    Some(true) => " (charging)",
                                    None => " (charging unknown)",
                                    _ => "",
                                }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" · ")
                };
                if ready {
                    return self.prepare(&rows, c);
                }
            }
            Ok(Err(e)) => self.status = e,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.worker = None;
                self.status = "Battery reader stopped".into()
            }
            _ => {}
        }
        None
    }
}
#[cfg(not(windows))]
fn scan() -> Batch {
    Err("OpenVR monitoring requires Windows.".into())
}

#[cfg(windows)]
pub(crate) fn runtime_dll() -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let paths = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?)
        .join("openvr/openvrpaths.vrpath");
    let config: serde_json::Value = serde_json::from_slice(
        &std::fs::read(paths).map_err(|_| "Start SteamVR to register its runtime")?,
    )
    .map_err(|_| "Invalid OpenVR runtime settings")?;
    config["runtime"]
        .as_array()
        .ok_or("No OpenVR runtime")?
        .iter()
        .filter_map(|v| v.as_str())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("bin/win64/openvr_api.dll"))
        .find(|p| p.is_file())
        .ok_or_else(|| "SteamVR win64 OpenVR DLL unavailable".into())
}
#[cfg(windows)]
fn scan() -> Batch {
    use libloading::Library;
    use crate::steamvr_dashboard::{VR_LOCK, OVERLAY_OWNS_VR};
    let _guard=VR_LOCK.lock().unwrap_or_else(|p|p.into_inner());
    let dll=runtime_dll()?;
    // Only use the registered runtime, never search the current directory.
    let lib = unsafe { Library::new(dll) }.map_err(|e| e.to_string())?;
    unsafe { read_system(&lib, !OVERLAY_OWNS_VR.load(std::sync::atomic::Ordering::Acquire)) }
}
#[cfg(windows)]
#[repr(C)]
struct System {
    // Valve IVRSystem_022 C FnTable, slots 0..17 precede controller role.
    prefix: [usize; 18],
    role: unsafe extern "system" fn(u32) -> i32,
    class: unsafe extern "system" fn(u32) -> i32,
    connected: unsafe extern "system" fn(u32) -> bool,
    boolean: unsafe extern "system" fn(u32, i32, *mut i32) -> bool,
    float: unsafe extern "system" fn(u32, i32, *mut i32) -> f32,
    unused: [usize; 4],
    string: unsafe extern "system" fn(u32, i32, *mut u8, u32, *mut i32) -> u32,
}
#[cfg(windows)]
unsafe fn read_system(lib: &libloading::Library, owns_session: bool) -> Batch {
    type Shutdown = unsafe extern "C" fn();
    struct Guard(Shutdown);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe { (self.0)() }
        }
    }
    let init = lib
        .get::<unsafe extern "C" fn(*mut i32, i32) -> u32>(b"VR_InitInternal\0")
        .map_err(|e| e.to_string())?;
    let stop = lib
        .get::<Shutdown>(b"VR_ShutdownInternal\0")
        .map_err(|e| e.to_string())?;
    let get = lib
        .get::<unsafe extern "C" fn(*const u8, *mut i32) -> *const System>(
            b"VR_GetGenericInterface\0",
        )
        .map_err(|e| e.to_string())?;
    let mut err = 0;
    let _guard = if owns_session {
        init(&mut err, 3); // VRApplication_Background never starts SteamVR
        if err != 0 { return Err(format!("Waiting for SteamVR (OpenVR {err})")); }
        Some(Guard(*stop))
    } else { None };
    let ptr = get(c"FnTable:IVRSystem_022".as_ptr().cast(), &mut err);
    if err != 0 || ptr.is_null() {
        return Err("IVRSystem_022 unavailable".into());
    }
    let sys = &*ptr;
    scan_devices(sys)
}

#[cfg(windows)]
unsafe fn scan_devices(sys: &System) -> Batch {
    let mut err;
    let mut rows = vec![];
    for i in 0..64 {
        let class = (sys.class)(i);
        if !matches!(class, 1..=3) || !(sys.connected)(i) {
            continue;
        }
        err = 0;
        let battery = (sys.float)(i, 1012, &mut err);
        if err != 0 || !(0.0..=1.0).contains(&battery) {
            continue;
        }
        let charging = (sys.boolean)(i, 1011, &mut err);
        let charging = (err == 0).then_some(charging);
        err = 0;
        let mut buf = [0u8; 256];
        let n = (sys.string)(i, 1002, buf.as_mut_ptr(), 256, &mut err) as usize;
        let key = if err == 0 && (2..=256).contains(&n) {
            String::from_utf8_lossy(&buf[..n - 1]).into_owned()
        } else {
            format!("slot-{class}-{i}")
        };
        let label = if class == 1 {
            "Headset".into()
        } else if class == 3 {
            format!("Tracker #{i}")
        } else {
            match (sys.role)(i) {
                1 => "Left controller".into(),
                2 => "Right controller".into(),
                _ => format!("Controller #{i}"),
            }
        };
        rows.push(Reading {
            kind: match class {
                1 => Kind::Headset,
                2 => Kind::Controller,
                _ => Kind::Tracker,
            },
            key,
            label,
            percent: (battery * 100.).round() as u8,
            charging,
        });
    }
    Ok(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn r(p: u8, c: bool) -> Reading {
        Reading {
            kind: Kind::Tracker,
            key: "s".into(),
            label: "Tracker".into(),
            percent: p,
            charging: Some(c),
        }
    }
    #[test]
    fn failed_delivery_retries_once_connected() {
        let cfg = Config {
            enabled: true,
            ..Default::default()
        };
        let mut m = Monitor::default();
        assert!(m.prepare(&[r(14, false)], &cfg).is_some());
        m.delivery(false);
        assert!(m.prepare(&[r(14, false)], &cfg).is_some());
        m.delivery(true);
        assert!(m.prepare(&[r(14, false)], &cfg).is_none());
        m.tick(&Config::default(), false);
        assert!(m.prepare(&[r(14, false)], &cfg).is_some());
    }
    #[test]
    fn low_drag_preserves_preference_across_save() {
        let mut c = Config {
            headset: Thresholds {
                low: 60,
                critical: 15,
            },
            ..Default::default()
        };
        for (low, expected) in [
            (45, 15),
            (16, 15),
            (15, 14),
            (4, 3),
            (2, 1),
            (5, 4),
            (30, 15),
            (60, 15),
        ] {
            c.headset.low = low;
            c.clean();
            c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
            assert_eq!(c.headset.active_critical(), expected);
            assert_eq!(c.headset.critical, 15);
            assert_eq!(c.controllers, Thresholds::default());
            assert_eq!(c.trackers, Thresholds::default());
        }
    }
    #[test]
    fn explicit_critical_edit_replaces_preference() {
        let mut t = Thresholds {
            low: 10,
            critical: 15,
        };
        t.edit_critical(9);
        assert_eq!(t.critical, 15);
        t.edit_critical(6);
        t.low = 60;
        assert_eq!(t.active_critical(), 6);
    }
    #[test]
    fn alert_uses_temporary_cap() {
        let mut cfg = Config {
            enabled: true,
            ..Default::default()
        };
        cfg.trackers = Thresholds {
            low: 5,
            critical: 15,
        };
        let mut p = Policy::default();
        for (pct, level) in [(5, "warning"), (4, "error")] {
            assert_eq!(
                p.evaluate(&[r(pct, false)], &cfg, Instant::now()).unwrap()["level"],
                level
            );
        }
    }
    #[test]
    fn migrate_and_roundtrip() {
        let mut c: Config =
            serde_json::from_str(r#"{"enabled":true,"low":38,"critical":17}"#).unwrap();
        let old = Thresholds {
            low: 38,
            critical: 17,
        };
        assert_eq!([c.headset, c.controllers, c.trackers], [old; 3]);
        c.controllers.low = 12;
        c.trackers.critical = 4;
        c.clean();
        assert_eq!(c.controllers.active_critical(), 11);
        assert_eq!(c.headset, old);
        let saved = serde_json::to_string(&c).unwrap();
        assert!(c.enabled && c == serde_json::from_str(&saved).unwrap());
    }
    #[test]
    fn separate_device_levels() {
        let cfg = Config {
            enabled: true,
            headset: Thresholds {
                low: 40,
                critical: 25,
            },
            controllers: Thresholds {
                low: 25,
                critical: 12,
            },
            trackers: Thresholds {
                low: 15,
                critical: 5,
            },
            ..Default::default()
        };
        let mut policy = Policy::default();
        for (kind, p, expected) in [
            (Kind::Headset, 25, "error"),
            (Kind::Controller, 25, "warning"),
            (Kind::Tracker, 25, ""),
            (Kind::Tracker, 15, "warning"),
            (Kind::Controller, 12, "error"),
            (Kind::Tracker, 5, "error"),
        ] {
            let row = Reading {
                kind,
                ..r(p, false)
            };
            let result = policy.evaluate(&[row], &cfg, Instant::now());
            assert_eq!(
                result
                    .as_ref()
                    .and_then(|v| v["level"].as_str())
                    .unwrap_or(""),
                expected
            );
        }
    }
    #[test]
    fn transitions() {
        let mut policy = Policy::default();
        let mut cfg = Config::default();
        let t = Instant::now();
        assert!(policy.evaluate(&[r(5, false)], &cfg, t).is_none());
        cfg.enabled = true;
        for (p, c, expected) in [
            (19, true, ""),
            (20, false, "warning"),
            (21, false, ""),
            (19, false, ""),
            (10, false, "error"),
            (8, true, ""),
            (9, false, ""),
            (25, true, ""),
            (7, false, "error"),
        ] {
            assert_eq!(
                policy
                    .evaluate(&[r(p, c)], &cfg, t)
                    .map(|v| v["level"].as_str().unwrap().to_owned())
                    .unwrap_or_default(),
                expected
            );
            assert!(policy.evaluate(&[], &cfg, t).is_none());
        }
    }
    #[test]
    fn disabling_drops_reader() {
        let (tx, rx) = mpsc::sync_channel(1);
        let (stop, quit) = mpsc::channel();
        let mut m = Monitor {
            worker: Some((rx, stop)),
            ..Default::default()
        };
        tx.send(Ok(vec![r(7, false)])).unwrap();
        assert!(m.tick(&Config::default(), true).is_none());
        assert!(m.worker.is_none());
        assert!(quit.recv().is_err());
    }
    #[test]
    fn groups_devices() {
        let mut b = r(9, false);
        b.key = "b".into();
        let mut p = Policy::default();
        let c = Config {
            enabled: true,
            ..Default::default()
        };
        let v = p.evaluate(&[r(15, false), b], &c, Instant::now()).unwrap();
        assert_eq!(v["level"], "error");
        assert!(v["body"].as_str().unwrap().contains("15%"));
    }
}

#[cfg(all(test, windows))]
#[test]
fn mixed_openvr_devices() {
    unsafe extern "system" fn class(i: u32) -> i32 {
        match i {
            0 => 1,
            1 | 2 => 2,
            3..=6 => 3,
            _ => 4,
        }
    }
    unsafe extern "system" fn connected(i: u32) -> bool {
        i != 5
    }
    unsafe extern "system" fn role(i: u32) -> i32 {
        i as i32
    }
    unsafe extern "system" fn float(i: u32, _: i32, e: *mut i32) -> f32 {
        *e = 0;
        if i == 6 {
            f32::NAN
        } else {
            0.08 + i as f32 * 0.1
        }
    }
    unsafe extern "system" fn boolean(i: u32, _: i32, e: *mut i32) -> bool {
        *e = if i == 0 { 1 } else { 0 };
        i == 1
    }
    unsafe extern "system" fn string(_: u32, _: i32, _: *mut u8, _: u32, e: *mut i32) -> u32 {
        *e = 1;
        0
    }
    let sys = System {
        prefix: [0; 18],
        role,
        class,
        connected,
        boolean,
        float,
        unused: [0; 4],
        string,
    };
    let rows = unsafe { scan_devices(&sys) }.unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| (r.label.as_str(), r.percent))
            .collect::<Vec<_>>(),
        [
            ("Headset", 8),
            ("Left controller", 18),
            ("Right controller", 28),
            ("Tracker #3", 38),
            ("Tracker #4", 48)
        ]
    );
    assert_eq!(rows[0].charging, None);
    assert_eq!(
        rows.iter().map(|r| r.kind).collect::<Vec<_>>(),
        [
            Kind::Headset,
            Kind::Controller,
            Kind::Controller,
            Kind::Tracker,
            Kind::Tracker
        ]
    );
    let cfg = Config {
        enabled: true,
        ..Default::default()
    };
    assert!(Policy::default()
        .evaluate(&rows, &cfg, Instant::now())
        .is_none());
}

#[test]
fn selected_groups_round_trip() {
    let mut c: Config = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
    for k in [Kind::Headset, Kind::Controller, Kind::Tracker] {
        assert!(c.includes(k));
    }
    c.excluded = [true, false, true];
    let c: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(
        !c.includes(Kind::Headset) && c.includes(Kind::Controller) && !c.includes(Kind::Tracker)
    );
    let mut policy = Policy::default();
    for k in [Kind::Headset, Kind::Tracker, Kind::Controller] {
        let row = Reading {
            kind: k,
            label: "Test".into(),
            key: "test".into(),
            percent: 1,
            charging: Some(false),
        };
        assert_eq!(
            policy.evaluate(&[row], &c, Instant::now()).is_some(),
            k == Kind::Controller
        );
    }
}
