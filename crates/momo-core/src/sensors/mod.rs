pub mod battery;
pub mod cpu;
pub mod disk;
pub mod fan;
pub mod gpu;
pub mod memory;
pub mod network;
pub(crate) mod nvml;
pub mod temp;
pub mod uptime;
#[cfg(target_os = "windows")]
pub(crate) mod win_pdh;

use std::fs;
use std::path::Path;

#[allow(dead_code)]
pub(crate) fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
}

#[allow(dead_code)]
pub(crate) fn read_i64(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse::<i64>().ok()
}

#[allow(dead_code)]
pub(crate) fn read_string(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// Reads a millidegree Celsius sysfs file and returns °C if sane (-20..=150).
#[allow(dead_code)]
pub(crate) fn read_millideg_c(path: &Path) -> Option<f64> {
    let raw = read_i64(path)?;
    let c = raw as f64 / 1000.0;
    if (-20.0..=150.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}
