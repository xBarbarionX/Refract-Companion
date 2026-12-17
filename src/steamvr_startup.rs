//! Explicit, reversible opt-in via Valve's application manifest API.
use crate::{egui, steamvr_dashboard::{rr_server, VR_LOCK, OVERLAY_OWNS_VR}};
use std::{ffi::{c_void, CStr, CString}, fs, io::{self, Write}, path::Path, time::{Duration, Instant}};
use libloading::Library;

const STABLE: (&CStr, &str) = (c"org.xbarbarionx.refractcompanion", "Refract Companion");
const PREVIEW: (&CStr, &str) = (c"org.xbarbarionx.refractcompanion.preview", "Refract Companion (Preview)");
const APP: (&CStr, &str) = if cfg!(feature = "dashboard-preview") { PREVIEW } else { STABLE };

extern "C" {
    fn rr_startup_status(api: *mut c_void, key: *const std::ffi::c_char) -> i32;
    fn rr_startup_manifest(api: *mut c_void, path: *const std::ffi::c_char) -> i32;
    fn rr_startup_binary(api: *mut c_void, key: *const std::ffi::c_char, output: *mut u8, capacity: u32) -> i32;
    fn rr_startup_toggle(api: *mut c_void, key: *const std::ffi::c_char, enabled: i32) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status { NotInstalled, Disabled, Enabled }
enum Action { Inspect, Set(bool) }

#[derive(Default)]
pub(crate) struct Control {
    state: Option<Status>,
    error: Option<String>,
    request: Option<Action>,
    checked: Option<Instant>,
    observed: Option<bool>,
}

impl Control {
    pub(crate) fn request(&mut self, enabled: bool) { self.request = Some(Action::Set(enabled)); }
    pub(crate) fn refresh(&mut self) {
        if self.request.is_none() { self.request = Some(Action::Inspect); }
    }
    pub(crate) fn inspect_if_due(&mut self, ctx: &egui::Context) {
        let period = Duration::from_secs(4);
        if self.checked.is_none_or(|t| t.elapsed() >= period) { self.refresh(); }
        if self.request.is_some() { ctx.request_repaint(); }
        else if let Some(when) = self.checked {
            ctx.request_repaint_after(period.saturating_sub(when.elapsed()));
        }
    }

    pub(crate) fn take_observed(&mut self) -> Option<bool> {
        self.observed.take()
    }

    pub(crate) fn enabled(&self) -> bool { self.state == Some(Status::Enabled) }
    pub(crate) fn status(&self) -> &str {
        if let Some(msg) = self.error.as_deref() { return msg; }
        match self.state {
            Some(Status::Enabled) => "Starts and exits with SteamVR, even when opened manually.",
            Some(Status::Disabled) => "Listed in SteamVR’s Startup Overlay Apps, currently off.",
            Some(Status::NotInstalled) => "Off. Enable to add Companion to SteamVR’s Startup Overlay Apps.",
            None => "Start SteamVR to manage this setting.",
        }
    }
    pub(crate) fn service(&mut self) -> Option<Result<&'static str, String>> {
        let action = self.request.take()?;
        self.checked = Some(Instant::now());
        let interactive = matches!(action, Action::Set(_));
        match configure(action) {
            Ok(state) => {
                self.state = Some(state);
                self.observed = Some(state == Status::Enabled);
                self.error = None;
                interactive.then_some(Ok(if self.enabled() {
                    "Companion will start with SteamVR."
                } else {
                    "Companion will no longer start with SteamVR."
                }))
            }
            Err(e) => {
                self.error = Some(e.clone());
                interactive.then_some(Err(e))
            }
        }
    }
}

fn manifest_image(exe: &Path, key: &str, display: &str) -> io::Result<Vec<u8>> {
    if !exe.is_absolute() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Companion needs an absolute executable path"));
    }
    let exe = exe.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput,
        "SteamVR cannot read this executable path"))?;
    // Keep user paths as JSON, not shell arguments. The only argument is ours.
    serde_json::to_vec_pretty(&serde_json::json!({ "applications": [{
        "app_key": key,
        "launch_type": "binary",
        "binary_path_windows": exe,
        "arguments": "--steamvr-autostart",
        "is_dashboard_overlay": true,
        "strings": { "en_us": { "name": display, "description": "Refract Companion SteamVR dashboard" } }
    }] })).map_err(io::Error::other)
}

