use crate::discovery::HardwareTopology;
use crate::sensors::read_millideg_c;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryReading {
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_free_bytes: u64,
    pub ram_pct: f64,
    pub ram_temp_c: Option<f64>,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_free_bytes: u64,
    pub swap_pct: f64,
}

pub fn read_memory(topo: &HardwareTopology, want_ram_temp: bool) -> MemoryReading {
    let mut out = if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        parse_meminfo(&content)
    } else {
        MemoryReading::default()
    };

    if want_ram_temp {
        out.ram_temp_c = topo
            .ram_temp
            .as_ref()
            .and_then(|s| read_millideg_c(&s.path));
    }

    out
}

pub fn parse_meminfo(content: &str) -> MemoryReading {
    let mut mem_total_kb = 0u64;
    let mut mem_available_kb = 0u64;
    let mut mem_free_kb = 0u64;
    let mut buffers_kb = 0u64;
    let mut cached_kb = 0u64;
    let mut has_available = false;
    let mut swap_total_kb = 0u64;
    let mut swap_free_kb = 0u64;

    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let val = rest
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        match key {
            "MemTotal" => mem_total_kb = val,
            "MemAvailable" => {
                mem_available_kb = val;
                has_available = true;
            }
            "MemFree" => mem_free_kb = val,
            "Buffers" => buffers_kb = val,
            "Cached" => cached_kb = val,
            "SwapTotal" => swap_total_kb = val,
            "SwapFree" => swap_free_kb = val,
            _ => {}
        }
    }

    let avail_kb = if has_available {
        mem_available_kb
    } else {
        mem_free_kb.saturating_add(buffers_kb).saturating_add(cached_kb)
    };
    let used_kb = mem_total_kb.saturating_sub(avail_kb);
    let ram_pct = if mem_total_kb > 0 {
        (used_kb as f64 / mem_total_kb as f64) * 100.0
    } else {
        0.0
    };

    let swap_used_kb = swap_total_kb.saturating_sub(swap_free_kb);
    let swap_pct = if swap_total_kb > 0 {
        (swap_used_kb as f64 / swap_total_kb as f64) * 100.0
    } else {
        0.0
    };

    MemoryReading {
        ram_total_bytes: mem_total_kb.saturating_mul(1024),
        ram_used_bytes: used_kb.saturating_mul(1024),
        ram_free_bytes: avail_kb.saturating_mul(1024),
        ram_pct,
        ram_temp_c: None,
        swap_total_bytes: swap_total_kb.saturating_mul(1024),
        swap_used_bytes: swap_used_kb.saturating_mul(1024),
        swap_free_bytes: swap_free_kb.saturating_mul(1024),
        swap_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_meminfo() {
        let sample = "\
MemTotal:       16384000 kB
MemFree:         2000000 kB
MemAvailable:    8192000 kB
SwapTotal:       4096000 kB
SwapFree:        3072000 kB
";
        let r = parse_meminfo(sample);
        assert!((r.ram_pct - 50.0).abs() < 0.01);
        assert!((r.swap_pct - 25.0).abs() < 0.01);
        assert_eq!(r.ram_used_bytes, 8192000 * 1024);
        assert_eq!(r.swap_used_bytes, 1024000 * 1024);
    }
}
