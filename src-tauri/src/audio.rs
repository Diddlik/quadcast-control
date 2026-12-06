//! Audio controls: Mic volume (FU 10, capture endpoint) and Headphone volume (FU 9, render endpoint).
//! Mic aus is the mute of the capture endpoint. See PROTOCOL.md "Audio".

use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

/// Slider position (0..=100) to dB, linear between the endpoint's limits.
pub fn slider_to_db(pos: u8, min_db: f32, max_db: f32) -> f32 {
    min_db + (max_db - min_db) * f32::from(pos.min(100)) / 100.0
}

/// dB to the nearest slider position (0..=100), clamped to the endpoint's limits.
pub fn db_to_slider(db: f32, min_db: f32, max_db: f32) -> u8 {
    if max_db <= min_db {
        return 0;
    }
    ((db - min_db) / (max_db - min_db) * 100.0).round().clamp(0.0, 100.0) as u8
}

/// Whether a Windows endpoint name belongs to the QuadCast S, e.g. "Microphone (HyperX QuadCast S)".
pub fn is_quadcast(name: &str) -> bool {
    name.contains("HyperX QuadCast S")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Mic,
    Headphone,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Level {
    pub slider: u8,
    pub db: f32,
    pub muted: bool,
}

/// What the UI sees. `None` means the endpoint is missing (microphone unplugged).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct AudioState {
    pub mic: Option<Level>,
    pub headphone: Option<Level>,
}

/// OS audio access. Windows uses the Core Audio API; Linux and macOS come later.
pub trait Backend {
    /// Looks up the QuadCast endpoints again, e.g. after the microphone was plugged in.
    fn refresh(&mut self);
    fn read(&self) -> AudioState;
    fn set_slider(&self, ch: Channel, pos: u8);
    fn set_muted(&self, ch: Channel, muted: bool);
}

pub enum Cmd {
    Slider(Channel, u8),
    Muted(Channel, bool),
    /// The OS reported a volume or mute change.
    Changed,
}

pub struct Audio {
    state: Arc<Mutex<AudioState>>,
    tx: mpsc::Sender<Cmd>,
}

