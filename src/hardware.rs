#[cfg(windows)]
#[path = "cpu.rs"]
mod cpu;
#[cfg(windows)]
#[path = "libre.rs"]
pub(crate) mod libre;
use nvml_wrapper::Nvml;
use std::{
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};
use sysinfo::System;
// The wizard can verify shared memory independently of provider priority.
// Let the probe expire even when the window is hidden or the guide is closed.
static VERIFY_HW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn verify_hw() {
    VERIFY_HW.store(2, std::sync::atomic::Ordering::Relaxed);
}
#[derive(Clone, Default)]
pub struct Sample {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub ram: Option<f64>,
    pub used_gib: [Option<f64>; 2],
    pub vram: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub cpu_power: Option<f64>,
    pub gpu_power: Option<f64>,
    pub hw_check: [Option<f64>; 2],
    pub libre_cpu: [bool; 2],
    pub elevated_reader: bool,
    pub libre_detail: String,
    pub libre_status: &'static str,
    pub native_cpu: [bool; 2],
}
pub struct Worker {
    samples: Receiver<Sample>,
    stop: mpsc::Sender<()>,
    done: Receiver<()>,
}
impl Worker {
    pub fn try_recv(&self) -> Result<Sample, mpsc::TryRecvError> {
        self.samples.try_recv()
    }
    pub fn shutdown(&self) {
        let _ = self.stop.send(());
        let _ = self.done.recv_timeout(Duration::from_millis(1600));
    }
}
pub fn start(ctx: eframe::egui::Context) -> Worker {
    let (stop, signals) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut sys = System::new();
        let mut nvml = None;
        #[cfg(windows)]
        let mut native = cpu::Native::default();
        #[cfg(all(windows, not(test)))]
        let mut libre = libre::Libre::default();
        let mut tick = 0u64;
        loop {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let mut s = Sample::default();
            if tick > 0 {
                s.cpu = Some(sys.global_cpu_usage() as f64);
            }
            if sys.total_memory() > 0 {
                s.used_gib[0] = Some(sys.used_memory() as f64 / 1073741824.);
                s.ram = Some(100.0 * sys.used_memory() as f64 / sys.total_memory() as f64);
            }
            if tick.is_multiple_of(10) && nvml.is_none() {
                nvml = Nvml::init().ok();
            }
            if let Some(n) = &nvml {
                if let Ok(d) = n.device_by_index(0) {
                    s.gpu = d.utilization_rates().ok().map(|v| v.gpu as f64);
                    s.gpu_temp = d
                        .temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu)
                        .ok()
                        .map(|v| v as f64);
                    s.gpu_power = d.power_usage().ok().map(|v| v as f64 / 1000.0);
                    s.vram = d.memory_info().ok().filter(|v| v.total > 0).map(|v| {
                        s.used_gib[1] = Some(v.used as f64 / 1073741824.);
                        100.0 * v.used as f64 / v.total as f64
                    });
                }
            }
            #[cfg(windows)]
            let values = native.sample(tick);
            #[cfg(not(windows))]
            let values = (None, None);
            #[cfg(all(windows, not(test)))]
            let (lhm, status) = libre.poll();
            #[cfg(any(not(windows), test))]
            let (lhm, status) = ((None, None), "Inactive");
            #[cfg(all(windows, not(test)))]
            {
                s.libre_detail = libre.detail.clone();
                s.elevated_reader = libre.elevated;
            }
            s.libre_status = status;
            if VERIFY_HW
                .try_update(
                    std::sync::atomic::Ordering::Relaxed,
                    std::sync::atomic::Ordering::Relaxed,
                    |n| n.checked_sub(1),
                )
                .is_ok()
            {
                let hw = hwinfo();
                s.hw_check = [hw.0, hw.1];
                s.select_cpu(lhm, values, || hw);
            } else {
                s.select_cpu(lhm, values, hwinfo);
            }

            match tx.try_send(s) {
                Err(mpsc::TrySendError::Disconnected(_)) => break,
                Ok(()) => ctx.request_repaint(),
                _ => {}
            }
            tick += 1;
            if !matches!(
                signals.recv_timeout(Duration::from_secs(2)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
        #[cfg(all(windows, not(test)))]
        drop(libre);
        let _ = finished.send(());
    });
    Worker {
        samples: rx,
        stop,
        done,
    }
}
#[cfg(not(windows))]
fn hwinfo() -> (Option<f64>, Option<f64>) {
    (None, None)
}
#[cfg(windows)]
fn hwinfo() -> (Option<f64>, Option<f64>) {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ},
    };
    for name in ["Global\\HWiNFO_SENS_SM2", "Local\\HWiNFO_SENS_SM2"] {
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let h = OpenFileMappingW(FILE_MAP_READ, 0, w.as_ptr());
            if h.is_null() {
                continue;
            } // Map header first, then bounded sections; OS rejects views beyond mapping.
            let v = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 44);
            if v.Value.is_null() {
                CloseHandle(h);
                continue;
            }
            let mut header = [0u8; 44];
            std::ptr::copy_nonoverlapping(v.Value.cast::<u8>(), header.as_mut_ptr(), 44);
            UnmapViewOfFile(v);
            let result = if let Some(len) = bounds(&header) {
                let v = MapViewOfFile(h, FILE_MAP_READ, 0, 0, len);
                if v.Value.is_null() {
                    (None, None)
                } else {
                    let mut bytes = vec![0u8; len];
                    std::ptr::copy_nonoverlapping(v.Value.cast::<u8>(), bytes.as_mut_ptr(), len);
                    let mut after = [0u8; 44];
                    std::ptr::copy_nonoverlapping(v.Value.cast::<u8>(), after.as_mut_ptr(), 44);
                    UnmapViewOfFile(v);
                    if header == after && bytes[..44] == header {
                        parse(&bytes)
                    } else {
                        (None, None)
                    }
                }
            } else {
                (None, None)
            };
            CloseHandle(h);
            return result;
        }
    }
    (None, None)
}
fn u32at(b: &[u8], p: usize) -> usize {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) as usize
}
fn bounds(b: &[u8]) -> Option<usize> {
    if b.len() < 44 || u32at(b, 0) != 0x53695748 || ![1, 2].contains(&u32at(b, 4)) {
        return None;
    }
    let (so, ss, sn, ro, rs, rn) = (
        u32at(b, 20),
        u32at(b, 24),
        u32at(b, 28),
        u32at(b, 32),
        u32at(b, 36),
        u32at(b, 40),
    );
    if so < 44 || ro < 44 || ss < 264 || rs < 316 || sn > 4096 || rn > 65536 {
        return None;
    }
    let n = so
        .checked_add(ss.checked_mul(sn)?)?
        .max(ro.checked_add(rs.checked_mul(rn)?)?);
    (n <= 32 * 1024 * 1024).then_some(n)
}
fn label(b: &[u8]) -> &str {
    std::str::from_utf8(b.split(|x| *x == 0).next().unwrap_or_default()).unwrap_or("")
}
fn parse(b: &[u8]) -> (Option<f64>, Option<f64>) {
    let Some(n) = bounds(b) else {
        return (None, None);
    };
    if n > b.len() {
        return (None, None);
    }
    let stamp = i64::from_le_bytes(b[12..20].try_into().unwrap());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    if stamp < now - 30 || stamp > now + 5 {
        return (None, None);
    }
    let (so, ss, sn, ro, rs, rn) = (
        u32at(b, 20),
        u32at(b, 24),
        u32at(b, 28),
        u32at(b, 32),
        u32at(b, 36),
        u32at(b, 40),
    );
    let mut temp = None;
    let mut power = None;
    let mut rank = 0;
    for i in 0..rn {
        let p = ro + i * rs;
        let idx = u32at(b, p + 4);
        if idx >= sn {
            continue;
        }
        let g = so + idx * ss;
        if !label(&b[g + 8..g + 136]).starts_with("CPU [#") {
            continue;
        }
        let l = label(&b[p + 12..p + 140]);
        let v = f64::from_le_bytes(b[p + 284..p + 292].try_into().unwrap());
        if u32at(b, p) == 1 && (0.0..=150.0).contains(&v) {
            let r = match l {
                "CPU (Tctl/Tdie)" => 3,
                "CPU Package" => 2,
                "CPU Die (average)" => 1,
                _ => 0,
            };
            if r > rank {
                rank = r;
                temp = Some(v);
            }
        }
        if u32at(b, p) == 5 && l == "CPU Package Power" && (0.0..=1000.0).contains(&v) {
            power = Some(v);
        }
    }
    (temp, power)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_header() {
        assert_eq!(bounds(&[0; 44]), None);
        assert_eq!(parse(&[0; 44]), (None, None));
    }
}

