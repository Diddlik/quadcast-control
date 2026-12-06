//! Device thread for the QuadCast S RGB control device (0F8B, interface 0).
//! Each frame is two 64-byte HID feature reports (report ID 0): a header `04 F2 00 .. 01` (byte 8 = 01)
//! and the colors `81 RR GG BB 81 RR GG BB` (upper zone, then lower). The frames must keep coming
//! (about 10 per second): when they stop, the microphone falls back to its built-in colors.
//! Effects are animated here by changing the colors every frame; there is no brightness command.

use std::{sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::effect::{self, Colors, Effect, Preset};

pub type Rgb = [u8; 3];

/// Feature reports (report ID 0 + 64 bytes) for one frame: header, then colors (upper, lower).
pub fn color_packets(upper: Rgb, lower: Rgb) -> [[u8; 65]; 2] {
    let mut header = [0u8; 65];
    header[1..3].copy_from_slice(&[0x04, 0xF2]);
    header[9] = 0x01;
    let mut colors = [0u8; 65];
    colors[1] = 0x81;
    colors[2..5].copy_from_slice(&upper);
    colors[5] = 0x81;
    colors[6..9].copy_from_slice(&lower);
    [header, colors]
}

/// Colors (upper, lower) to send: black while Mic aus, else the preset's effect.
/// Stumm needs nothing here: while Stumm the device turns the light off itself and ignores color frames.
pub fn frame(preset: &Preset, elapsed: Duration, seed: u64, mic_off: bool) -> (Rgb, Rgb) {
    if mic_off {
        ([0; 3], [0; 3])
    } else {
        effect::colors(preset, elapsed, seed)
    }
}

/// Something feature reports can be sent to; the real one is the HID device.
pub trait Port {
    fn send(&mut self, report: &[u8; 65]) -> Result<(), ()>;
}

/// Holds the open port and reopens it after a failure (e.g. unplug).
pub struct Link<P, O> {
    open: O,
    port: Option<P>,
}

impl<P: Port, O: FnMut() -> Option<P>> Link<P, O> {
    pub fn new(open: O) -> Self {
        Self { open, port: None }
    }

    /// Sends one color frame, opening the port if needed. Returns whether the device is connected.
    pub fn tick(&mut self, upper: Rgb, lower: Rgb) -> bool {
        if self.port.is_none() {
            self.port = (self.open)();
        }
        let Some(port) = &mut self.port else { return false };
        if color_packets(upper, lower).iter().all(|r| port.send(r).is_ok()) {
            true
        } else {
            self.port = None;
            false
        }
    }
}

impl Port for hidapi::HidDevice {
    fn send(&mut self, report: &[u8; 65]) -> Result<(), ()> {
        self.send_feature_report(report).map_err(|_| ())
    }
}

const VID: u16 = 0x03F0;
const PID_CONTROL: u16 = 0x0F8B;

/// What the UI sees and sets. Shared between Tauri commands and the device thread.
#[derive(Clone, serde::Serialize)]
pub struct DeviceState {
    pub preset: Preset,
    pub connected: bool,
}

pub type Shared = Arc<Mutex<DeviceState>>;

/// Starts the device thread: streams the preset's effect colors at ~10 Hz and emits `device-connected` on change.
pub fn spawn(app: AppHandle) -> Shared {
    let shared = Arc::new(Mutex::new(DeviceState {
        preset: Preset { effect: Effect::Solid, speed: 50, brightness: 100, colors: Colors::Same(vec![[255, 255, 255]]) },
        connected: false,
    }));
    let state = shared.clone();
    thread::spawn(move || {
        let mut api = match hidapi::HidApi::new() {
            Ok(api) => api,
            Err(e) => return eprintln!("hidapi init failed: {e}"),
        };
        let mut link = Link::new(move || {
            api.refresh_devices().ok()?;
            api.device_list()
                .find(|d| d.vendor_id() == VID && d.product_id() == PID_CONTROL && d.interface_number() == 0)?
                .open_device(&api)
                .ok()
        });
        let start = Instant::now();
        // New random colors for Confetti and Twilight on every start.
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        loop {
            if crate::ngenuity::PAUSED.load(std::sync::atomic::Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
            let mic_off = app.try_state::<crate::audio::Audio>().is_some_and(|a| a.mic_off());
            let ((upper, lower), connected) = {
                let s = state.lock().unwrap();
                (frame(&s.preset, start.elapsed(), seed, mic_off), s.connected)
            };
            let now = link.tick(upper, lower);
            if now != connected {
                state.lock().unwrap().connected = now;
                let _ = app.emit("device-connected", now);
            }
            // While unplugged, look for the device once a second instead of enumerating at 10 Hz.
            thread::sleep(Duration::from_millis(if now { 100 } else { 1000 }));
        }
    });
    shared
}

#[tauri::command]
pub fn get_device_state(state: State<Shared>) -> DeviceState {
    state.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_preset(state: State<Shared>, preset: Preset) {
    state.lock().unwrap().preset = preset;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_black_while_mic_aus_and_runs_on_after() {
        let p = Preset { effect: Effect::Solid, speed: 50, brightness: 100, colors: Colors::PerZone(vec![[255, 0, 0]], vec![[0, 0, 255]]) };
        let t = Duration::from_secs(3);
        assert_eq!(frame(&p, t, 0, true), ([0, 0, 0], [0, 0, 0]));
        assert_eq!(frame(&p, t, 0, false), ([255, 0, 0], [0, 0, 255]));
    }

    #[test]
    fn color_packets_match_protocol() {
        let [header, colors] = color_packets([0x11, 0x22, 0x33], [0xAA, 0xBB, 0xCC]);
        let mut h = [0u8; 65];
        h[1] = 0x04;
        h[2] = 0xF2;
        h[9] = 0x01;
        assert_eq!(header, h);
        let mut c = [0u8; 65];
        c[1..9].copy_from_slice(&[0x81, 0x11, 0x22, 0x33, 0x81, 0xAA, 0xBB, 0xCC]);
        assert_eq!(colors, c);
    }

    /// Fake device: records sent reports, fails once `fail` is set.
    struct Fake {
        sent: std::rc::Rc<std::cell::RefCell<Vec<[u8; 65]>>>,
        fail: std::rc::Rc<std::cell::Cell<bool>>,
    }

    impl Port for Fake {
        fn send(&mut self, report: &[u8; 65]) -> Result<(), ()> {
            if self.fail.get() {
                return Err(());
            }
            self.sent.borrow_mut().push(*report);
            Ok(())
        }
    }

    #[test]
    fn link_reconnects_after_unplug() {
        use std::{cell::{Cell, RefCell}, rc::Rc};
        let sent = Rc::new(RefCell::new(Vec::new()));
        let fail = Rc::new(Cell::new(false));
        let present = Rc::new(Cell::new(false));
        let (s, f, p) = (sent.clone(), fail.clone(), present.clone());
        let mut link = Link::new(move || {
            p.get().then(|| Fake { sent: s.clone(), fail: f.clone() })
        });
        let (up, low) = ([1, 2, 3], [4, 5, 6]);

        assert!(!link.tick(up, low), "no device plugged in");
        assert!(sent.borrow().is_empty());

        present.set(true);
        assert!(link.tick(up, low));
        assert_eq!(*sent.borrow(), color_packets(up, low).to_vec());

        // Unplug: send fails, link reports disconnected.
        present.set(false);
        fail.set(true);
        assert!(!link.tick(up, low));
        assert!(!link.tick(up, low));

        // Replug: a new handle is opened and colors are sent again.
        sent.borrow_mut().clear();
        fail.set(false);
        present.set(true);
        assert!(link.tick(up, low));
        assert_eq!(*sent.borrow(), color_packets(up, low).to_vec());
    }
}
