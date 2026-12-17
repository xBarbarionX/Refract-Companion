use crate::hardware::Sample;
use eframe::egui;
use std::{collections::VecDeque, io::Write, path::PathBuf};
pub fn export(history: &VecDeque<Sample>) -> Result<PathBuf, String> {
    if history.is_empty() {
        return Err("No samples to export".into());
    }
    let dir = crate::path()
        .parent()
        .ok_or("Missing directory")?
        .join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let path = dir.join(format!("history-{stamp}.csv"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    writeln!(f,"sample,cpu_temp_c,gpu_temp_c,cpu_percent,gpu_percent,ram_percent,vram_percent,cpu_power_w,gpu_power_w").map_err(|e|e.to_string())?;
    for (i, s) in history.iter().enumerate() {
        let values = [
            s.cpu_temp,
            s.gpu_temp,
            s.cpu,
            s.gpu,
            s.ram,
            s.vram,
            s.cpu_power,
            s.gpu_power,
        ]
        .map(|v| v.map(|x| format!("{x:.2}")).unwrap_or_default());
        writeln!(f, "{},{}", i + 1, values.join(",")).map_err(|e| e.to_string())?;
    }
    f.flush().map_err(|e| e.to_string())?;
    Ok(path)
}
pub struct Desktop {
    tray_error: String,
    status: String,
    #[cfg(windows)]
    hwnd: std::sync::Arc<std::sync::atomic::AtomicIsize>,
    #[cfg(windows)]
    tray: Option<tray_icon::TrayIcon>,
    startup_state: Option<&'static str>,
    #[cfg(windows)]
    show: Option<tray_icon::menu::MenuItem>,
    #[cfg(windows)]
    quit: Option<tray_icon::menu::MenuItem>,
}
impl Desktop {
    pub fn new(_ctx: &egui::Context) -> Self {
        let d = Self {
            status: String::new(),
            tray_error: String::new(),
            #[cfg(windows)]
            hwnd: Default::default(),
            #[cfg(windows)]
            tray: None,
            startup_state: None,
            #[cfg(windows)]
            show: None,
            #[cfg(windows)]
            quit: None,
        };
        #[cfg(windows)]
        let d = {
            let mut d = d;
            if let Err(e) = d.init(_ctx) {
                d.tray_error = e.clone();
                d.status = e;
            }
            d
        };
        d
    }
    #[cfg(windows)]
    fn init(&mut self, ctx: &egui::Context) -> Result<(), String> {
        use tray_icon::{
            menu::{Menu, MenuItem},
            Icon, TrayIconBuilder,
        };
        let menu = Menu::new();
        let show = MenuItem::new("Restore dashboard", true, None);
        let quit = MenuItem::new("Exit", true, None);
        menu.append(&show).map_err(|e| e.to_string())?;
        menu.append(&quit).map_err(|e| e.to_string())?;
        let rgba = include_bytes!("icon.rgba").to_vec();
        let icon = Icon::from_rgba(rgba, 32, 32).map_err(|e| e.to_string())?;
        self.tray = Some(
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("Refract Companion")
                .with_icon(icon)
                .build()
                .map_err(|e| e.to_string())?,
        );
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();
        let menu_ctx = ctx.clone();
        let menu_hwnd = self.hwnd.clone();
        tray_icon::menu::MenuEvent::set_event_handler(Some(std::sync::Arc::new(
            move |event: tray_icon::menu::MenuEvent| {
                if event.id == show_id {
                    restore(&menu_ctx, &menu_hwnd);
                } else if event.id == quit_id {
                    restore(&menu_ctx, &menu_hwnd);
                    let hwnd = menu_hwnd.load(std::sync::atomic::Ordering::Acquire)
                        as windows_sys::Win32::Foundation::HWND;
                    if !hwnd.is_null() {
                        unsafe {
                            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                hwnd,
                                windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                                0,
                                0,
                            );
                        }
                    } else {
                        menu_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                menu_ctx.request_repaint();
            },
        )));
        let tray_ctx = ctx.clone();
        let tray_hwnd = self.hwnd.clone();
        tray_icon::TrayIconEvent::set_event_handler(Some(
            move |event: tray_icon::TrayIconEvent| {
                if matches!(
                    event,
                    tray_icon::TrayIconEvent::DoubleClick {
                        button: tray_icon::MouseButton::Left,
                        ..
                    }
                ) {
                    restore(&tray_ctx, &tray_hwnd);
                }
            },
        ));
        self.show = Some(show);
        self.quit = Some(quit);
        Ok(())
    }
    pub fn update(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _minimise_to_tray: bool,
    ) {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows_sys::Win32::UI::Shell::{RemoveWindowSubclass, SetWindowSubclass};
            if let Ok(handle) = _frame.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    if self.hwnd.load(std::sync::atomic::Ordering::Acquire) != h.hwnd.get() {
                        unsafe {
                            mark(h.hwnd.get() as _, 1);
                        }
                    }
                    self.hwnd
                        .store(h.hwnd.get(), std::sync::atomic::Ordering::Release);
                    let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
                    unsafe {
                        if self.tray.is_some() && _minimise_to_tray {
                            if SetWindowSubclass(hwnd, Some(minimise_proc), 54, 0) == 0 {
                                self.status =
                                    "Minimise hook unavailable; use manual hide button".into();
                            }
                        } else {
                            RemoveWindowSubclass(hwnd, Some(minimise_proc), 54);
                        }
                    }
                }
            }
        }
    }
    pub fn hidden(&self) -> bool {
        #[cfg(windows)]
        {
            let hwnd = self.hwnd.load(std::sync::atomic::Ordering::Acquire)
                as windows_sys::Win32::Foundation::HWND;
            !hwnd.is_null()
                && unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd) == 0
                }
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
    #[cfg(windows)]
    pub fn backgrounded(&self) -> bool {
        use std::sync::atomic::Ordering;
        use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
        let hwnd = self.hwnd.load(Ordering::Acquire) as windows_sys::Win32::Foundation::HWND;
        self.hidden() || (!hwnd.is_null() && unsafe { IsIconic(hwnd) != 0 })
    }
    #[cfg(not(windows))]
    pub fn backgrounded(&self) -> bool { self.hidden() }
    pub fn tray_ready(&self) -> bool {
        self.tray.is_some()
    }
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        _ctx: &egui::Context,
        p: super::surface::Palette,
    ) -> Option<Result<String, String>> {
        let mut result: Option<Result<String, String>> = None;
        #[cfg(windows)]
        {
            super::surface::row(
                ui,
                p,
                "Hide dashboard",
                "Keep monitoring in the background. Choose Exit in the tray menu to quit.",
                |ui| {
                    if ui
                        .add_enabled(
                            self.tray.is_some()
                                && self.hwnd.load(std::sync::atomic::Ordering::Acquire) != 0,
                            egui::Button::new("Hide to system tray"),
                        )
                        .clicked()
                    {
                        let hwnd = self.hwnd.load(std::sync::atomic::Ordering::Acquire)
                            as windows_sys::Win32::Foundation::HWND;
                        unsafe {
                            hide(hwnd);
                        }
                    }
                },
            );
            let status = *self.startup_state.get_or_insert_with(startup_state);
            super::surface::row(ui, p, "Launch with Windows", status, |ui| {
                if ui.button("Enable").clicked() {
                    result = Some(startup(true));
                }
                if ui.button("Disable").clicked() {
                    result = Some(startup(false));
                }
            });
        }
        if let Some(r) = &result {
            self.startup_state = None;
            self.status = r.clone().unwrap_or_else(|e| e);
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        result
    }
}
#[cfg(windows)]
fn startup_state() -> &'static str {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
    else {
        return "Could not check startup settings.";
    };
    let value = key
        .get_value::<String, _>("Refract Companion")
        .or_else(|_| key.get_value::<String, _>("RefractCompanionRust"));
    match value {
        Ok(value)
            if std::env::current_exe().is_ok_and(|p| {
                p.to_string_lossy()
                    .eq_ignore_ascii_case(value.trim_matches('"'))
            }) =>
        {
            "Registered to start when you sign in."
        }
        Ok(_) => "Another copy is registered. Choose Enable to use this one.",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            "Off. Choose Enable to start this copy when you sign in."
        }
        Err(_) => "Could not check startup settings.",
    }
}
#[cfg(windows)]
fn startup(enable: bool) -> Result<String, String> {
    if cfg!(feature="dashboard-preview"){return Err("Startup is disabled in the SteamVR preview.".into());}
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| e.to_string())?;
    let name = "Refract Companion";
    let legacy = "RefractCompanionRust";
    if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(name, &format!("\"{}\"", exe.display()))
            .map_err(|e| e.to_string())?;
    } else if let Err(e) = key.delete_value(name) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e.to_string());
        }
    }
    if let Err(e) = key.delete_value(legacy) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e.to_string());
        }
    }
    Ok(if enable {
        "Startup enabled for this executable"
    } else {
        "Startup disabled"
    }
    .into())
}

