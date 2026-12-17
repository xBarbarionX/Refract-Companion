use serde::{Deserialize, Serialize};
use std::{
    fs,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
struct Position {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    maximised: bool,
}
impl Position {
    fn valid(self) -> bool {
        (200..=32768).contains(&self.right.saturating_sub(self.left))
            && (150..=32768).contains(&self.bottom.saturating_sub(self.top))
            && [self.left, self.top, self.right, self.bottom]
                .iter()
                .all(|v| v.unsigned_abs() < 200000)
    }
}
fn file() -> std::path::PathBuf {
    crate::path().with_file_name("window.json")
}
#[derive(Default)]
pub struct Placement {
    started: bool,
    last: Option<Position>,
    dirty: Option<Instant>,
}
impl Placement {
    pub fn update(&mut self, h: HWND, ctx: &eframe::egui::Context, start_hidden: bool) -> Result<(), String> {
        if h.is_null() {
            return Ok(());
        }
        unsafe {
            let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
            wp.length = std::mem::size_of_val(&wp) as u32;
            if GetWindowPlacement(h, &mut wp) == 0 {
                return Ok(());
            }
            if !self.started {
                // SetWindowPlacement with SW_SHOWNORMAL/MAXIMIZED reveals the HWND.
                // Apply the saved bounds on explicit tray restore, not at hidden launch.
                if defer_initial_placement(start_hidden, IsWindowVisible(h) != 0) {
                    return Ok(());
                }
                self.started = true;
                if let Some(pos) = fs::read(file())
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Position>(&b).ok())
                    .filter(|p| p.valid())
                {
                    // Get/SetWindowPlacement share workspace coordinates and handle removed displays.
                    wp.rcNormalPosition = RECT {
                        left: pos.left,
                        top: pos.top,
                        right: pos.right,
                        bottom: pos.bottom,
                    };
                    wp.flags = 0;
                    wp.showCmd = if pos.maximised {
                        SW_SHOWMAXIMIZED
                    } else {
                        SW_SHOWNORMAL
                    } as u32;
                    if SetWindowPlacement(h, &wp) == 0 {
                        return Err("Could not restore the dashboard position".into());
                    }
                    self.last = Some(pos);
                    ctx.request_repaint();
                    return Ok(());
                }
            }
            if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                let r = wp.rcNormalPosition;
                let pos = Position {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                    maximised: IsZoomed(h) != 0,
                };
                if pos.valid() && self.last != Some(pos) {
                    self.last = Some(pos);
                    self.dirty = Some(Instant::now());
                }
            }
        }
        if let Some(when) = self.dirty {
            let delay = Duration::from_millis(450);
            if when.elapsed() >= delay {
                self.flush()
                    .map_err(|e| format!("Window position could not be saved: {e}"))?
            } else {
                ctx.request_repaint_after(delay.saturating_sub(when.elapsed()))
            }
        }
        Ok(())
    }
    pub fn flush(&mut self) -> std::io::Result<()> {
        if self.dirty.take().is_none() {
            return Ok(());
        }
        if let Some(pos) = self.last {
            let path = file();
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec(&pos)?)?;
            fs::rename(tmp, path)?;
        }
        Ok(())
    }
}
#[test]
fn negative_monitor_and_invalid_bounds() {
    let pos = Position {
        left: -1800,
        right: -800,
        top: 20,
        bottom: 830,
        maximised: true,
    };
    assert!(pos.valid());
    assert!(!Position {
        left: i32::MIN,
        ..pos
    }
    .valid());
    assert!(!Position {
        right: -1850,
        ..pos
    }
    .valid());
    assert_eq!(
        serde_json::from_slice::<Position>(&serde_json::to_vec(&pos).unwrap()).unwrap(),
        pos
    );
}


fn defer_initial_placement(start_hidden: bool, window_visible: bool) -> bool {
    start_hidden && !window_visible
}

#[test]
fn saved_placement_waits_until_a_tray_launch_is_restored() {
    assert!(defer_initial_placement(true, false));
    assert!(!defer_initial_placement(true, true));
    assert!(!defer_initial_placement(false, false));
}
