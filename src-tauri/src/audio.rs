//! Audio controls: Mic volume (FU 10, capture endpoint), Headphone volume (FU 9, render endpoint)
//! and Monitoring (FU 13, in the render endpoint's device topology).
//! Mic aus is the mute of the capture endpoint. The microphone is a USB Audio Class 1 device (0D8B):
//! the capsule feeds FU 10 (to the PC) and FU 13; FU 13 and the USB playback stream meet in a mixer
//! that feeds FU 9 and the headphone jack. Windows exposes FU 10 and FU 9 as endpoint volumes and
//! FU 13 only as parts of the render endpoint's device topology. Tap-to-mute (Stumm) is separate
//! and handled inside the device; it never changes FU 10.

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

/// A part on the topology path from the speaker connector up to the microphone connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Volume,
    Mute,
    Other,
}

/// Indices of the Monitoring volume and mute (FU 13): the ones closest to the microphone.
pub fn monitoring_parts(path: &[PartKind]) -> Option<(usize, usize)> {
    let volume = path.iter().rposition(|&k| k == PartKind::Volume)?;
    let mute = path.iter().rposition(|&k| k == PartKind::Mute)?;
    Some((volume, mute))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Mic,
    Headphone,
    Monitoring,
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
    pub monitoring: Option<Level>,
}

/// What a profile stores for one channel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub slider: u8,
    pub muted: bool,
}

/// The three channels as a profile stores them. `None`: not known, left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Settings {
    pub mic: Option<Setting>,
    pub headphone: Option<Setting>,
    pub monitoring: Option<Setting>,
}

impl Settings {
    fn entries(&self) -> [(Channel, Option<Setting>); 3] {
        [(Channel::Mic, self.mic), (Channel::Headphone, self.headphone), (Channel::Monitoring, self.monitoring)]
    }
}

impl AudioState {
    fn get(&self, ch: Channel) -> Option<Level> {
        match ch {
            Channel::Mic => self.mic,
            Channel::Headphone => self.headphone,
            Channel::Monitoring => self.monitoring,
        }
    }
}

/// Profile settings for the channels that were missing `before` and are there `now` (start or replug).
pub fn to_apply(before: &AudioState, now: &AudioState, profile: &Settings) -> Vec<(Channel, Setting)> {
    profile
        .entries()
        .into_iter()
        .filter(|&(ch, _)| before.get(ch).is_none() && now.get(ch).is_some())
        .filter_map(|(ch, s)| Some((ch, s?)))
        .collect()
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
    /// A profile was switched to: set every channel it has a setting for. Every switch sends one,
    /// and recording into the profiles pauses until it is applied (`profiles::applied`).
    Apply(Settings),
    /// The OS reported a volume or mute change.
    Changed,
}

pub struct Audio {
    state: Arc<Mutex<AudioState>>,
    tx: mpsc::Sender<Cmd>,
}

/// How long the audio controls must rest before recorded levels are saved, so a slider drag
/// does not write the profiles file on every step.
const SAVE_AFTER: Duration = Duration::from_millis(500);

/// Starts the audio thread: applies commands, follows OS changes and emits `audio-changed`.
pub fn spawn(app: AppHandle) -> Audio {
    let state = Arc::new(Mutex::new(AudioState::default()));
    let (tx, rx) = mpsc::channel();
    let (shared, notify) = (state.clone(), tx.clone());
    thread::spawn(move || {
        #[cfg(windows)]
        match windows_audio::Wasapi::new(notify) {
            Ok(backend) => run(&app, &shared, &rx, backend),
            Err(e) => eprintln!("audio init failed: {e}"),
        }
        #[cfg(not(windows))]
        {
            let _ = (app, shared, rx, notify);
            eprintln!("audio controls are only available on Windows so far");
        }
    });
    Audio { state, tx }
}