#[cfg(windows)]
unsafe fn hide(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    mark(hwnd, 2);
    ShowWindow(hwnd, SW_MINIMIZE);
    ShowWindow(hwnd, SW_HIDE);
}
#[cfg(windows)]
fn restore(ctx: &egui::Context, handle: &std::sync::atomic::AtomicIsize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let hwnd =
        handle.load(std::sync::atomic::Ordering::Acquire) as windows_sys::Win32::Foundation::HWND;
    if !hwnd.is_null() {
        unsafe {
            mark(hwnd, 1);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    ctx.request_repaint();
}

#[cfg(windows)]
unsafe extern "system" fn minimise_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
    id: usize,
    _data: usize,
) -> isize {
    use windows_sys::Win32::UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass},
        WindowsAndMessaging::*,
    };
    if msg == WM_SYSCOMMAND && (wparam & 0xfff0) == SC_MINIMIZE as usize {
        hide(hwnd);
        return 0;
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(minimise_proc), id);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

#[cfg(windows)]
pub struct Instance(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Instance {
    pub fn acquire() -> Result<Self, String> {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
            System::Threading::CreateMutexW,
        };
        let name: Vec<u16> = "Local\\RefractCompanionRust.Singleton"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            let error = GetLastError();
            if h.is_null() {
                return Err(format!("Cannot create instance lock: {error}"));
            }
            if error == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return Err("Refract Companion is already running. Check the system tray.".into());
            }
            Ok(Self(h))
        }
    }
}
#[cfg(windows)]
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
#[cfg(windows)]
pub fn show_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "Refract Companion".encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{GetPropW, IsIconic, IsWindow, IsWindowVisible, SetPropW},
};
const KEY: *const u16 = windows_sys::w!("RefractCompanion.Dashboard.v1");
unsafe fn mark(h: HWND, n: usize) {
    SetPropW(h, KEY, n as _);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State {
    Visible,
    Hidden,
    Minimised,
    Unknown,
}
fn classify(tag: usize, visible: bool, iconic: bool) -> State {
    match (tag, visible, iconic) {
        (2, false, _) => State::Hidden,
        (1 | 2, true, true) => State::Minimised,
        (1, true, false) => State::Visible,
        _ => State::Unknown,
    }
}
impl Desktop {
    pub fn handle(&self) -> HWND {
        self.hwnd.load(std::sync::atomic::Ordering::Acquire) as HWND
    }
    pub fn state(&self) -> State {
        let h = self.handle();
        unsafe {
            if IsWindow(h) == 0 {
                return State::Unknown;
            }
            classify(
                GetPropW(h, KEY) as usize,
                IsWindowVisible(h) != 0,
                IsIconic(h) != 0,
            )
        }
    }
    pub fn present(&self, ctx: &egui::Context, hidden: bool) -> Result<(), String> {
        if self.handle().is_null() {
            return Err("No dashboard handle".into());
        }
        if hidden {
            let tray = self
                .tray
                .as_ref()
                .ok_or_else(|| format!("Tray unavailable: {}", self.tray_error))?;
            tray.set_tooltip(Some("Hidden benchmark running - restore to cancel"))
                .map_err(|e| e.to_string())?;
            if let Some(show) = &self.show {
                show.set_text("Cancel benchmark and restore");
            }
            unsafe {
                hide(self.handle());
            }
        } else {
            if let Some(tray) = &self.tray {
                let _ = tray.set_tooltip(Some("Refract Companion"));
            }
            if let Some(show) = &self.show {
                show.set_text("Restore dashboard");
            }
            if self.state() != State::Visible {
                restore(ctx, &self.hwnd);
            }
        }
        ctx.request_repaint();
        Ok(())
    }
}
#[test]
fn window_identity() {
    assert_eq!(classify(0, true, false), State::Unknown);
    assert_eq!(classify(1, true, false), State::Visible);
    assert_eq!(classify(1, true, true), State::Minimised);
    assert_eq!(classify(2, true, true), State::Minimised);
    assert_eq!(classify(2, false, true), State::Hidden);
    assert_eq!(classify(2, false, false), State::Hidden);
    assert_eq!(classify(1, false, false), State::Unknown);
}
