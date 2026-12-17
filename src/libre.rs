use super::Pair;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};
static RETRY: AtomicBool = AtomicBool::new(false);
pub(crate) fn retry() {
    RETRY.store(true, Ordering::Release);
}
static ELEVATE: AtomicBool = AtomicBool::new(false);
pub(crate) fn request_access() {
    ELEVATE.store(true, Ordering::Release);
}
pub(crate) fn needs_access(detail: &str) -> bool {
    detail.starts_with("Admin no |") && detail.contains("Access denied (5)")
}
pub(crate) fn offer_access(detail: &str, status: &str, elevated: bool, readings_ready: bool) -> bool {
    !elevated && !readings_ready
        && (needs_access(detail) || status == "Waiting for Windows approval")
}

#[test]
fn access_shortcut_only_offers_scoped_permission_when_needed() {
    let denied = "Admin no | PawnIO started (problem 0) | Access denied (5)";
    assert!(offer_access(denied, "No CPU readings", false, false));
    assert!(offer_access("", "Waiting for Windows approval", false, false));
    assert!(!offer_access(denied, "Connected", false, true));
    assert!(!offer_access(denied, "Connected", true, false));
    assert!(!offer_access("Admin no | PawnIO not installed", "No CPU readings", false, false));
    assert!(!offer_access("Admin no | Access OK", "Checking sensors", false, false));
}

