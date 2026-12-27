use std::sync::{Arc, Mutex};
use windows::core::{implement, PCWSTR};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_MEDIA_AUDIO: u32 = WM_APP + 20;

#[derive(Clone, Default)]
pub struct MediaAudioState {
    pub media_active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub position_secs: u64,
    pub duration_secs: u64,
    pub thumbnail_bytes: Option<Vec<u8>>,
    pub thumbnail_hash: u64,
    pub volume_scalar: f32,
    pub muted: bool,
    pub audio_available: bool,
    pub audio_error: Option<String>,
}

#[derive(Clone, Copy)]
pub enum MediaCmd {
    Previous,
    PlayPause,
    Next,
    SeekSecs(u64),
    SetVolume(f32),
    ToggleMute,
}

#[derive(Clone)]
pub struct MediaAudioController {
    shared: Arc<Mutex<MediaAudioState>>,
    tx: std::sync::mpsc::Sender<MediaCmd>,
}

impl MediaAudioController {
    pub fn start(hwnd: HWND) -> Self {
        let shared = Arc::new(Mutex::new(MediaAudioState::default()));
        let (tx, rx) = std::sync::mpsc::channel::<MediaCmd>();
        let shared_bg = shared.clone();
        let hwnd_raw = hwnd.0 as isize;

        std::thread::spawn(move || {
            run_worker(hwnd_raw, shared_bg, rx);
        });

        Self { shared, tx }
    }

    pub fn snapshot(&self) -> MediaAudioState {
        self.shared.lock().unwrap().clone()
    }

    pub fn send(&self, cmd: MediaCmd) {
        let _ = self.tx.send(cmd);
    }
}

fn notify_ui(hwnd_raw: isize) {
    // SAFETY: Posts a user message to the valid main window handle.
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd_raw as *mut _)),
            WM_APP_MEDIA_AUDIO,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    hwnd_raw: isize,
    shared: Arc<Mutex<MediaAudioState>>,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if !pnotify.is_null() {
            // SAFETY: Core Audio passes a valid `AUDIO_VOLUME_NOTIFICATION_DATA` pointer during callback.
            let data = unsafe { &*pnotify };
            let mut guard = self.shared.lock().unwrap();
            guard.volume_scalar = data.fMasterVolume.clamp(0.0, 1.0);
            guard.muted = data.bMuted.as_bool();
            guard.audio_available = true;
            guard.audio_error = None;
        }
        notify_ui(self.hwnd_raw);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceChangeClient {
    tx: std::sync::mpsc::Sender<InternalEv>,
}

enum InternalEv {
    RebindAudio,
    RefreshMedia,
}

