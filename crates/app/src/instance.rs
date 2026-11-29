//! Single-instance handling: a named mutex detects a running instance; the second
//! instance drops its argv into an inbox folder that the first instance polls.
use std::path::{Path, PathBuf};

pub fn inbox_dir(app_dir: &Path) -> PathBuf {
    app_dir.join("inbox")
}

/// Returns true if another instance is already running.
#[cfg(windows)]
pub fn already_running() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\Kastrel-SingleInstance\0".encode_utf16().collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // don't hold the other instance's mutex alive (matters for `wait_for_previous`)
            windows_sys::Win32::Foundation::CloseHandle(h);
            return true;
        }
        // ours: keep the handle open for the process lifetime
        false
    }
}
#[cfg(not(windows))]
pub fn already_running() -> bool {
    false
}

/// After an update the new process starts while the old one is still quitting: wait for it
/// (up to `timeout`) instead of handing our arguments to an instance that is going away.
/// Same result as [`already_running`], which must not be called again afterwards (a second call
/// would find this process's own mutex).
pub fn wait_for_previous(timeout: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        if !already_running() {
            return false;
        }
        if start.elapsed() >= timeout {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Hand our arguments to the running instance.
pub fn forward(app_dir: &Path, args: &[String]) {
    let dir = inbox_dir(app_dir);
    let _ = std::fs::create_dir_all(&dir);
    let payload = serde_json::to_string(args).unwrap_or_else(|_| "[]".into());
    let tmp = dir.join(format!("{}.tmp", uuid_like()));
    if std::fs::write(&tmp, payload).is_ok() {
        let _ = std::fs::rename(&tmp, tmp.with_extension("json"));
    }
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }
}

fn uuid_like() -> String {
    format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

/// Collect pending messages (each is an argv list).
pub fn drain(app_dir: &Path) -> Vec<Vec<String>> {
    let dir = inbox_dir(app_dir);
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.extension().map(|x| x == "json").unwrap_or(false) {
                if let Ok(t) = std::fs::read_to_string(&p) {
                    if let Ok(v) = serde_json::from_str::<Vec<String>>(&t) {
                        out.push(v);
                    }
                }
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    out
}
