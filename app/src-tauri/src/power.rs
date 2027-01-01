//! Empêcher la veille d’inactivité durant un travail demandé. La garde reste
//! sur le fil de calcul, y compris en cas d’annulation ou de retour anticipé.
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn hp_begin_stack() -> *mut std::ffi::c_void;
    fn hp_end_stack(token: *mut std::ffi::c_void);
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

pub(crate) struct Activity {
    #[cfg(target_os = "macos")]
    token: *mut std::ffi::c_void,
    #[cfg(windows)]
    previous: u32,
    #[cfg(target_os = "linux")]
    helper: Option<std::process::Child>,
}

pub(crate) fn during_stack() -> Activity {
    Activity {
        #[cfg(target_os = "macos")]
        token: unsafe { hp_begin_stack() },
        #[cfg(windows)]
        previous: unsafe { SetThreadExecutionState(0x80000001) }, // ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        #[cfg(target_os = "linux")]
        helper: std::process::Command::new("/usr/bin/systemd-inhibit")
            .args([
                "--what=sleep",
                "--mode=block",
                "--who=HelloPhotons",
                "--why=Stacking",
                "/bin/cat",
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .ok(),
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        if !self.token.is_null() {
            // Le jeton retenu par hp_begin_stack est consommé exactement une fois.
            unsafe { hp_end_stack(self.token) }
        }
        #[cfg(windows)]
        if self.previous != 0 {
            unsafe {
                SetThreadExecutionState(self.previous | 0x80000000);
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(mut helper) = self.helper.take() {
            drop(helper.stdin.take());
            let _ = helper.wait();
        }
    }
}
