//! Stumm (tap-to-mute) state from 0F8B interface 1, usage page FFFF. On each tap the device sends
//! the input report `05 10 SS 00 00 00 00 00` there, but only while a program has the interface open.
//! The state cannot be asked for: the interface has no feature reports, and GET_REPORT for input
//! report 05 fails (tested read-only). So it stays unknown until the first tap.
//! Only shown; never passed on to Windows.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};

/// `None`: unknown, from start or replug until the first tap.
pub type Shared = Arc<Mutex<Option<bool>>>;

/// Reads a mute state report (`05 10 SS ...`, report ID first). `SS = 00` is Stumm, `01` is live (checked on the device). `Some(true)` = Stumm.
pub fn parse_report(report: &[u8]) -> Option<bool> {
    match report {
        [0x05, 0x10, ss, ..] => Some(*ss == 0x00),
        _ => None,
    }
}

/// Starts a thread that listens for mute reports, emits `mute-changed` and updates the tray.
/// The device only reports on a tap, so the state starts unknown and becomes unknown again when unplugged.
pub fn spawn(app: AppHandle) -> Shared {
    let shared = Shared::default();
    let muted = shared.clone();
    thread::spawn(move || {
        let mut api = match hidapi::HidApi::new() {
            Ok(api) => api,
            Err(e) => return eprintln!("hidapi init failed: {e}"),
        };
        let set = |now: Option<bool>| {
            if std::mem::replace(&mut *muted.lock().unwrap(), now) != now {
                crate::tray::refresh(&app);
                let _ = app.emit("mute-changed", now);
            }
        };
        loop {
            let device = api.refresh_devices().ok().and_then(|_| {
                api.device_list()
                    .find(|d| {
                        d.vendor_id() == 0x03F0
                            && d.product_id() == 0x0F8B
                            && d.interface_number() == 1
                            && d.usage_page() == 0xFFFF
                    })?
                    .open_device(&api)
                    .ok()
            });
            if let Some(device) = device {
                let mut buf = [0u8; 64];
                // Blocks until a report arrives; an error means the device is gone.
                while let Ok(n) = device.read(&mut buf) {
                    if let Some(now) = parse_report(&buf[..n]) {
                        set(Some(now));
                    }
                }
                set(None);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    shared
}

#[tauri::command]
pub fn get_muted(state: State<Shared>) -> Option<bool> {
    *state.lock().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_report_gives_stumm_state() {
        assert_eq!(parse_report(&[0x05, 0x10, 0x01, 0, 0, 0, 0, 0]), Some(false));
        assert_eq!(parse_report(&[0x05, 0x10, 0x00, 0, 0, 0, 0, 0]), Some(true));
    }

    #[test]
    fn other_or_short_reports_are_ignored() {
        assert_eq!(parse_report(&[0x05, 0x11, 0x01, 0, 0, 0, 0, 0]), None);
        assert_eq!(parse_report(&[0x04, 0x10, 0x01]), None);
        assert_eq!(parse_report(&[0x05, 0x10]), None);
        assert_eq!(parse_report(&[]), None);
    }
}
