use crate::discovery::HardwareTopology;
#[cfg(target_os = "linux")]
use crate::sensors::read_millideg_c;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::Path;

#[derive(Debug, Clone, Copy, Default)]
struct CpuTimes {
    total: u64,
    idle: u64,
}

impl CpuTimes {
    fn usage_since(self, prev: CpuTimes) -> f64 {
        let dt = self.total.saturating_sub(prev.total);
        let di = self.idle.saturating_sub(prev.idle);
        if dt == 0 {
            return 0.0;
        }
        let busy = dt.saturating_sub(di);
        ((busy as f64 / dt as f64) * 100.0).clamp(0.0, 100.0)
    }
}

/// Helper for Windows `GetSystemTimes`: `kernel` already includes `idle`.
#[allow(dead_code)]
pub fn win_cpu_times_from_parts(idle: u64, kernel: u64, user: u64) -> (u64, u64) {
    (kernel.saturating_add(user), idle)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuReading {
    pub usage_pct: f64,
    pub freq_ghz: f64,
    pub temp_c: Option<f64>,
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    pub per_core_pct: Vec<f64>,
}

#[derive(Default)]
pub struct CpuSensor {
    prev_total: Option<CpuTimes>,
    #[cfg(target_os = "linux")]
    prev_cores: Vec<CpuTimes>,
}

impl CpuSensor {
    #[cfg(target_os = "linux")]
    pub fn read(
        &mut self,
        topo: &HardwareTopology,
        want_freq: bool,
        want_temp: bool,
        want_load: bool,
        want_cores: bool,
    ) -> CpuReading {
        let mut out = CpuReading::default();

        if let Ok(stat) = fs::read_to_string("/proc/stat") {
            let (total, cores) = parse_proc_stat(&stat, want_cores);
            if let Some(cur) = total {
                if let Some(prev) = self.prev_total {
                    out.usage_pct = cur.usage_since(prev);
                }
                self.prev_total = Some(cur);
            }
            if want_cores {
                if self.prev_cores.len() == cores.len() {
                    out.per_core_pct = cores
                        .iter()
                        .zip(self.prev_cores.iter())
                        .map(|(c, p)| c.usage_since(*p))
                        .collect();
                } else {
                    out.per_core_pct = vec![0.0; cores.len()];
                }
                self.prev_cores = cores;
            }
        }

        if want_freq {
            out.freq_ghz = read_avg_freq_ghz(topo.cpu_core_count);
        }

        if want_temp {
            out.temp_c = topo
                .cpu_temp
                .as_ref()
                .and_then(|s| read_millideg_c(&s.path));
        }

        if want_load {
            if let Ok(raw) = fs::read_to_string("/proc/loadavg") {
                let (l1, l5, l15) = parse_loadavg(&raw);
                out.load1 = l1;
                out.load5 = l5;
                out.load15 = l15;
            }
        }

        out
    }

    #[cfg(target_os = "windows")]
    pub fn read(
        &mut self,
        topo: &HardwareTopology,
        want_freq: bool,
        _want_temp: bool,
        _want_load: bool,
        _want_cores: bool,
    ) -> CpuReading {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;

        let filetime_to_u64 = |ft: FILETIME| -> u64 {
            ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
        };

        let mut out = CpuReading::default();

        unsafe {
            let mut idle_ft: FILETIME = std::mem::zeroed();
            let mut kernel_ft: FILETIME = std::mem::zeroed();
            let mut user_ft: FILETIME = std::mem::zeroed();
            if GetSystemTimes(&mut idle_ft, &mut kernel_ft, &mut user_ft) != 0 {
                let (total, idle) = win_cpu_times_from_parts(
                    filetime_to_u64(idle_ft),
                    filetime_to_u64(kernel_ft),
                    filetime_to_u64(user_ft),
                );
                let cur = CpuTimes { total, idle };
                if let Some(prev) = self.prev_total {
                    out.usage_pct = cur.usage_since(prev);
                }
                self.prev_total = Some(cur);
            }
        }

        if want_freq {
            out.freq_ghz = read_win_avg_freq_ghz(topo.cpu_core_count);
        }

        out
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    pub fn read(
        &mut self,
        _topo: &HardwareTopology,
        _want_freq: bool,
        _want_temp: bool,
        _want_load: bool,
        _want_cores: bool,
    ) -> CpuReading {
        CpuReading::default()
    }
}

#[cfg(target_os = "windows")]
fn read_win_avg_freq_ghz(core_count: usize) -> f64 {
    use windows_sys::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct ProcessorPowerInfo {
        number: u32,
        max_mhz: u32,
        current_mhz: u32,
        mhz_limit: u32,
        max_idle_state: u32,
        current_idle_state: u32,
    }

    let n = core_count.max(1);
    let mut infos = vec![ProcessorPowerInfo::default(); n];
    let byte_len = (infos.len() * std::mem::size_of::<ProcessorPowerInfo>()) as u32;
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            std::ptr::null(),
            0,
            infos.as_mut_ptr() as *mut _,
            byte_len,
        )
    };
    if status != 0 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut count = 0u32;
    for info in &infos {
        if info.current_mhz > 0 {
            sum += info.current_mhz as f64;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum / count as f64) / 1000.0
    }
}