impl IMMNotificationClient_Impl for DeviceChangeClient_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eMultimedia {
            let _ = self.tx.send(InternalEv::RebindAudio);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(
        &self,
        _: &PCWSTR,
        _: &windows::Win32::Foundation::PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

fn run_worker(
    hwnd_raw: isize,
    shared: Arc<Mutex<MediaAudioState>>,
    cmd_rx: std::sync::mpsc::Receiver<MediaCmd>,
) {
    // SAFETY: Initializes MTA COM and WinRT on this background worker thread.
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<InternalEv>();

    // Bind Core Audio endpoint volume + device change listener
    // SAFETY: Creates `MMDeviceEnumerator` COM object on initialized MTA thread.
    let enumerator: Option<IMMDeviceEnumerator> =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
    let _dev_client: Option<IMMNotificationClient> = enumerator.as_ref().and_then(|en| {
        let client: IMMNotificationClient = DeviceChangeClient { tx: ev_tx.clone() }.into();
        // SAFETY: Registers valid `IMMNotificationClient` with `IMMDeviceEnumerator`.
        unsafe { en.RegisterEndpointNotificationCallback(&client).ok()? };
        Some(client)
    });

    let mut endpoint_vol: Option<IAudioEndpointVolume> = None;
    let mut vol_cb: Option<IAudioEndpointVolumeCallback> = None;
    rebind_audio(
        hwnd_raw,
        &enumerator,
        &mut endpoint_vol,
        &mut vol_cb,
        &shared,
    );

    // Bind SMTC session manager + event handlers
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()
        .and_then(|op| op.get().ok());
    let mut bound_session: Option<GlobalSystemMediaTransportControlsSession> = None;

    if let Some(m) = &mgr {
        let tx1 = ev_tx.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx1.send(InternalEv::RefreshMedia);
            Ok(())
        }));
        let tx2 = ev_tx.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            SessionsChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx2.send(InternalEv::RefreshMedia);
            Ok(())
        }));
    }

    refresh_media(&mgr, &mut bound_session, &ev_tx, &shared, hwnd_raw);

    // Event-driven loop: wakes on SMTC/Audio events or UI commands (no busy polling)
    loop {
        while let Ok(ev) = ev_rx.try_recv() {
            match ev {
                InternalEv::RebindAudio => rebind_audio(
                    hwnd_raw,
                    &enumerator,
                    &mut endpoint_vol,
                    &mut vol_cb,
                    &shared,
                ),
                InternalEv::RefreshMedia => {
                    refresh_media(&mgr, &mut bound_session, &ev_tx, &shared, hwnd_raw);
                }
            }
        }
        match cmd_rx.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(cmd) => match cmd {
                MediaCmd::Previous => {
                    if let Some(s) = &bound_session {
                        let _ = s.TrySkipPreviousAsync().and_then(|op| op.get());
                    }
                }
                MediaCmd::PlayPause => {
                    if let Some(s) = &bound_session {
                        let _ = s.TryTogglePlayPauseAsync().and_then(|op| op.get());
                    }
                }
                MediaCmd::Next => {
                    if let Some(s) = &bound_session {
                        let _ = s.TrySkipNextAsync().and_then(|op| op.get());
                    }
                }
                MediaCmd::SeekSecs(secs) => {
                    if let Some(s) = &bound_session {
                        let pos_100ns = (secs as i64).saturating_mul(10_000_000);
                        let _ = s
                            .TryChangePlaybackPositionAsync(pos_100ns)
                            .and_then(|op| op.get());
                    }
                }
                MediaCmd::SetVolume(v) => {
                    if let Some(ep) = &endpoint_vol {
                        // SAFETY: Sets master volume scalar on valid `IAudioEndpointVolume`.
                        unsafe {
                            let _ =
                                ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null());
                        }
                    }
                }
                MediaCmd::ToggleMute => {
                    if let Some(ep) = &endpoint_vol {
                        // SAFETY: Queries and toggles mute state on valid `IAudioEndpointVolume`.
                        unsafe {
                            if let Ok(m) = ep.GetMute() {
                                let _ = ep.SetMute(!m.as_bool(), std::ptr::null());
                            }
                        }
                    }
                }
            },
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn rebind_audio(
    hwnd_raw: isize,
    enumerator: &Option<IMMDeviceEnumerator>,
    endpoint_vol: &mut Option<IAudioEndpointVolume>,
    vol_cb: &mut Option<IAudioEndpointVolumeCallback>,
    shared: &Arc<Mutex<MediaAudioState>>,
) {
    if let (Some(ep), Some(cb)) = (endpoint_vol.take(), vol_cb.take()) {
        // SAFETY: Unregisters previous callback before dropping endpoint.
        unsafe {
            let _ = ep.UnregisterControlChangeNotify(&cb);
        }
    }
    let Some(en) = enumerator else {
        let mut g = shared.lock().unwrap();
        g.audio_available = false;
        g.audio_error = Some("Audio device enumerator unavailable".into());
        return;
    };
    // SAFETY: Activates default multimedia render endpoint and registers volume callback.
    unsafe {
        match en.GetDefaultAudioEndpoint(eRender, eMultimedia) {
            Ok(dev) => match dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                Ok(ep) => {
                    let vol = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                    let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    let cb: IAudioEndpointVolumeCallback = VolumeCallback {
                        hwnd_raw,
                        shared: shared.clone(),
                    }
                    .into();
                    let _ = ep.RegisterControlChangeNotify(&cb);
                    *endpoint_vol = Some(ep);
                    *vol_cb = Some(cb);
                    let mut g = shared.lock().unwrap();
                    g.volume_scalar = vol.clamp(0.0, 1.0);
                    g.muted = muted;
                    g.audio_available = true;
                    g.audio_error = None;
                }
                Err(e) => {
                    let mut g = shared.lock().unwrap();
                    g.audio_available = false;
                    g.audio_error = Some(format!("Audio endpoint error: {e}"));
                }
            },
            Err(e) => {
                let mut g = shared.lock().unwrap();
                g.audio_available = false;
                g.audio_error = Some(format!("No audio output: {e}"));
            }
        }
    }
    notify_ui(hwnd_raw);
}

