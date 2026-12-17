//! Follow the confirmed SteamVR Startup Overlay Apps setting for this session.
#[derive(Default)]
pub(crate) struct ShutdownRule {
    enabled: bool,
}

impl ShutdownRule {
    pub(crate) fn observe(&mut self, enabled: Option<bool>) {
        // Losing the API while SteamVR shuts down is not a settings change.
        if let Some(enabled) = enabled { self.enabled = enabled; }
    }

    pub(crate) fn exit(&self, steamvr_stopped: bool) -> bool {
        self.enabled && steamvr_stopped
    }

    pub(crate) fn reset(&mut self) { self.enabled = false; }
}

#[cfg(windows)]
pub(crate) mod windows {
    use super::ShutdownRule;
    use std::{ffi::c_void, time::{Duration, Instant}};

    extern "C" {
        fn rr_server_process() -> *mut c_void;
        fn rr_server_exited(process: *mut c_void) -> i32;
        fn rr_server_release(process: *mut c_void);
    }

    struct Server(*mut c_void);
    impl Drop for Server {
        fn drop(&mut self) { unsafe { rr_server_release(self.0); } }
    }

    #[derive(Default)]
    pub(crate) struct Lifecycle {
        server: Option<Server>,
        next: Option<Instant>,
        pub(crate) rule: ShutdownRule,
    }

    pub(crate) enum Poll { NoChange, Connected, Exit }

    #[cfg(test)]
    #[test]
    fn windows_process_handle_signals_only_after_exit() {
        use std::{os::windows::io::AsRawHandle, process::Command};
        let mut child = Command::new("cmd.exe").args(["/D", "/C", "exit 0"]).spawn().unwrap();
        let handle = child.as_raw_handle();
        assert!(child.wait().unwrap().success());
        assert_eq!(unsafe { rr_server_exited(handle) }, 1);
        #[link(name = "kernel32")]
        extern "system" { fn GetCurrentProcess() -> *mut c_void; }
        assert_eq!(unsafe { rr_server_exited(GetCurrentProcess()) }, 0);
    }

    impl Lifecycle {
        pub(crate) fn connected(&self) -> bool { self.server.is_some() }

        pub(crate) fn poll(&mut self, ctx: &crate::egui::Context) -> Poll {
            let now = Instant::now();
            if let Some(next) = self.next.filter(|next| *next > now) {
                ctx.request_repaint_after(next - now);
                return Poll::NoChange;
            }
            let period = Duration::from_secs(1);
            self.next = Some(now + period);
            ctx.request_repaint_after(period);
            if let Some(server) = &self.server {
                if unsafe { rr_server_exited(server.0) } == 1 {
                    let exit = self.rule.exit(true);
                    self.server = None;
                    self.rule.reset();
                    if exit { return Poll::Exit; }
                }
            }
            if self.server.is_none() {
                let p = unsafe { rr_server_process() };
                if !p.is_null() {
                    self.server = Some(Server(p));
                    return Poll::Connected;
                }
            }
            Poll::NoChange
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_waits_for_exit_and_does_not_depend_on_launch_origin() {
        let mut rule = ShutdownRule::default();
        rule.observe(Some(true));
        assert!(!rule.exit(false));
        assert!(rule.exit(true));
    }

    #[test]
    fn disabling_during_the_session_keeps_companion_running() {
        let mut rule = ShutdownRule::default();
        rule.observe(Some(true));
        rule.observe(Some(false));
        assert!(!rule.exit(true));
    }

    #[test]
    fn lost_api_at_shutdown_does_not_override_known_status() {
        let mut rule = ShutdownRule::default();
        rule.observe(None);
        assert!(!rule.exit(true));
        rule.observe(Some(true));
        rule.observe(None);
        assert!(rule.exit(true));
        rule.reset();
        assert!(!rule.exit(true));
    }
}