fn parse_times_line(line: &str) -> Option<CpuTimes> {
    let mut parts = line.split_whitespace();
    let _label = parts.next()?;
    let nums: Vec<u64> = parts.take(8).filter_map(|p| p.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let total: u64 = nums.iter().sum();
    let iowait = nums.get(4).copied().unwrap_or(0);
    let idle = nums[3].saturating_add(iowait);
    Some(CpuTimes { total, idle })
}

#[allow(dead_code)]
fn parse_proc_stat(content: &str, include_cores: bool) -> (Option<CpuTimes>, Vec<CpuTimes>) {
    let mut total = None;
    let mut cores = Vec::new();
    for line in content.lines() {
        if line.starts_with("cpu ") {
            total = parse_times_line(line);
        } else if include_cores && line.starts_with("cpu") {
            let rest = &line[3..];
            if let Some(first_ws) = rest.find(' ') {
                if first_ws > 0 && rest[..first_ws].chars().all(|c| c.is_ascii_digit()) {
                    if let Some(t) = parse_times_line(line) {
                        cores.push(t);
                    }
                }
            }
        } else if total.is_some() && !include_cores {
            break;
        }
    }
    (total, cores)
}

#[allow(dead_code)]
fn parse_loadavg(content: &str) -> (f64, f64, f64) {
    let mut it = content.split_whitespace();
    let l1 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    (l1, l5, l15)
}

#[cfg(target_os = "linux")]
fn read_avg_freq_ghz(core_count: usize) -> f64 {
    let max_cores = if core_count == 0 { 64 } else { core_count };
    let mut sum_khz = 0.0f64;
    let mut count = 0u32;
    for i in 0..max_cores {
        let p = format!("/sys/devices/system/cpu/cpu{}/cpufreq/scaling_cur_freq", i);
        if let Ok(raw) = fs::read_to_string(Path::new(&p)) {
            if let Ok(khz) = raw.trim().parse::<f64>() {
                sum_khz += khz;
                count += 1;
            }
        } else if i > 0 && core_count == 0 {
            break;
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum_khz / count as f64) / 1_000_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_proc_stat_delta() {
        let s1 = "cpu  100 0 50 850 0 0 0 0 0 0\ncpu0 50 0 25 425 0 0 0 0 0 0\ncpu1 50 0 25 425 0 0 0 0 0 0\n";
        let s2 = "cpu  200 0 100 1050 0 0 0 0 0 0\ncpu0 150 0 25 425 0 0 0 0 0 0\ncpu1 50 0 75 625 0 0 0 0 0 0\n";
        let (t1, c1) = parse_proc_stat(s1, true);
        let (t2, c2) = parse_proc_stat(s2, true);
        let pct = t2.unwrap().usage_since(t1.unwrap());
        // busy delta = (100+50) = 150, total delta = 350 -> 42.857%
        assert!((pct - 42.857).abs() < 0.05);
        assert_eq!(c1.len(), 2);
        assert!((c2[0].usage_since(c1[0]) - 100.0).abs() < 0.01);
        assert!((c2[1].usage_since(c1[1]) - 20.0).abs() < 0.01);
    }

    #[test]
    fn test_win_cpu_delta_kernel_includes_idle() {
        // Prev: idle=100, kernel=200 (100 busy + 100 idle), user=0 -> total=200, idle=100
        let (t1, i1) = win_cpu_times_from_parts(100, 200, 0);
        // Cur:  idle=150, kernel=300 (+100 kernel, +50 idle), user=50 (+50 user) -> total=350, idle=150
        let (t2, i2) = win_cpu_times_from_parts(150, 300, 50);
        // dt = 150, di = 50, busy = 100 -> 66.667%
        let pct = CpuTimes {
            total: t2,
            idle: i2,
        }
        .usage_since(CpuTimes {
            total: t1,
            idle: i1,
        });
        assert!((pct - 66.667).abs() < 0.05);
    }

    #[test]
    fn test_parse_loadavg() {
        let (l1, l5, l15) = parse_loadavg("1.23 0.45 0.67 2/412 12345\n");
        assert!((l1 - 1.23).abs() < 0.001);
        assert!((l5 - 0.45).abs() < 0.001);
        assert!((l15 - 0.67).abs() < 0.001);
    }
}
