//! The app started again (a data folder changed): the new process waits for the old one to end, so it
//! does not find it still running (single instance) and leave.

use std::time::Duration;

/// waits until the process `pid` has ended, `timeout` at most; answers whether it ended
pub fn process_wait(pid: u32, timeout: Duration) -> bool {
    wait_of(pid, timeout)
}

#[cfg(windows)]
fn wait_of(pid: u32, timeout: Duration) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    unsafe {
        // a process that cannot be opened has ended (or was never there)
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let ended = WaitForSingleObject(handle, timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        ended
    }
}

#[cfg(not(windows))]
fn wait_of(pid: u32, timeout: Duration) -> bool {
    let until = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < until {
        let is_alive = std::process::Command::new("kill").args(["-0", &pid.to_string()]).stderr(std::process::Stdio::null()).status().map(|status| status.success()).unwrap_or(false);
        if !is_alive {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}
