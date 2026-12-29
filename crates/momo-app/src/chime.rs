/// Start a best-effort timer alarm without blocking the UI.
pub fn ring() {
    #[cfg(any(target_os = "linux", windows))]
    let _ = std::thread::Builder::new()
        .name("momo-chime".into())
        .spawn(play);
}

#[cfg(any(target_os = "linux", windows, test))]
const FREQUENCY: u32 = 960;
#[cfg(any(target_os = "linux", windows, test))]
const BEEP_MS: u32 = 110;
#[cfg(any(target_os = "linux", windows, test))]
const GAP_MS: u32 = 80;

#[cfg(windows)]
fn play() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn Beep(frequency: u32, duration: u32) -> i32;
    }
    // SAFETY: Beep takes only scalar arguments; 960 Hz is in its supported range.
    let beep = || unsafe { Beep(FREQUENCY, BEEP_MS) };
    beep();
    std::thread::sleep(std::time::Duration::from_millis(GAP_MS.into()));
    beep();
}

#[cfg(target_os = "linux")]
fn play() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let wav = wave();
    for (player, args) in [("paplay", &[][..]), ("pw-play", &["-"]), ("aplay", &["-q"])] {
        let Ok(mut child) = Command::new(player)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        // Close stdin before waiting, and reap the child even on a broken pipe.
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut pipe| pipe.write_all(&wav).is_ok());
        if child.wait().is_ok_and(|status| status.success()) && sent {
            return;
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn wave() -> Vec<u8> {
    const RATE: u32 = 16_000;
    const PULSE: u32 = RATE * BEEP_MS / 1000;
    const GAP: u32 = RATE * GAP_MS / 1000;
    const FADE: u32 = RATE * 5 / 1000;
    const BYTES: u32 = (2 * PULSE + GAP) * 2;

    // Mono, 16-bit little-endian PCM.
    let mut wav = Vec::with_capacity(44 + BYTES as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + BYTES).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend(BYTES.to_le_bytes());

    let step = std::f32::consts::TAU * FREQUENCY as f32 / RATE as f32;
    let start = wav.len();
    for i in 0..PULSE {
        let gain = i.min(PULSE - 1 - i).min(FADE) as f32 / FADE as f32;
        let sample = (9000.0 * gain * (step * i as f32).sin()) as i16;
        wav.extend(sample.to_le_bytes());
    }
    let end = wav.len();
    wav.resize(end + 2 * GAP as usize, 0);
    wav.extend_from_within(start..end);
    wav
}

#[test]
fn wav_contains_two_faded_pulses_with_a_silent_gap() {
    let wav = wave();
    assert_eq!(wav.len(), 44 + 4800 * 2);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[4..8], &9636u32.to_le_bytes());
    assert_eq!(&wav[8..24], b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    assert_eq!(&wav[24..28], &16000u32.to_le_bytes());
    assert_eq!(&wav[28..32], &32000u32.to_le_bytes());
    assert_eq!(&wav[32..40], b"\x02\0\x10\0data");
    assert_eq!(&wav[40..44], &9600u32.to_le_bytes());
    let samples: Vec<_> = wav[44..]
        .chunks_exact(2)
        .map(|s| i16::from_le_bytes([s[0], s[1]]))
        .collect();
    assert!(samples[1760..3040].iter().all(|&s| s == 0));
    for pulse in [&samples[..1760], &samples[3040..]] {
        assert_eq!((pulse[0], pulse[1759]), (0, 0));
        assert!(pulse.iter().all(|s| s.unsigned_abs() <= 10000));
        assert!(pulse.iter().filter(|s| s.unsigned_abs() > 4000).count() > 900);
    }
}
