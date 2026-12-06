//! Pauses color sending while NGENUITY (NGenuity2.exe) runs, so both don't overwrite each other.

use std::{sync::atomic::{AtomicBool, Ordering}, thread, time::Duration};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};

/// Set while NGENUITY runs; the device thread sends no colors then.
pub static PAUSED: AtomicBool = AtomicBool::new(false);

/// Whether a process list contains NGenuity2.exe. NGenuity2Helper.exe runs even when NGENUITY is closed.
pub fn should_pause<S: AsRef<str>>(names: &[S]) -> bool {
    names.iter().any(|n| n.as_ref().eq_ignore_ascii_case("NGenuity2.exe"))
}

/// Checks the process list every 2 s and emits `ngenuity-running` on change.
pub fn spawn(app: AppHandle) {
    thread::spawn(move || {
        let mut sys = match System::new() {
            Ok(sys) => sys,
            Err(e) => return eprintln!("process list unavailable: {e}"),
        };
        loop {
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
            let names: Vec<_> = sys.processes().values().map(|p| p.name().to_string_lossy()).collect();
            let now = should_pause(&names);
            if PAUSED.swap(now, Ordering::Relaxed) != now {
                let _ = app.emit("ngenuity-running", now);
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[tauri::command]
pub fn ngenuity_running() -> bool {
    PAUSED.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_only_for_ngenuity2() {
        assert!(should_pause(&["explorer.exe", "NGenuity2.exe"]));
        assert!(should_pause(&["ngenuity2.EXE"]));
        assert!(!should_pause(&["NGenuity2Helper.exe", "explorer.exe"]));
        assert!(!should_pause::<&str>(&[]));
    }
}
