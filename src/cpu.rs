use std::{
    fs::{File, OpenOptions},
    os::windows::io::AsRawHandle,
};
#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_Interface_ListW(
        g: *const u32,
        id: *const u16,
        list: *mut u16,
        len: u32,
        flags: u32,
    ) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn DeviceIoControl(
        h: *mut std::ffi::c_void,
        code: u32,
        input: *const u8,
        n: u32,
        out: *mut u8,
        size: u32,
        got: *mut u32,
        over: *mut u8,
    ) -> i32;
}
fn query(f: &File, id: u32, size: usize) -> Option<Vec<u8>> {
    if !(1..=65536).contains(&size) {
        return None;
    }
    let mut out = vec![0; size];
    let mut got = 0;
    if unsafe {
        DeviceIoControl(
            f.as_raw_handle(),
            2244608 + 4 * id,
            std::ptr::null(),
            0,
            out.as_mut_ptr(),
            size as u32,
            &mut got,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return None;
    }
    out.truncate(got as usize);
    Some(out)
}
fn meters() -> Vec<File> {
    let guid = [0x45bd8344u32, 0x49cf7ed6, 0x76c240a4, 0x53b033c9];
    let mut list = vec![0u16; 65536];
    if unsafe {
        CM_Get_Device_Interface_ListW(
            guid.as_ptr(),
            std::ptr::null(),
            list.as_mut_ptr(),
            list.len() as u32,
            0,
        )
    } != 0
    {
        return vec![];
    }
    list.split(|x| *x == 0)
        .take_while(|x| !x.is_empty())
        .filter_map(|x| {
            OpenOptions::new()
                .read(true)
                .open(String::from_utf16(x).ok()?)
                .ok()
        })
        .collect()
}

// EMI structures follow the Windows SDK emi.h byte offsets. Never treat a
// core, platform or DRAM channel as the entire CPU package.
fn word(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn channel(b: &[u8], version: u16) -> Option<(usize, usize)> {
    let (mut off, count) = match version {
        1 => (0, 1),
        2 => (68, word(b, 66)?),
        _ => return None,
    };
    if count > 256 {
        return None;
    }
    for i in 0..count {
        let j = if version == 1 { 70 } else { off + 4 };
        let len = word(b, j)?;
        if len % 2 != 0 {
            return None;
        }
        let name = String::from_utf16(
            &b.get(j + 2..j + 2 + len)?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|x| u16::from_le_bytes([x[0], x[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()?;
        if b.get(off..off + 4)? == [0; 4]
            && matches!(
                name.trim_end_matches('\0')
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "cpu package"
                    | "cpu package power"
                    | "processor package"
                    | "package"
                    | "package 0"
                    | "cpu package 0"
                    | "rapl package 0"
                    | "package0"
                    | "pkg0"
            )
        {
            return Some((i, count));
        }
        off = j + 2 + len;
    }
    None
}
type Reading = (u64, u64);
fn watts((e, t): Reading, (end, now): Reading) -> Option<f64> {
    let dt = now.checked_sub(t)?;
    if !(1_000_000..=300_000_000).contains(&dt) {
        return None;
    }
    // picowatt-hours to joules, 100 ns ticks to seconds.
    let w = end.checked_sub(e)? as f64 * 0.036 / dt as f64;
    (w > 0. && w <= 1000.).then_some(w)
}
struct Meter {
    file: File,
    index: usize,
    count: usize,
    previous: Option<Reading>,
}
impl Meter {
    fn open(file: File) -> Option<Self> {
        let ver = word(&query(&file, 0, 2)?, 0)?;
        let size = u32::from_le_bytes(query(&file, 1, 4)?.try_into().ok()?);
        let (index, count) = channel(&query(&file, 2, size as usize)?, ver as u16)?;
        Some(Self {
            file,
            index,
            count,
            previous: None,
        })
    }
    fn read(&mut self) -> Option<f64> {
        let b = query(&self.file, 3, self.count * 16)?;
        let start = self.index * 16;
        let r = (
            u64::from_le_bytes(b.get(start..start + 8)?.try_into().ok()?),
            u64::from_le_bytes(b.get(start + 8..start + 16)?.try_into().ok()?),
        );
        watts(self.previous.replace(r)?, r)
    }
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(src: *const u16, user: usize, q: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(q: isize, name: *const u16, user: usize, c: *mut isize) -> u32;
    fn PdhCollectQueryData(q: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(
        c: isize,
        fmt: u32,
        bytes: *mut u32,
        count: *mut u32,
        out: *mut u64,
    ) -> u32;
    fn PdhCloseQuery(q: isize) -> u32;
}
struct Zones {
    q: isize,
    c: isize,
}
impl Drop for Zones {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.q);
        }
    }
}
fn temperature(name: &str, kelvin: f64) -> Option<f64> {
    let leaf = name.rsplit(['\\', '.', '/']).next()?.to_ascii_uppercase();
    if !matches!(
        leaf.as_str(),
        "CPU" | "CPU0" | "CPUZ" | "TCPU" | "CPU PACKAGE" | "CPUT" | "CPU DIE" | "CPU THERMAL ZONE"
    ) {
        return None;
    }
    let c = kelvin - 273.15;
    (1.0..=130.).contains(&c).then_some(c)
}
impl Zones {
    fn open() -> Option<Self> {
        let mut q = 0;
        let name: Vec<_> = r"\Thermal Zone Information(*)\Temperature"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
                return None;
            }
            let mut s = Self { q, c: 0 };
            if PdhAddEnglishCounterW(q, name.as_ptr(), 0, &mut s.c) != 0 {
                return None;
            }
            Some(s)
        }
    }
    fn read(&self) -> Option<f64> {
        // PDH_FMT_COUNTERVALUE_ITEM_W is 24 bytes on Windows x64.
        let mut buf = vec![0u64; 1024];
        let mut size = 8192;
        let mut count = 0;
        unsafe {
            if PdhCollectQueryData(self.q) != 0 {
                return None;
            }
            let status = PdhGetFormattedCounterArrayW(
                self.c,
                0x200,
                &mut size,
                &mut count,
                buf.as_mut_ptr(),
            );
            if status == 0x800007d2 && size <= 262144 {
                buf.resize((size as usize).div_ceil(8), 0);
                if PdhGetFormattedCounterArrayW(
                    self.c,
                    0x200,
                    &mut size,
                    &mut count,
                    buf.as_mut_ptr(),
                ) != 0
                {
                    return None;
                }
            } else if status != 0 {
                return None;
            }
        }
        let words =
            unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u16>(), buf.len() * 4) };
        buf.as_chunks::<3>()
            .0
            .iter()
            .take(count as usize)
            .filter_map(|item| {
                if item[1] as u32 > 1 {
                    return None;
                }
                let offset = (item[0] as usize).checked_sub(buf.as_ptr() as usize)?;
                let data = words.get(offset / 2..)?;
                let name =
                    String::from_utf16(data.get(..data.iter().position(|x| *x == 0)?)?).ok()?;
                temperature(&name, f64::from_bits(item[2]))
            })
            .reduce(f64::max)
    }
}
#[derive(Default)]
pub(super) struct Native {
    zones: Option<Zones>,
    meter: Option<Meter>,
    fail: [u8; 2],
}
impl Native {
    pub(super) fn sample(&mut self, tick: u64) -> (Option<f64>, Option<f64>) {
        if tick.is_multiple_of(30) {
            if self.zones.is_none() {
                self.zones = Zones::open();
                self.fail[0] = 0
            }
            if self.meter.is_none() {
                self.meter = meters().into_iter().find_map(Meter::open);
                self.fail[1] = 0
            }
        }
        let t = self.zones.as_ref().and_then(Zones::read);
        let p = self.meter.as_mut().and_then(Meter::read);
        for (i, v) in [t, p].iter().enumerate() {
            self.fail[i] = if v.is_some() {
                0
            } else {
                self.fail[i].saturating_add(1)
            };
        }
        if self.fail[0] >= 3 {
            self.zones = None
        }
        if self.fail[1] >= 3 {
            self.meter = None
        }
        (t, p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_temp() {
        assert_eq!(temperature("TZ10", 320.), None);
        assert_eq!(temperature("GPU", 320.), None);
        assert_eq!(temperature("CPU", 0.), None);
        assert!((temperature(r"\_TZ.CPU0", 323.15).unwrap() - 50.).abs() < 0.01);
    }
    #[test]
    fn check_energy() {
        assert_eq!(watts((0, 0), (20_000_000_000, 20_000_000)), Some(36.));
        assert_eq!(watts((9, 0), (3, 20_000_000)), None);
        assert_eq!(watts((0, 0), (1, 0)), None);
    }
    #[test]
    fn check_metadata() {
        let mut b = vec![0; 68];
        b[66] = 2;
        for name in ["Core", "CPU Package"] {
            b.extend([0, 0, 0, 0, (name.len() * 2) as u8, 0]);
            b.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
        }
        assert_eq!(channel(&b, 2), Some((1, 2)));
        b.pop();
        assert_eq!(channel(&b, 2), None);
    }
}