const EXE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/CompanionSensors.exe"));
const EMPTY: Pair = (None, None);
fn parse(line: &str) -> Option<Pair> {
    let mut it = line.split_whitespace();
    if it.next() != Some("cpu") {
        return None;
    }
    let t = it.next()?.parse::<f64>().ok()?;
    let w = it.next()?.parse::<f64>().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((
        (t > 0. && t <= 130.).then_some(t),
        (w > 0. && w <= 1000.).then_some(w),
    ))
}
struct Reader {
    child: Child,
    rx: Receiver<String>,
    path: PathBuf,
    driver: String,
    readings: String,
}
impl Reader {
    fn start() -> std::io::Result<Self> {
        Self::launch(None)
    }
    fn launch(mode: Option<&str>) -> std::io::Result<Self> {
        let dir = crate::path().with_file_name("SensorRuntime");
        fs::create_dir_all(&dir)?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = dir.join(format!(
            "CompanionSensors-{}-{nonce}.exe",
            std::process::id()
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(EXE)?;
        drop(file);
        let mut cmd = Command::new(&path);
        if let Some(arg) = mode {
            cmd.arg(arg);
        }
        let mut child = cmd
            .current_dir(&dir)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .inspect_err(|_e| {
                let _ = fs::remove_file(&path);
            })?;
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            rx,
            path,
            driver: String::new(),
            readings: String::new(),
        })
    }
    fn read(&mut self) -> Result<Pair, &'static str> {
        self.child
            .stdin
            .as_mut()
            .ok_or("Reader closed")?
            .write_all(b"read\n")
            .map_err(|_| "Reader stopped")?;
        let mut line = self
            .rx
            .recv_timeout(Duration::from_millis(if self.readings.is_empty() {
                4000
            } else {
                1800
            }))
            .map_err(|_| "Reader timed out or stopped")?;
        if let Some(info) = line.strip_prefix("driver ") {
            self.driver = info.to_owned();
            line = self
                .rx
                .recv_timeout(Duration::from_secs(4))
                .map_err(|_| "Library startup timed out")?;
        }
        let (data, names) = line.split_once('|').unwrap_or((&line, ""));
        self.readings = if line.starts_with("error ") {
            line.clone()
        } else {
            names.to_owned()
        };
        parse(data).ok_or("CPU access failed")
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..36 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.path);
    }
}
#[derive(Default)]
pub(super) struct Libre {
    reader: Option<Reader>,
    misses: u8,
    pub(super) detail: String,
    pending: Option<(Reader, std::time::Instant)>,
    pub(super) elevated: bool,
    stopped: Option<&'static str>,
}
fn handshake(line: &str) -> Result<&str, &'static str> {
    if line == "cancelled" {
        return Err("Request cancelled");
    }
    line.strip_prefix("driver ")
        .filter(|v| v.starts_with("Admin yes |"))
        .ok_or("Permission request failed")
}
impl Libre {
    fn check_request(&mut self) -> Option<&'static str> {
        let (reader, start) = self.pending.as_mut()?;
        let result = match reader.rx.try_recv() {
            Ok(line) => handshake(&line).map(str::to_owned),
            Err(mpsc::TryRecvError::Empty) if start.elapsed() < Duration::from_secs(120) => {
                return Some("Waiting for Windows approval")
            }
            _ => Err("Request expired or reader closed"),
        };
        let (mut new, _) = self.pending.take().unwrap();
        match result {
            Ok(info) => {
                new.driver = info;
                self.reader = Some(new);
                self.elevated = true;
                self.stopped = None;
                self.misses = 0;
                None
            }
            Err(reason) => {
                self.stopped = Some(reason);
                Some(reason)
            }
        }
    }
    pub(super) fn poll(&mut self) -> (Pair, &'static str) {
        if ELEVATE.swap(false, Ordering::AcqRel)
            && self.pending.is_none()
            && !self.elevated
            && needs_access(&self.detail)
        {
            self.reader = None;
            RETRY.store(false, Ordering::Release);
            match Reader::launch(Some("--request")) {
                Ok(new) => self.pending = Some((new, std::time::Instant::now())),
                Err(_) => self.stopped = Some("Reader could not start"),
            }
        }
        if self.pending.is_some() {
            RETRY.store(false, Ordering::Release);
        }
        if let Some(status) = self.check_request() {
            return (EMPTY, status);
        }
        if RETRY.swap(false, Ordering::AcqRel) {
            *self = Self::default();
        }
        if let Some(reason) = self.stopped {
            return (EMPTY, reason);
        }
        if self.reader.is_none() {
            self.reader = Reader::start().ok();
        }
        let result = self
            .reader
            .as_mut()
            .ok_or("Reader could not start")
            .and_then(Reader::read);
        if let Some(reader) = &self.reader {
            self.detail = format!("{} | {}", reader.driver, reader.readings);
        }
        match result {
            Ok(pair) if pair != EMPTY => {
                self.misses = 0;
                return (pair, "Connected");
            }
            Ok(_) => {
                self.misses += 1;
                if self.misses < 4 {
                    return (EMPTY, "Checking sensors");
                }
                self.stopped = Some("No CPU readings")
            }
            Err(reason) => self.stopped = Some(reason),
        }
        self.reader = None;
        self.elevated = false;
        (EMPTY, self.stopped.unwrap())
    }
}
#[test]
fn valid_readings_only() {
    assert_eq!(parse("cpu 51.2 43"), Some((Some(51.2), Some(43.))));
    assert_eq!(parse("cpu 0 34"), Some((None, Some(34.))));
    assert_eq!(parse("cpu NaN 1500"), Some(EMPTY));
    assert_eq!(parse("error"), None);
}
#[test]
fn embedded_reader_launches() {
    let mut r = Reader::start().unwrap();
    let path = r.path.clone();
    let pair = r.read().unwrap();
    println!("LHM sample {pair:?} {} {}", r.driver, r.readings);
    assert!(r.driver.contains("Admin"));
    drop(r);
    assert!(!path.exists());
}

#[test]
fn stopped_reader_stays_idle() {
    let mut l = Libre {
        stopped: Some("No CPU readings"),
        ..Default::default()
    };
    assert_eq!(l.poll(), (EMPTY, "No CPU readings"));
    assert!(l.reader.is_none());
}

#[test]
fn permission_states() {
    assert!(needs_access(
        "Admin no | PawnIO 2.2 started | Access denied (5)"
    ));
    assert!(!needs_access("Admin yes | Access denied (5)"));
    assert!(!needs_access("Admin no | Device missing (2)"));
    assert_eq!(handshake("cancelled"), Err("Request cancelled"));
    assert!(handshake("driver Admin no | Access OK").is_err());
    assert!(handshake("driver Admin yes | Access OK").is_ok());
}
#[test]
fn local_bridge_roundtrip() {
    let mut r = Reader::launch(Some("--bridge-test")).unwrap();
    let path = r.path.clone();
    let _ = r.read().unwrap();
    assert!(r.driver.starts_with("Admin "));
    let _ = r.read().unwrap();
    assert!(r.readings.contains(" C / "));
    drop(r);
    assert!(!path.exists());
}
