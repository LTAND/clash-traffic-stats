use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

pub const MUTEX_NAME: &str = "Local\\ClashTrafficStatsDesktopMutex";
pub const ACTIVATE_EVENT_NAME: &str = "Local\\ClashTrafficStatsDesktopActivateEvent";
pub const QUIT_EVENT_NAME: &str = "Local\\ClashTrafficStatsDesktopQuitEvent";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    ShowWindow,
    ToggleAutostart,
    Quit,
}

pub enum AcquireResult {
    Primary(SingleInstanceGuard),
    AlreadyRunning,
}

pub struct SingleInstanceGuard {
    mutex_handle: isize,
    activate_event_handle: isize,
    quit_event_handle: isize,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

#[cfg(windows)]
pub(crate) fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn signal_quit_named(event_name: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

    let w_event = to_wide_null(event_name);
    unsafe {
        let evt = OpenEventW(EVENT_MODIFY_STATE, 0, w_event.as_ptr());
        if evt.is_null() {
            return false;
        }
        SetEvent(evt);
        CloseHandle(evt);
    }
    true
}

#[cfg(not(windows))]
pub fn signal_quit_named(_event_name: &str) -> bool {
    false
}

#[cfg(windows)]
fn is_event_present(event_name: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, EVENT_MODIFY_STATE};

    let w_event = to_wide_null(event_name);
    unsafe {
        let evt = OpenEventW(EVENT_MODIFY_STATE, 0, w_event.as_ptr());
        if evt.is_null() {
            return false;
        }
        CloseHandle(evt);
    }
    true
}

/// Signal the running primary instance to flush SQLite and exit gracefully, waiting up to `timeout`.
/// Returns `true` if a running instance was signaled.
pub fn signal_quit_and_wait(timeout: Duration) -> bool {
    if !signal_quit_named(QUIT_EVENT_NAME) {
        return false;
    }
    #[cfg(windows)]
    {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if !is_event_present(QUIT_EVENT_NAME) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    true
}

impl SingleInstanceGuard {
    pub fn acquire(cmd_tx: Sender<AppCommand>) -> AcquireResult {
        Self::try_acquire_named(
            MUTEX_NAME,
            ACTIVATE_EVENT_NAME,
            QUIT_EVENT_NAME,
            Some(cmd_tx),
        )
    }

    #[cfg(windows)]
    pub fn try_acquire_named(
        mutex_name: &str,
        activate_event_name: &str,
        quit_event_name: &str,
        cmd_tx: Option<Sender<AppCommand>>,
    ) -> AcquireResult {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::{
            CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForMultipleObjects,
            EVENT_MODIFY_STATE,
        };

        let w_mutex = to_wide_null(mutex_name);
        let w_activate = to_wide_null(activate_event_name);
        let w_quit = to_wide_null(quit_event_name);

        let mutex_handle = unsafe { CreateMutexW(std::ptr::null(), 1, w_mutex.as_ptr()) };
        if mutex_handle.is_null() {
            return AcquireResult::AlreadyRunning;
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            unsafe {
                let evt = OpenEventW(EVENT_MODIFY_STATE, 0, w_activate.as_ptr());
                if !evt.is_null() {
                    SetEvent(evt);
                    CloseHandle(evt);
                }
                CloseHandle(mutex_handle);
            }
            return AcquireResult::AlreadyRunning;
        }

        let activate_event_handle =
            unsafe { CreateEventW(std::ptr::null(), 0, 0, w_activate.as_ptr()) };
        let quit_event_handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, w_quit.as_ptr()) };
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = if !activate_event_handle.is_null() && !quit_event_handle.is_null() {
            if let Some(tx) = cmd_tx {
                let raw_act = activate_event_handle as isize;
                let raw_quit = quit_event_handle as isize;
                let stop_clone = Arc::clone(&stop);
                Some(thread::spawn(move || {
                    use windows_sys::Win32::Foundation::HANDLE;
                    let handles: [HANDLE; 2] = [raw_act as HANDLE, raw_quit as HANDLE];
                    while !stop_clone.load(Ordering::Relaxed) {
                        // WAIT_OBJECT_0 == 0, WAIT_OBJECT_0 + 1 == 1
                        let res = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 400) };
                        if stop_clone.load(Ordering::Relaxed) {
                            break;
                        }
                        if res == 0 {
                            let _ = tx.send(AppCommand::ShowWindow);
                        } else if res == 1 {
                            let _ = tx.send(AppCommand::Quit);
                            break;
                        }
                    }
                }))
            } else {
                None
            }
        } else {
            None
        };

        AcquireResult::Primary(Self {
            mutex_handle: mutex_handle as isize,
            activate_event_handle: activate_event_handle as isize,
            quit_event_handle: quit_event_handle as isize,
            stop,
            watcher,
        })
    }

    #[cfg(not(windows))]
    pub fn try_acquire_named(
        _mutex_name: &str,
        _activate_event_name: &str,
        _quit_event_name: &str,
        _cmd_tx: Option<Sender<AppCommand>>,
    ) -> AcquireResult {
        AcquireResult::Primary(Self {
            mutex_handle: 0,
            activate_event_handle: 0,
            quit_event_handle: 0,
            stop: Arc::new(AtomicBool::new(false)),
            watcher: None,
        })
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.watcher.take() {
            let _ = join.join();
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
            if self.quit_event_handle != 0 {
                CloseHandle(self.quit_event_handle as HANDLE);
            }
            if self.activate_event_handle != 0 {
                CloseHandle(self.activate_event_handle as HANDLE);
            }
            if self.mutex_handle != 0 {
                CloseHandle(self.mutex_handle as HANDLE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_suffix() -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{}-{nanos}", std::process::id())
    }

    #[test]
    fn first_acquire_succeeds_and_second_is_rejected() {
        let suf = unique_suffix();
        let m = format!("Local\\ClashTrafficStatsTestMutex_{suf}");
        let a = format!("Local\\ClashTrafficStatsTestAct_{suf}");
        let q = format!("Local\\ClashTrafficStatsTestQuit_{suf}");
        let (tx, _rx) = crossbeam_channel::unbounded();

        let first = SingleInstanceGuard::try_acquire_named(&m, &a, &q, Some(tx));
        let guard = match first {
            AcquireResult::Primary(g) => g,
            AcquireResult::AlreadyRunning => panic!("first acquire must succeed"),
        };

        let second = SingleInstanceGuard::try_acquire_named(&m, &a, &q, None);
        assert!(matches!(second, AcquireResult::AlreadyRunning));

        drop(guard);
    }

    #[test]
    fn quit_signal_delivers_command_and_missing_event_returns_false() {
        let suf = unique_suffix();
        let missing = format!("Local\\ClashTrafficStatsTestMissingQuit_{suf}");
        assert!(!signal_quit_named(&missing));

        let m = format!("Local\\ClashTrafficStatsTestQMutex_{suf}");
        let a = format!("Local\\ClashTrafficStatsTestQAct_{suf}");
        let q = format!("Local\\ClashTrafficStatsTestQQuit_{suf}");
        let (tx, rx) = crossbeam_channel::unbounded();

        let guard = match SingleInstanceGuard::try_acquire_named(&m, &a, &q, Some(tx)) {
            AcquireResult::Primary(g) => g,
            AcquireResult::AlreadyRunning => panic!("first acquire must succeed"),
        };

        assert!(signal_quit_named(&q));
        let cmd = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(cmd, AppCommand::Quit);

        drop(guard);
    }
}
