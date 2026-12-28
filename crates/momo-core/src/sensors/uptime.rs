use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::fs;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UptimeReading {
    pub seconds: u64,
    pub formatted: String,
}

pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let mins = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

#[cfg(target_os = "linux")]
pub fn read_uptime() -> UptimeReading {
    let seconds = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64;

    UptimeReading {
        seconds,
        formatted: format_uptime(seconds),
    }
}

#[cfg(target_os = "windows")]
pub fn read_uptime() -> UptimeReading {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    let seconds = unsafe { GetTickCount64() } / 1000;
    UptimeReading {
        seconds,
        formatted: format_uptime(seconds),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_uptime() -> UptimeReading {
    UptimeReading {
        seconds: 0,
        formatted: format_uptime(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(300), "5m");
        assert_eq!(format_uptime(3660), "1h 1m");
        assert_eq!(format_uptime(90061), "1d 1h 1m");
    }
}