fn write_manifest(path: &Path) -> Result<CString, String> {
    let write = || -> io::Result<CString> {
        let exe = std::env::current_exe()?;
        let bytes = manifest_image(&exe, APP.0.to_str().unwrap_or_default(), APP.1)?;
        let parent = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing profile folder"))?;
        let ffi_path = CString::new(path.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unsupported SteamVR manifest path"))?)?;
        fs::create_dir_all(parent)?;
        let temp = path.with_extension("tmp");
        let mut f = fs::File::create(&temp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)?;
        Ok(ffi_path)
    };
    write().map_err(|e| format!("Could not prepare the SteamVR startup entry: {e}"))
}

struct Runtime<'a> {
    // Keep the DLL mapped until after shutdown, and don't shut down our active dashboard.
    _dll: &'a Library,
    shutdown: Option<unsafe extern "C" fn()>,
    apps: *mut c_void,
}
impl Drop for Runtime<'_> {
    fn drop(&mut self) { if let Some(stop) = self.shutdown { unsafe { stop() } } }
}

fn current_binary(apps: *mut c_void, key: *const std::ffi::c_char) -> bool {
    let mut output = [0u8; 32768];
    let valid = unsafe { rr_startup_binary(apps, key, output.as_mut_ptr(), output.len() as u32) };
    if valid == 0 { return false; }
    let Some(path) = CStr::from_bytes_until_nul(&output).ok().and_then(|c| c.to_str().ok()) else { return false; };
    let Ok(own) = std::env::current_exe().and_then(fs::canonicalize) else { return false; };
    fs::canonicalize(path).is_ok_and(|registered| registered == own)
}

fn configure(action: Action) -> Result<Status, String> {
    let _guard = VR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    if unsafe { rr_server() } == 0 { return Err("Start SteamVR first, then try again.".into()); }
    let dll = crate::battery::runtime_dll()?;
    unsafe {
        let lib = Library::new(dll).map_err(|_| "Could not load the registered SteamVR runtime")?;
        let get = *lib.get::<unsafe extern "C" fn(*const std::ffi::c_char, *mut i32) -> *mut c_void>(b"VR_GetGenericInterface\0")
            .map_err(|_| "SteamVR application interface unavailable")?;
        let mut runtime = Runtime { _dll: &lib, shutdown: None, apps: std::ptr::null_mut() };
        let mut error = 0;
        if !OVERLAY_OWNS_VR.load(std::sync::atomic::Ordering::Acquire) {
            let init = *lib.get::<unsafe extern "C" fn(*mut i32, i32) -> u32>(b"VR_InitInternal\0")
                .map_err(|_| "SteamVR background connection unavailable")?;
            let stop = *lib.get::<unsafe extern "C" fn()>(b"VR_ShutdownInternal\0")
                .map_err(|_| "SteamVR background connection unavailable")?;
            init(&mut error, 3); // Do not launch SteamVR or create a dashboard tab.
            if error != 0 { return Err(format!("SteamVR is not ready ({error}).")); }
            runtime.shutdown = Some(stop);
        }
        runtime.apps = get(c"FnTable:IVRApplications_008".as_ptr(), &mut error);
        if error != 0 || runtime.apps.is_null() { return Err(format!("SteamVR’s startup controls are unavailable ({error}).")); }

        let key = APP.0.as_ptr();
        if let Action::Set(enabled) = action {
            if enabled && (rr_startup_status(runtime.apps, key) == 0 || !current_binary(runtime.apps, key)) {
                let path = write_manifest(&crate::path().with_file_name("companion.vrmanifest"))?;
                let rc = rr_startup_manifest(runtime.apps, path.as_ptr());
                if !current_binary(runtime.apps, key) {
                    return Err(format!("SteamVR could not register Companion ({rc}). Disable and remove the old entry in SteamVR if the EXE moved."));
                }
            }
            if enabled || rr_startup_status(runtime.apps, key) != 0 {
                let rc = rr_startup_toggle(runtime.apps, key, i32::from(enabled));
                if rc != 0 { return Err(format!("SteamVR would not change auto-start ({rc}).")); }
            }
            if (rr_startup_status(runtime.apps, key) == 2) != enabled {
                return Err("SteamVR did not confirm the auto-start change.".into());
            }
        }
        Ok(match rr_startup_status(runtime.apps, key) {
            2 => Status::Enabled,
            1 => Status::Disabled,
            _ => Status::NotInstalled,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_escapes_paths_and_uses_fixed_arguments() {
        let p = std::env::temp_dir().join("Refract & VR").join("Refract Companion.exe");
        let manifest: serde_json::Value = serde_json::from_slice(&manifest_image(&p, "demo", "Preview").unwrap()).unwrap();
        let app = &manifest["applications"][0];
        assert_eq!(app["app_key"], "demo");
        assert_eq!(app["binary_path_windows"], p.to_str().unwrap());
        assert_eq!(app["arguments"], "--steamvr-autostart");
        assert_eq!(app["is_dashboard_overlay"], true);
        assert_ne!(STABLE.0, PREVIEW.0);
    }
    #[test]
    fn refuses_working_directory_relative_paths() {
        assert!(manifest_image(Path::new("Companion.exe"), "demo", "Preview").is_err());
    }
}