fn refresh_media(
    mgr: &Option<GlobalSystemMediaTransportControlsSessionManager>,
    bound_session: &mut Option<GlobalSystemMediaTransportControlsSession>,
    ev_tx: &std::sync::mpsc::Sender<InternalEv>,
    shared: &Arc<Mutex<MediaAudioState>>,
    hwnd_raw: isize,
) {
    let session = mgr.as_ref().and_then(|m| m.GetCurrentSession().ok());
    let same_session = match (&*bound_session, &session) {
        (Some(a), Some(b)) => a.SourceAppUserModelId().ok() == b.SourceAppUserModelId().ok(),
        (None, None) => true,
        _ => false,
    };
    if !same_session {
        *bound_session = session.clone();
        if let Some(s) = &session {
            let tx1 = ev_tx.clone();
            let _ = s.MediaPropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                MediaPropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx1.send(InternalEv::RefreshMedia);
                Ok(())
            }));
            let tx2 = ev_tx.clone();
            let _ = s.PlaybackInfoChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                PlaybackInfoChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx2.send(InternalEv::RefreshMedia);
                Ok(())
            }));
            let tx3 = ev_tx.clone();
            let _ = s.TimelinePropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                TimelinePropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx3.send(InternalEv::RefreshMedia);
                Ok(())
            }));
        }
    }

    let Some(s) = session else {
        let mut g = shared.lock().unwrap();
        g.media_active = false;
        g.playing = false;
        g.title.clear();
        g.artist.clear();
        g.thumbnail_bytes = None;
        g.thumbnail_hash = 0;
        g.position_secs = 0;
        g.duration_secs = 0;
        notify_ui(hwnd_raw);
        return;
    };

    let playing = s
        .GetPlaybackInfo()
        .and_then(|i| i.PlaybackStatus())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (pos_secs, dur_secs) = s
        .GetTimelineProperties()
        .map(|tl| {
            let pos = tl
                .Position()
                .map(|d| (d.Duration / 10_000_000).max(0) as u64)
                .unwrap_or(0);
            let end = tl
                .EndTime()
                .map(|d| (d.Duration / 10_000_000).max(0) as u64)
                .unwrap_or(0);
            (pos, end)
        })
        .unwrap_or((0, 0));

    let props = s
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|op| op.get().ok());
    let (title, artist) = props
        .as_ref()
        .map(|p| {
            (
                p.Title()
                    .map(|t| t.to_string_lossy().trim().to_string())
                    .unwrap_or_default(),
                p.Artist()
                    .map(|a| a.to_string_lossy().trim().to_string())
                    .unwrap_or_default(),
            )
        })
        .unwrap_or_default();

    if title.is_empty() && artist.is_empty() {
        let mut g = shared.lock().unwrap();
        g.media_active = false;
        g.playing = false;
        notify_ui(hwnd_raw);
        return;
    }

    let key = fnv1a(format!("{title}|{artist}").as_bytes());
    let prev_hash = shared.lock().unwrap().thumbnail_hash;
    let new_thumb = if key != prev_hash {
        props.as_ref().and_then(read_thumbnail_bytes)
    } else {
        None
    };

    {
        let mut g = shared.lock().unwrap();
        g.media_active = true;
        g.playing = playing;
        g.title = title;
        g.artist = artist;
        g.position_secs = pos_secs;
        g.duration_secs = dur_secs;
        if key != prev_hash {
            g.thumbnail_hash = key;
            g.thumbnail_bytes = new_thumb;
        }
    }
    notify_ui(hwnd_raw);
}

fn read_thumbnail_bytes(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Vec<u8>> {
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
