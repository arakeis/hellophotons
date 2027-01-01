//! Le lanceur et ses descendants forment un groupe pour toute la durée de l’échange.
use std::io;
use std::process::{Child, Command};

pub(super) struct Tree {
    pub child: Child,
    #[cfg(unix)]
    guardian: Option<Child>,
    #[cfg(windows)]
    job: std::os::windows::io::OwnedHandle,
}

#[cfg(unix)]
static SUPERVISE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(unix)]
const GUARD: &str = "--hp-external-guardian";

#[cfg(unix)]
pub(super) fn initialize() {
    use std::io::Read;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(GUARD)) {
        // Aucun PID fourni de l’extérieur. Le gardien ne peut fermer que son propre groupe.
        if unsafe { libc::getpgrp() == libc::getpid() } {
            let _ = io::stdin().read_exact(&mut [0u8]);
            unsafe {
                libc::kill(0, libc::SIGKILL);
            }
        }
        std::process::exit(0);
    }
    SUPERVISE.store(true, std::sync::atomic::Ordering::Relaxed);
}

impl Tree {
    #[cfg(unix)]
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        use std::{os::unix::process::CommandExt, process::Stdio};
        // Le canal est fermé par le système même après un arrêt forcé du parent.
        // Les clients de la bibliothèque sans point d'entrée dédié gardent leur groupe Unix.
        let mut guardian = if SUPERVISE.load(std::sync::atomic::Ordering::Relaxed) {
            Some(
                Command::new(std::env::current_exe()?)
                    .arg(GUARD)
                    .process_group(0)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()?,
            )
        } else {
            None
        };
        let group = guardian.as_ref().map_or(0, |p| p.id() as i32);
        match command.process_group(group).spawn() {
            Ok(child) => Ok(Self { child, guardian }),
            Err(err) => {
                if let Some(mut g) = guardian.take() {
                    let _ = g.wait();
                }
                Err(err)
            }
        }
    }

    #[cfg(windows)]
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        use std::os::windows::{
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
            process::{ChildExt, CommandExt},
        };
        use windows_sys::Win32::System::{
            JobObjects::*,
            Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread},
        };
        // Le premier fil reste suspendu jusqu'au rattachement. Le handle du Job
        // n'est pas hérité, sa fermeture tue aussi les descendants du lanceur.
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = OwnedHandle::from_raw_handle(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            let mut child = command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW).spawn()?;
            if AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
                || ResumeThread(child.main_thread_handle().as_raw_handle()) == u32::MAX
            {
                let err = io::Error::last_os_error();
                let _ = child.kill();
                let _ = child.wait();
                return Err(err);
            }
            Ok(Self { child, job })
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let group = self.guardian.as_ref().unwrap_or(&self.child).id() as i32;
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
            if let Some(g) = self.guardian.as_mut() {
                let _ = g.wait();
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            unsafe {
                windows_sys::Win32::System::JobObjects::TerminateJobObject(self.job.as_raw_handle(), 1);
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
