use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use async_channel::Sender;

use crate::app_command::AppCommand;
#[cfg(windows)]
use crate::platform::windows::to_wide_null;

pub const MUTEX_NAME: &str = "Local\\ClashTrafficStatsDesktopMutex";
pub const ACTIVATE_EVENT_NAME: &str = "Local\\ClashTrafficStatsDesktopActivateEvent";
pub const QUIT_EVENT_NAME: &str = "Local\\ClashTrafficStatsDesktopQuitEvent";

pub enum AcquireResult {
    Primary(SingleInstanceGuard),
    AlreadyRunning,
}

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    mutex_handle: isize,
    #[cfg(windows)]
    activate_event_handle: isize,
    #[cfg(windows)]
    quit_event_handle: isize,
    #[cfg(unix)]
    _lock_file: std::fs::File,
    #[cfg(unix)]
    sock_path: std::path::PathBuf,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

#[cfg(any(test, unix))]
fn sanitize_ipc_tag(raw: &str) -> String {
    let trimmed = raw.strip_prefix("Local\\").unwrap_or(raw);
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.len() <= 32 {
        return cleaned;
    }
    // FNV-1a 64-bit hash keeps socket filenames unique and well under macOS SUN_LEN (104 bytes).
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in trimmed.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{}-{hash:016x}", &cleaned[..15])
}

#[cfg(unix)]
fn unix_ipc_dir() -> std::path::PathBuf {
    use std::os::unix::fs::DirBuilderExt;

    let uid = unsafe { libc::geteuid() };
    let fallback = std::path::PathBuf::from(format!("/tmp/cts-{uid}"));
    let candidate = if cfg!(target_os = "macos") {
        std::env::var_os("TMPDIR")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .map(|d| d.join("cts"))
    } else {
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .map(|d| d.join("clash-traffic-stats"))
    };

    // Reserve space for "/<32-char-tag>.sock\0" (39 bytes) so macOS SUN_LEN (104 bytes) is never exceeded.
    let base = candidate
        .filter(|p| p.as_os_str().len() + 39 < 104)
        .unwrap_or(fallback);

    let _ = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&base);
    base
}

#[cfg(unix)]
fn unix_lock_path(mutex_name: &str) -> std::path::PathBuf {
    unix_ipc_dir().join(format!("{}.lock", sanitize_ipc_tag(mutex_name)))
}

#[cfg(unix)]
fn unix_socket_path(event_name: &str) -> std::path::PathBuf {
    unix_ipc_dir().join(format!("{}.sock", sanitize_ipc_tag(event_name)))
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

#[cfg(unix)]
pub fn signal_quit_named(event_name: &str) -> bool {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let sock_path = unix_socket_path(event_name);
    let Ok(mut stream) = UnixStream::connect(&sock_path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream.write_all(b"QUIT\n").and_then(|_| stream.flush()).is_ok()
}

#[cfg(not(any(windows, unix)))]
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
    #[cfg(unix)]
    {
        let sock_path = unix_socket_path(QUIT_EVENT_NAME);
        let start = Instant::now();
        while start.elapsed() < timeout {
            if !sock_path.exists() || std::os::unix::net::UnixStream::connect(&sock_path).is_err() {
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
                            let _ = tx.try_send(AppCommand::ShowWindow);
                        } else if res == 1 {
                            let _ = tx.try_send(AppCommand::Quit);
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

    #[cfg(unix)]
    pub fn try_acquire_named(
        mutex_name: &str,
        _activate_event_name: &str,
        quit_event_name: &str,
        cmd_tx: Option<Sender<AppCommand>>,
    ) -> AcquireResult {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        use std::os::unix::io::AsRawFd;
        use std::os::unix::net::{UnixListener, UnixStream};

        let lock_path = unix_lock_path(mutex_name);
        let sock_path = unix_socket_path(quit_event_name);

        let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .mode(0o600)
            .open(&lock_path)
        else {
            return AcquireResult::AlreadyRunning;
        };

        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            if let Ok(mut stream) = UnixStream::connect(&sock_path) {
                let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                let _ = stream.write_all(b"ACTIVATE\n");
                let _ = stream.flush();
            }
            return AcquireResult::AlreadyRunning;
        }

        let _ = std::fs::remove_file(&sock_path);
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = if let Ok(listener) = UnixListener::bind(&sock_path) {
            let _ = std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600));
            let stop_clone = Arc::clone(&stop);
            Some(thread::spawn(move || {
                for incoming in listener.incoming() {
                    if stop_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = incoming else {
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut line = String::new();
                    let mut reader = BufReader::new(stream);
                    if reader.read_line(&mut line).is_err() {
                        continue;
                    }
                    match line.trim() {
                        "ACTIVATE" => {
                            if let Some(tx) = &cmd_tx {
                                let _ = tx.try_send(AppCommand::ShowWindow);
                            }
                        }
                        "QUIT" => {
                            if let Some(tx) = &cmd_tx {
                                let _ = tx.try_send(AppCommand::Quit);
                            }
                            break;
                        }
                        "WAKE" if stop_clone.load(Ordering::Relaxed) => {
                            break;
                        }
                        _ => {}
                    }
                }
            }))
        } else {
            None
        };

        AcquireResult::Primary(Self {
            _lock_file: file,
            sock_path,
            stop,
            watcher,
        })
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        #[cfg(unix)]
        {
            use std::io::Write;
            if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(&self.sock_path) {
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                let _ = stream.write_all(b"WAKE\n");
                let _ = stream.flush();
            }
        }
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
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(&self.sock_path);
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
        let (tx, _rx) = async_channel::unbounded();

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
        let (tx, rx) = async_channel::unbounded();

        let guard = match SingleInstanceGuard::try_acquire_named(&m, &a, &q, Some(tx)) {
            AcquireResult::Primary(g) => g,
            AcquireResult::AlreadyRunning => panic!("first acquire must succeed"),
        };

        assert!(signal_quit_named(&q));
        let deadline = Instant::now() + Duration::from_secs(2);
        let cmd = loop {
            match rx.try_recv() {
                Ok(c) => break c,
                Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(15)),
                Err(e) => panic!("timed out waiting for Quit command: {e}"),
            }
        };
        assert_eq!(cmd, AppCommand::Quit);

        drop(guard);
    }

    #[test]
    fn sanitize_ipc_tag_truncates_long_names_deterministically() {
        let short = sanitize_ipc_tag("Local\\ClashTrafficStatsDesktopMutex");
        assert_eq!(short, "ClashTrafficStatsDesktopMutex");
        let long_a = sanitize_ipc_tag("Local\\ClashTrafficStatsVeryLongIdentifierSuffix_1234567890_a");
        let long_b = sanitize_ipc_tag("Local\\ClashTrafficStatsVeryLongIdentifierSuffix_1234567890_b");
        assert!(long_a.len() <= 32);
        assert!(long_b.len() <= 32);
        assert_ne!(long_a, long_b);
    }
}