type Pair = (Option<f64>, Option<f64>);
impl Sample {
    fn select_cpu(&mut self, lhm: Pair, windows: Pair, backup: impl FnOnce() -> Pair) {
        self.libre_cpu = [lhm.0.is_some(), lhm.1.is_some()];
        self.merge_cpu((lhm.0.or(windows.0), lhm.1.or(windows.1)), backup);
        self.native_cpu = [
            !self.libre_cpu[0] && windows.0.is_some(),
            !self.libre_cpu[1] && windows.1.is_some(),
        ];
    }
    fn merge_cpu(&mut self, n: Pair, fallback: impl FnOnce() -> Pair) {
        self.native_cpu = [n.0.is_some(), n.1.is_some()];
        let backup = if self.native_cpu == [true, true] {
            (None, None)
        } else {
            fallback()
        };
        self.cpu_temp = n.0.or(backup.0);
        self.cpu_power = n.1.or(backup.1);
    }
}
#[test]
fn fallback_per_reading() {
    let mut s = Sample::default();
    s.merge_cpu((Some(60.), None), || (Some(55.), Some(120.)));
    assert_eq!((s.cpu_temp, s.cpu_power), (Some(60.), Some(120.)));
    s.merge_cpu((None, Some(90.)), || (Some(65.), Some(100.)));
    assert_eq!((s.cpu_temp, s.cpu_power), (Some(65.), Some(90.)));
    s.merge_cpu((Some(62.), Some(101.)), || {
        panic!("fallback should be idle")
    });
    s.merge_cpu((None, None), || (None, None));
    assert_eq!((s.cpu_temp, s.cpu_power), (None, None));
}
#[test]
fn shared_memory_recovery_and_timeout() {
    let mut b = vec![0u8; 940];
    for (i, x) in [0x53695748u32, 2, 0, 0, 0, 44, 264, 1, 308, 316, 2]
        .iter()
        .enumerate()
    {
        b[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    b[12..20].copy_from_slice(&now.to_le_bytes());
    b[52..60].copy_from_slice(b"CPU [#0]");
    for (off, kind, name, v) in [
        (308, 1, "CPU (Tctl/Tdie)", 64.5_f64),
        (624, 5, "CPU Package Power", 72.5_f64),
    ] {
        b[off] = kind;
        b[off + 12..off + 12 + name.len()].copy_from_slice(name.as_bytes());
        b[off + 284..off + 292].copy_from_slice(&v.to_le_bytes());
    }
    let mut s = Sample::default();
    s.merge_cpu((None, None), || parse(&b));
    assert_eq!((s.cpu_temp, s.cpu_power), (Some(64.5), Some(72.5)));
    b[12..20].copy_from_slice(&(now - 60).to_le_bytes());
    s.merge_cpu((None, None), || parse(&b));
    assert_eq!((s.cpu_temp, s.cpu_power), (None, None));
}

#[test]
fn libre_priority() {
    let mut s = Sample::default();
    s.select_cpu((Some(59.), None), (Some(40.), Some(68.)), || {
        panic!("no fallback needed")
    });
    assert_eq!((s.cpu_temp, s.cpu_power), (Some(59.), Some(68.)));
    assert_eq!(s.native_cpu, [false, true]);
    s.select_cpu((None, Some(75.)), (None, None), || (Some(61.), Some(49.)));
    assert_eq!((s.cpu_temp, s.cpu_power), (Some(61.), Some(75.)));
    assert_eq!(s.libre_cpu, [false, true]);
}
