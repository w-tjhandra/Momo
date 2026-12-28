use super::{Action, Track};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::{
        Media::Audio::{
            eMultimedia, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator,
            MMDeviceEnumerator,
        },
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    },
};
pub(super) struct Player {
    manager: Option<Manager>,
    initialized: bool,
}
impl Default for Player {
    fn default() -> Self {
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        Self {
            manager: None,
            initialized,
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.manager = None;
        if self.initialized {
            unsafe { RoUninitialize() }
        }
    }
}
impl Player {
    pub(super) fn read(&mut self) -> Option<Track> {
        if self.manager.is_none() {
            self.manager = Manager::RequestAsync().ok()?.get().ok();
        }
        let session = self.manager.as_ref()?.GetCurrentSession().ok()?;
        let status = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
        let playing = status == Status::Playing;
        if !playing && status != Status::Paused {
            return None;
        }
        let data = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = data.Title().ok()?.to_string();
        if title.is_empty() {
            return None;
        }
        let artist = data.Artist().ok()?.to_string();
        let source = session.SourceAppUserModelId().ok()?.to_string();
        let timeline = session.GetTimelineProperties().ok();
        let duration = timeline
            .as_ref()
            .and_then(|t| t.EndTime().ok())
            .map_or(0, |v| v.Duration.max(0) as u64 / 10000);
        let position = timeline.and_then(|t| {
            let ms = t.Position().ok()?.Duration.max(0) as u64 / 10000;
            let delta = if playing {
                let stamp = t.LastUpdatedTime().ok()?.UniversalTime / 10000 - 11644473600000;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_millis() as i64;
                if stamp > 0 {
                    (now - stamp).max(0) as u64
                } else {
                    0
                }
            } else {
                0
            };
            Some((ms + delta).min(if duration > 0 { duration } else { u64::MAX }))
        });
        Some(Track {
            source,
            seekable: session
                .GetPlaybackInfo()
                .ok()
                .and_then(|i| i.Controls().ok())
                .and_then(|c| c.IsPlaybackPositionEnabled().ok())
                .unwrap_or(false),
            title,
            artist,
            playing,
            duration,
            position,
        })
    }
    pub(super) fn control(&self, source: &str, action: Action) {
        let Some(s) = self
            .manager
            .as_ref()
            .and_then(|m| m.GetCurrentSession().ok())
        else {
            return;
        };
        if !s
            .SourceAppUserModelId()
            .is_ok_and(|id| id.to_string() == source)
        {
            return;
        }
        let op = match action {
            Action::Previous => s.TrySkipPreviousAsync(),
            Action::Next => s.TrySkipNextAsync(),
            Action::Toggle => s.TryTogglePlayPauseAsync(),
            Action::Seek(ms) => s.TryChangePlaybackPositionAsync((ms as i64).saturating_mul(10000)),
            Action::Volume(_) => return,
        };
        let _ = op.and_then(|o| o.get());
    }
}
pub(super) struct Meter(IAudioMeterInformation);
impl Meter {
    pub(super) fn open() -> Option<Self> {
        unsafe {
            let e: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            Some(Self(device.Activate(CLSCTX_ALL, None).ok()?))
        }
    }
    pub(super) fn peak(&mut self) -> Option<f32> {
        unsafe { self.0.GetPeakValue().ok() }
    }
}
impl Player {
    pub(super) fn art(&self, _: &Track) -> Option<Vec<u8>> {
        use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
        let s = self.manager.as_ref()?.GetCurrentSession().ok()?;
        let thumb = s
            .TryGetMediaPropertiesAsync()
            .ok()?
            .get()
            .ok()?
            .Thumbnail()
            .ok()?;
        let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > super::ART_LIMIT {
            return None;
        }
        let buf = Buffer::Create(size as u32).ok()?;
        let data = stream
            .ReadAsync(&buf, size as u32, InputStreamOptions::None)
            .ok()?
            .get()
            .ok()?;
        let mut bytes = vec![0; data.Length().ok()? as usize];
        DataReader::FromBuffer(&data)
            .ok()?
            .ReadBytes(&mut bytes)
            .ok()?;
        Some(bytes)
    }
}
pub(super) fn volume(step: i8) -> Option<u8> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    // Called on the initialized media thread; retain the current mute state.
    unsafe {
        let e: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let value = (ep.GetMasterVolumeLevelScalar().ok()? * 100.).round() as u8;
        let next = super::adjust(value, step);
        ep.SetMasterVolumeLevelScalar(next as f32 / 100., std::ptr::null())
            .ok()?;
        Some(next)
    }
}