/// Starts the audio thread: applies commands, follows OS changes and emits `audio-changed`.
pub fn spawn(app: AppHandle) -> Audio {
    let state = Arc::new(Mutex::new(AudioState::default()));
    let (tx, rx) = mpsc::channel();
    let (shared, notify) = (state.clone(), tx.clone());
    thread::spawn(move || {
        let mut backend = match windows_audio::Wasapi::new(notify) {
            Ok(b) => b,
            Err(e) => return eprintln!("audio init failed: {e}"),
        };
        loop {
            let now = backend.read();
            if now != *shared.lock().unwrap() {
                *shared.lock().unwrap() = now;
                let _ = app.emit("audio-changed", now);
            }
            // Re-check for plugged/unplugged endpoints once a second.
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Cmd::Slider(ch, pos)) => backend.set_slider(ch, pos),
                Ok(Cmd::Muted(ch, muted)) => backend.set_muted(ch, muted),
                Ok(Cmd::Changed) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => backend.refresh(),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    Audio { state, tx }
}

#[tauri::command]
pub fn get_audio_state(audio: State<Audio>) -> AudioState {
    *audio.state.lock().unwrap()
}

#[tauri::command]
pub fn set_audio_slider(audio: State<Audio>, channel: Channel, slider: u8) {
    let _ = audio.tx.send(Cmd::Slider(channel, slider));
}

#[tauri::command]
pub fn set_audio_muted(audio: State<Audio>, channel: Channel, muted: bool) {
    let _ = audio.tx.send(Cmd::Muted(channel, muted));
}

#[cfg(windows)]
mod windows_audio {
    use std::sync::mpsc::Sender;

    use windows::{
        core::{implement, Result, PWSTR},
        Win32::{
            Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
            Media::Audio::{
                eCapture, eRender, EDataFlow, Endpoints::{
                    IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                    IAudioEndpointVolumeCallback_Impl,
                },
                IMMDeviceEnumerator, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA,
                DEVICE_STATE_ACTIVE,
            },
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL,
                StructuredStorage::PropVariantToStringAlloc, COINIT_MULTITHREADED, STGM_READ,
            },
        },
    };

    use super::{db_to_slider, is_quadcast, slider_to_db, AudioState, Backend, Channel, Cmd, Level};

    #[implement(IAudioEndpointVolumeCallback)]
    struct Changed(Sender<Cmd>);

    impl IAudioEndpointVolumeCallback_Impl for Changed_Impl {
        fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
            let _ = self.0.send(Cmd::Changed);
            Ok(())
        }
    }

    /// One QuadCast endpoint with its change callback registered.
    struct Endpoint {
        id: String,
        volume: IAudioEndpointVolume,
        callback: IAudioEndpointVolumeCallback,
    }

    impl Drop for Endpoint {
        fn drop(&mut self) {
            unsafe {
                let _ = self.volume.UnregisterControlChangeNotify(&self.callback);
            }
        }
    }

    impl Endpoint {
        fn level(&self) -> Result<Level> {
            unsafe {
                let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
                self.volume.GetVolumeRange(&mut min, &mut max, &mut step)?;
                let db = self.volume.GetMasterVolumeLevel()?;
                let muted = self.volume.GetMute()?.as_bool();
                Ok(Level { slider: db_to_slider(db, min, max), db, muted })
            }
        }
    }

    pub struct Wasapi {
        enumerator: IMMDeviceEnumerator,
        notify: Sender<Cmd>,
        mic: Option<Endpoint>,
        headphone: Option<Endpoint>,
    }

    impl Wasapi {
        pub fn new(notify: Sender<Cmd>) -> Result<Self> {
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                let enumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let mut wasapi = Self { enumerator, notify, mic: None, headphone: None };
                wasapi.refresh();
                Ok(wasapi)
            }
        }

        /// The first active QuadCast endpoint of a direction, reusing `current` if it is still the one.
        fn find(&self, flow: EDataFlow, current: Option<Endpoint>) -> Result<Option<Endpoint>> {
            unsafe {
                let devices = self.enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
                for i in 0..devices.GetCount()? {
                    let device = devices.Item(i)?;
                    let name = take_string(PropVariantToStringAlloc(
                        &device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?,
                    )?);
                    if !is_quadcast(&name) {
                        continue;
                    }
                    let id = take_string(device.GetId()?);
                    if let Some(ep) = current.filter(|ep| ep.id == id) {
                        return Ok(Some(ep));
                    }
                    let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                    let callback: IAudioEndpointVolumeCallback =
                        Changed(self.notify.clone()).into();
                    volume.RegisterControlChangeNotify(&callback)?;
                    return Ok(Some(Endpoint { id, volume, callback }));
                }
                Ok(None)
            }
        }

        fn endpoint(&self, ch: Channel) -> Option<&Endpoint> {
            match ch {
                Channel::Mic => self.mic.as_ref(),
                Channel::Headphone => self.headphone.as_ref(),
            }
        }
    }

    /// Copies a COM-allocated string and frees it.
    fn take_string(s: PWSTR) -> String {
        let out = unsafe { s.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(s.0 as _)) };
        out
    }

    /// Needs a plugged-in QuadCast S. Changes each value briefly and restores it.
    #[cfg(test)]
    #[test]
    #[ignore]
    fn real_endpoints_follow_changes_and_restore() {
        use std::{sync::mpsc, time::Duration};
        let (tx, rx) = mpsc::channel();
        let wasapi = Wasapi::new(tx).unwrap();
        let before = wasapi.read();
        println!("{before:?}");
        for ch in [Channel::Mic, Channel::Headphone] {
            let ep = wasapi.endpoint(ch).expect("QuadCast endpoint present");
            let orig = ep.level().unwrap();
            let target = if orig.slider > 50 { orig.slider - 10 } else { orig.slider + 10 };
            wasapi.set_slider(ch, target);
            assert!(matches!(rx.recv_timeout(Duration::from_secs(2)), Ok(Cmd::Changed)));
            let changed = ep.level().unwrap();
            unsafe { ep.volume.SetMasterVolumeLevel(orig.db, std::ptr::null()).unwrap() };
            wasapi.set_muted(ch, !orig.muted);
            let toggled = ep.level().unwrap().muted;
            wasapi.set_muted(ch, orig.muted);
            println!("{ch:?}: slider {} -> {} ({} dB), mute toggled {}", orig.slider, changed.slider, changed.db, toggled != orig.muted);
            assert!(changed.slider.abs_diff(target) <= 1);
            assert_ne!(toggled, orig.muted);
        }
        assert_eq!(wasapi.read(), before);
    }

    impl Backend for Wasapi {
        fn refresh(&mut self) {
            let mic = self.mic.take();
            self.mic = self.find(eCapture, mic).unwrap_or(None);
            let headphone = self.headphone.take();
            self.headphone = self.find(eRender, headphone).unwrap_or(None);
        }

        fn read(&self) -> AudioState {
            let level = |ch| self.endpoint(ch).and_then(|ep| ep.level().ok());
            AudioState { mic: level(Channel::Mic), headphone: level(Channel::Headphone) }
        }

        fn set_slider(&self, ch: Channel, pos: u8) {
            let Some(ep) = self.endpoint(ch) else { return };
            unsafe {
                let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
                if ep.volume.GetVolumeRange(&mut min, &mut max, &mut step).is_ok() {
                    let _ = ep.volume.SetMasterVolumeLevel(slider_to_db(pos, min, max), std::ptr::null());
                }
            }
        }

        fn set_muted(&self, ch: Channel, muted: bool) {
            if let Some(ep) = self.endpoint(ch) {
                let _ = unsafe { ep.volume.SetMute(muted, std::ptr::null()) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_ends_and_middle_map_to_db_range() {
        assert_eq!(slider_to_db(0, -40.0, -3.0), -40.0);
        assert_eq!(slider_to_db(100, -40.0, -3.0), -3.0);
        assert_eq!(slider_to_db(50, -40.0, 0.0), -20.0);
    }

    #[test]
    fn db_maps_to_nearest_slider_position() {
        assert_eq!(db_to_slider(-40.0, -40.0, -3.0), 0);
        assert_eq!(db_to_slider(-3.0, -40.0, -3.0), 100);
        assert_eq!(db_to_slider(-20.0, -40.0, 0.0), 50);
        assert_eq!(db_to_slider(-19.9, -40.0, 0.0), 50);
        assert_eq!(db_to_slider(-19.7, -40.0, 0.0), 51);
    }

    #[test]
    fn db_outside_range_clamps() {
        assert_eq!(db_to_slider(-60.0, -40.0, -3.0), 0);
        assert_eq!(db_to_slider(10.0, -40.0, -3.0), 100);
    }

    #[test]
    fn empty_range_gives_slider_zero() {
        assert_eq!(db_to_slider(0.0, 0.0, 0.0), 0);
    }

    #[test]
    fn every_slider_position_survives_a_round_trip() {
        for pos in 0..=100 {
            assert_eq!(db_to_slider(slider_to_db(pos, -12.0, 6.8), -12.0, 6.8), pos);
        }
    }

    #[test]
    fn quadcast_endpoints_match_others_do_not() {
        assert!(is_quadcast("Microphone (HyperX QuadCast S)"));
        assert!(is_quadcast("Speakers (HyperX QuadCast S)"));
        assert!(is_quadcast("Mikrofon (2- HyperX QuadCast S)"));
        assert!(!is_quadcast("Microphone (Realtek(R) Audio)"));
        assert!(!is_quadcast("Microphone (HyperX QuadCast)"));
    }
}
