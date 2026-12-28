use super::{Action, Track};
use dbus::{
    arg::{PropMap, RefArg},
    blocking::{stdintf::org_freedesktop_dbus::Properties, Connection},
};
use std::{
    io::Read,
    os::fd::AsRawFd,
    process::{Child, Command, Stdio},
    time::Duration,
};
const PATH: &str = "/org/mpris/MediaPlayer2";
const IFACE: &str = "org.mpris.MediaPlayer2.Player";
const TIMEOUT: Duration = Duration::from_millis(240);
#[derive(Default)]
pub(super) struct Player(Option<Connection>);
impl Player {
    pub(super) fn read(&mut self) -> Option<Track> {
        if self.0.is_none() {
            self.0 = Connection::new_session().ok();
        }
        let bus = self.0.as_ref()?;
        let (names,): (Vec<String>,) = bus
            .with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", TIMEOUT)
            .method_call("org.freedesktop.DBus", "ListNames", ())
            .ok()?;
        let mut paused = None;
        for name in names
            .into_iter()
            .filter(|s| s.starts_with("org.mpris.MediaPlayer2."))
        {
            let p = bus.with_proxy(name.as_str(), PATH, TIMEOUT);
            let Ok(status) = p.get::<String>(IFACE, "PlaybackStatus") else {
                continue;
            };
            let playing = status == "Playing";
            if !playing && (status != "Paused" || paused.is_some()) {
                continue;
            }
            let Ok(meta) = p.get::<PropMap>(IFACE, "Metadata") else {
                continue;
            };
            let title = meta
                .get("xesam:title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned();
            if title.is_empty() {
                continue;
            }
            let artist = meta
                .get("xesam:artist")
                .and_then(|v| v.0.as_iter()?.next()?.as_str())
                .unwrap_or("")
                .to_owned();
            let duration = meta
                .get("mpris:length")
                .and_then(|v| v.as_i64())
                .unwrap_or_default()
                .max(0) as u64
                / 1000;
            let position = p
                .get::<i64>(IFACE, "Position")
                .ok()
                .map(|n| n.max(0) as u64 / 1000);
            let track = Track {
                art_url: meta
                    .get("mpris:artUrl")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                seekable: p.get::<bool>(IFACE, "CanSeek").unwrap_or(false),
                source: name,
                title,
                artist,
                playing,
                position,
                duration,
            };
            if playing {
                return Some(track);
            }
            paused = Some(track);
        }
        paused
    }
    pub(super) fn control(&self, source: &str, action: Action) {
        if let Some(bus) = &self.0 {
            let method = match action {
                Action::Previous => "Previous",
                Action::Toggle => "PlayPause",
                Action::Next => "Next",
                Action::Volume(_) => return,
                Action::Seek(ms) => {
                    let proxy = bus.with_proxy(source, PATH, TIMEOUT);
                    if let Ok(meta) = proxy.get::<PropMap>(IFACE, "Metadata") {
                        if let Some(id) = meta
                            .get("mpris:trackid")
                            .and_then(|v| v.as_str())
                            .and_then(|id| dbus::Path::new(id).ok())
                        {
                            let _: Result<(), _> = proxy.method_call(
                                IFACE,
                                "SetPosition",
                                (id, (ms as i64).saturating_mul(1000)),
                            );
                        }
                    }
                    return;
                }
            };
            let _: Result<(), _> =
                bus.with_proxy(source, PATH, TIMEOUT)
                    .method_call(IFACE, method, ());
        }
    }
}
// Read only the output monitor. Never fall back to the default input (microphone).
pub(super) struct Meter(Child);
impl Meter {
    pub(super) fn open() -> Option<Self> {
        let child = Command::new("parec")
            .args([
                "--device=@DEFAULT_MONITOR@",
                "--raw",
                "--format=s16le",
                "--channels=1",
                "--rate=8000",
                "--latency-msec=40",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let meter = Self(child);
        let fd = meter.0.stdout.as_ref()?.as_raw_fd();
        // SAFETY: fd belongs to this still-live child pipe.
        if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return None;
        }
        Some(meter)
    }
    pub(super) fn peak(&mut self) -> Option<f32> {
        let mut buf = [0; 8192];
        let mut peak = 0u16;
        match self.0.stdout.as_mut()?.read(&mut buf) {
            Ok(0) => return None,
            Ok(n) => {
                for s in buf[..n].chunks_exact(2) {
                    peak = peak.max(i16::from_le_bytes([s[0], s[1]]).unsigned_abs());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
        Some(peak as f32 / 32768.)
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Player {
    pub(super) fn art(&self, t: &Track) -> Option<Vec<u8>> {
        let uri = url::Url::parse(&t.art_url).ok()?;
        if uri.scheme() != "file" {
            return None;
        }
        super::read_art(&uri.to_file_path().ok()?)
    }
}
pub(super) fn volume(step: i8) -> Option<u8> {
    let out = Command::new("pactl")
        .env("LC_ALL", "C")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    // Scale channels together rather than flattening the user's stereo balance.
    let channels: Vec<u8> = String::from_utf8(out.stdout)
        .ok()?
        .split_whitespace()
        .filter_map(|s| s.strip_suffix('%')?.parse().ok())
        .collect();
    let value = *channels.iter().max()?;
    let next = super::adjust(value, step);
    let gains = channels.iter().map(|&v| {
        let gain = if value == 0 {
            next
        } else {
            ((v as u16 * next as u16 + value as u16 / 2) / value as u16) as u8
        };
        format!("{gain}%")
    });
    Command::new("pactl")
        .args(["set-sink-volume", "@DEFAULT_SINK@"])
        .args(gains)
        .status()
        .ok()?
        .success()
        .then_some(next)
}