/// The audio thread's loop; returns when the command channel closes.
#[cfg_attr(not(windows), allow(dead_code))]
fn run(app: &AppHandle, shared: &Mutex<AudioState>, rx: &mpsc::Receiver<Cmd>, mut backend: impl Backend) {
    // Recorded levels not saved yet; saved once no change came for `SAVE_AFTER`.
    let mut unsaved = false;
    loop {
        let before = *shared.lock().unwrap();
        let mut now = backend.read();
        // Start or replug: the active profile wins over what Windows has, before anything is recorded.
        let missing = to_apply(&before, &now, &crate::profiles::active_audio(app));
        if !missing.is_empty() {
            apply(&backend, &missing);
            now = backend.read();
        }
        if now != before {
            *shared.lock().unwrap() = now;
            let _ = app.emit("audio-changed", now);
            unsaved |= crate::profiles::record(app, &now);
            if now.mic.map(|l| l.muted) != before.mic.map(|l| l.muted) {
                crate::tray::refresh(app);
            }
        }
        // Re-check for plugged/unplugged endpoints once a second.
        match rx.recv_timeout(if unsaved { SAVE_AFTER } else { Duration::from_secs(1) }) {
            Ok(Cmd::Slider(ch, pos)) => backend.set_slider(ch, pos),
            Ok(Cmd::Muted(ch, muted)) => backend.set_muted(ch, muted),
            Ok(Cmd::Apply(settings)) => {
                let all: Vec<_> = settings.entries().into_iter().filter_map(|(ch, s)| Some((ch, s?))).collect();
                apply(&backend, &all);
                crate::profiles::applied(app);
            }
            Ok(Cmd::Changed) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if std::mem::take(&mut unsaved) {
                    crate::profiles::save_recorded(app);
                }
                backend.refresh();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn apply(backend: &impl Backend, settings: &[(Channel, Setting)]) {
    for &(ch, s) in settings {
        backend.set_slider(ch, s.slider);
        backend.set_muted(ch, s.muted);
    }
}

impl Audio {
    /// The Mic volume endpoint as Windows has it; `None` while no microphone is found.
    pub fn mic(&self) -> Option<Level> {
        self.state.lock().unwrap().mic
    }

    pub fn mic_off(&self) -> bool {
        self.mic().is_some_and(|l| l.muted)
    }

    /// Switches Mic aus in Windows.
    pub fn set_mic_off(&self, off: bool) {
        let _ = self.tx.send(Cmd::Muted(Channel::Mic, off));
    }

    pub fn apply(&self, settings: Settings) {
        let _ = self.tx.send(Cmd::Apply(settings));
    }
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
        core::{implement, Interface, Result, GUID, PWSTR},
        Win32::{
            Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
            Media::Audio::{
                eCapture, eRender, Connector, EDataFlow, IAudioMute, IAudioVolumeLevel,
                IDeviceTopology, IMMDevice, IPart, Endpoints::{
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

    use super::{
        db_to_slider, is_quadcast, monitoring_parts, slider_to_db, AudioState, Backend, Channel,
        Cmd, Level, PartKind,
    };

    /// KSNODETYPE_MICROPHONE, the subtype of the topology connector for the microphone capsule.
    const KSNODETYPE_MICROPHONE: GUID = GUID::from_u128(0xDFF21BE1_F70F_11D0_B917_00A0C9223196);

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
        /// Only on the render endpoint.
        monitoring: Option<Monitoring>,
    }

    /// FU 13: the volume and mute parts between the microphone and the mixer. Walking upstream from
    /// the render endpoint's "Speakers" connector gives Speakers, DAC, FU 9 volume and mute, Sum,
    /// SuperMix, FU 13 volume (-30..-6 dB) and mute, ADC, Microphone.
    struct Monitoring {
        volume: IAudioVolumeLevel,
        mute: IAudioMute,
    }

    impl Monitoring {
        /// Walks the render topology upstream from the speaker to the microphone connector.
        fn find(device: &IMMDevice) -> Result<Option<Self>> {
            unsafe {
                let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None)?;
                let speaker: IPart = topology.GetConnector(0)?.GetConnectedTo()?.cast()?;
                let Some(path) = path_to_mic(speaker) else { return Ok(None) };
                let kinds: Vec<_> = path.iter().map(kind).collect();
                let Some((v, m)) = monitoring_parts(&kinds) else { return Ok(None) };
                Ok(Some(Self { volume: activate(&path[v])?, mute: activate(&path[m])? }))
            }
        }

        fn level(&self) -> Result<Level> {
            unsafe {
                let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
                self.volume.GetLevelRange(0, &mut min, &mut max, &mut step)?;
                let db = self.volume.GetLevel(0)?;
                let muted = self.mute.GetMute()?.as_bool();
                Ok(Level { slider: db_to_slider(db, min, max), db, muted })
            }
        }

        fn set_db(&self, db: f32) -> Result<()> {
            unsafe { self.volume.SetLevelUniform(db, None) }
        }
    }

    /// The parts from `part` upstream to the microphone connector, if there is one.
    fn path_to_mic(part: IPart) -> Option<Vec<IPart>> {
        unsafe {
            if part.GetPartType().ok()? == Connector && part.GetSubType().ok()? == KSNODETYPE_MICROPHONE {
                return Some(vec![part]);
            }
            let parts = part.EnumPartsIncoming().ok()?;
            for i in 0..parts.GetCount().ok()? {
                if let Some(mut path) = path_to_mic(parts.GetPart(i).ok()?) {
                    path.insert(0, part);
                    return Some(path);
                }
            }
            None
        }
    }

    fn activate<T: Interface>(part: &IPart) -> Result<T> {
        unsafe {
            let mut p = std::ptr::null_mut();
            part.Activate(CLSCTX_ALL.0, &T::IID, Some(&mut p))?;
            Ok(T::from_raw(p))
        }
    }

    fn kind(part: &IPart) -> PartKind {
        if activate::<IAudioVolumeLevel>(part).is_ok() {
            PartKind::Volume
        } else if activate::<IAudioMute>(part).is_ok() {
            PartKind::Mute
        } else {
            PartKind::Other
        }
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
                    // An endpoint whose name cannot be read is not ours; it must not hide the QuadCast.
                    let name = device
                        .OpenPropertyStore(STGM_READ)
                        .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
                        .and_then(|value| PropVariantToStringAlloc(&value))
                        .map(take_string);
                    if !name.is_ok_and(|n| is_quadcast(&n)) {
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
                    let monitoring =
                        if flow == eRender { Monitoring::find(&device).unwrap_or(None) } else { None };
                    return Ok(Some(Endpoint { id, volume, callback, monitoring }));
                }
                Ok(None)
            }
        }

        fn endpoint(&self, ch: Channel) -> Option<&Endpoint> {
            match ch {
                Channel::Mic => self.mic.as_ref(),
                Channel::Headphone => self.headphone.as_ref(),
                Channel::Monitoring => None,
            }
        }

        fn monitoring(&self) -> Option<&Monitoring> {
            self.headphone.as_ref()?.monitoring.as_ref()
        }
    }

    /// Copies a COM-allocated string and frees it.
    fn take_string(s: PWSTR) -> String {
        let out = unsafe { s.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(s.0 as _)) };
        out
    }

    /// Needs a plugged-in QuadCast S; run with `--test-threads=1`. Changes each value briefly and restores it.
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

    /// Needs a plugged-in QuadCast S; run with `--test-threads=1`. Changes Monitoring briefly and restores it.
    #[cfg(test)]
    #[test]
    #[ignore]
    fn real_monitoring_follows_changes_and_restores() {
        let wasapi = Wasapi::new(std::sync::mpsc::channel().0).unwrap();
        let mon = wasapi.monitoring().expect("Monitoring reachable through the render topology");
        let orig = mon.level().unwrap();
        let target = if orig.slider > 50 { orig.slider - 10 } else { orig.slider + 10 };
        wasapi.set_slider(Channel::Monitoring, target);
        let changed = mon.level().unwrap();
        mon.set_db(orig.db).unwrap();
        wasapi.set_muted(Channel::Monitoring, !orig.muted);
        let toggled = mon.level().unwrap().muted;
        wasapi.set_muted(Channel::Monitoring, orig.muted);
        println!("Monitoring: {orig:?} -> slider {} ({} dB), mute toggled {}", changed.slider, changed.db, toggled != orig.muted);
        assert!(changed.slider.abs_diff(target) <= 1);
        assert_ne!(toggled, orig.muted);
        assert_eq!(mon.level().unwrap(), orig);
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
            AudioState {
                mic: level(Channel::Mic),
                headphone: level(Channel::Headphone),
                monitoring: self.monitoring().and_then(|m| m.level().ok()),
            }
        }

        fn set_slider(&self, ch: Channel, pos: u8) {
            if let (Channel::Monitoring, Some(m)) = (ch, self.monitoring()) {
                unsafe {
                    let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
                    if m.volume.GetLevelRange(0, &mut min, &mut max, &mut step).is_ok() {
                        let _ = m.set_db(slider_to_db(pos, min, max));
                    }
                }
                return;
            }
            let Some(ep) = self.endpoint(ch) else { return };
            unsafe {
                let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
                if ep.volume.GetVolumeRange(&mut min, &mut max, &mut step).is_ok() {
                    let _ = ep.volume.SetMasterVolumeLevel(slider_to_db(pos, min, max), std::ptr::null());
                }
            }
        }

        fn set_muted(&self, ch: Channel, muted: bool) {
            if let (Channel::Monitoring, Some(m)) = (ch, self.monitoring()) {
                let _ = unsafe { m.mute.SetMute(muted, None) };
            }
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
    fn monitoring_is_the_volume_and_mute_closest_to_the_microphone() {
        use PartKind::*;
        // Speakers, DAC, Volume (FU 9), Mute (FU 9), Sum, SuperMix, Volume (FU 13), Mute (FU 13), ADC, Microphone
        let path = [Other, Other, Volume, Mute, Other, Other, Volume, Mute, Other, Other];
        assert_eq!(monitoring_parts(&path), Some((6, 7)));
        assert_eq!(monitoring_parts(&[Other, Volume, Other]), None);
    }

    #[test]
    fn quadcast_endpoints_match_others_do_not() {
        assert!(is_quadcast("Microphone (HyperX QuadCast S)"));
        assert!(is_quadcast("Speakers (HyperX QuadCast S)"));
        assert!(is_quadcast("Mikrofon (2- HyperX QuadCast S)"));
        assert!(!is_quadcast("Microphone (Realtek(R) Audio)"));
        assert!(!is_quadcast("Microphone (HyperX QuadCast)"));
    }

    #[test]
    fn channels_that_reappear_get_the_profile_setting_others_stay() {
        let l = Some(Level { slider: 50, db: -10.0, muted: false });
        let s = |slider| Some(Setting { slider, muted: true });
        let profile = Settings { mic: s(10), headphone: s(20), monitoring: None };
        let before = AudioState { mic: None, headphone: l, monitoring: None };
        let now = AudioState { mic: l, headphone: l, monitoring: l };
        // Headphone was there already; Monitoring was never recorded.
        assert_eq!(to_apply(&before, &now, &profile), [(Channel::Mic, Setting { slider: 10, muted: true })]);
        assert!(to_apply(&now, &now, &profile).is_empty());
    }
}
