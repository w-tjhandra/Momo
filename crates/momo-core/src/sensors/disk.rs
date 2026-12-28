use crate::discovery::HardwareTopology;
#[cfg(target_os = "linux")]
use crate::sensors::read_millideg_c;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::collections::HashSet;
#[cfg(target_os = "linux")]
use std::ffi::CString;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedDiskTemp {
    pub label: String,
    pub temp_c: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskReading {
    pub read_bps: f64,
    pub write_bps: f64,
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub usage_pct: f64,
    pub primary_temp_c: Option<f64>,
    pub temps: Vec<NamedDiskTemp>,
}

#[derive(Default)]
pub struct DiskSensor {
    #[cfg(target_os = "linux")]
    prev_read_sectors: u64,
    #[cfg(target_os = "linux")]
    prev_write_sectors: u64,
    #[cfg(target_os = "linux")]
    prev_time: Option<Instant>,
    #[cfg(target_os = "windows")]
    pdh_disk: Option<WinDiskPdh>,
    #[cfg(target_os = "windows")]
    pdh_attempted: bool,
}

#[cfg(target_os = "windows")]
struct WinDiskPdh {
    query: crate::sensors::win_pdh::PdhQuery,
    read_counter: Option<crate::sensors::win_pdh::PdhCounterHandle>,
    write_counter: Option<crate::sensors::win_pdh::PdhCounterHandle>,
}

#[cfg(target_os = "windows")]
impl WinDiskPdh {
    fn try_new() -> Option<Self> {
        let query = crate::sensors::win_pdh::PdhQuery::new()?;
        let read_counter = query.add_english_counter(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
        let write_counter =
            query.add_english_counter(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec");
        if read_counter.is_none() && write_counter.is_none() {
            return None;
        }
        Some(Self {
            query,
            read_counter,
            write_counter,
        })
    }

    fn read_rates(&mut self) -> (f64, f64) {
        if !self.query.collect() {
            return (0.0, 0.0);
        }
        let r = self
            .read_counter
            .and_then(|c| self.query.read_double(c))
            .unwrap_or(0.0);
        let w = self
            .write_counter
            .and_then(|c| self.query.read_double(c))
            .unwrap_or(0.0);
        (r.max(0.0), w.max(0.0))
    }
}

#[cfg(any(target_os = "linux", test))]
pub fn parse_diskstats(content: &str, disk_names: &std::collections::HashSet<&str>) -> (u64, u64) {
    let mut read_sectors = 0u64;
    let mut write_sectors = 0u64;

    for line in content.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let dev = cols[2];
        if !disk_names.contains(dev) {
            continue;
        }
        read_sectors = read_sectors.saturating_add(cols[5].parse::<u64>().unwrap_or(0));
        write_sectors = write_sectors.saturating_add(cols[9].parse::<u64>().unwrap_or(0));
    }

    (read_sectors, write_sectors)
}

#[cfg(target_os = "linux")]
fn read_statvfs_bytes(path: &str) -> Option<(u64, u64)> {
    let c_path = CString::new(path).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let frsize = stat.f_frsize as u64;
    let total = (stat.f_blocks as u64).saturating_mul(frsize);
    let avail = (stat.f_bavail as u64).saturating_mul(frsize);
    let used = total.saturating_sub(avail);
    Some((used, total))
}

#[cfg(target_os = "windows")]
fn read_win_disk_space() -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let drive = std::env::var("SystemDrive")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| format!("{}\\", s.trim_end_matches('\\')))
        .unwrap_or_else(|| "C:\\".into());
    let wide: Vec<u16> = drive.encode_utf16().chain(std::iter::once(0)).collect();

    let mut free_avail: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok == 0 || total_bytes == 0 {
        return None;
    }
    let used = total_bytes.saturating_sub(total_free);
    Some((used, total_bytes))
}

impl DiskSensor {
    #[cfg(target_os = "linux")]
    pub fn read(
        &mut self,
        topo: &HardwareTopology,
        want_io: bool,
        want_space: bool,
        want_temp: bool,
    ) -> DiskReading {
        let mut out = DiskReading::default();

        if want_io && !topo.disk_names.is_empty() {
            let now = Instant::now();
            if let Ok(raw) = fs::read_to_string("/proc/diskstats") {
                let set: HashSet<&str> = topo.disk_names.iter().map(|s| s.as_str()).collect();
                let (r_sec, w_sec) = parse_diskstats(&raw, &set);
                if let Some(prev_t) = self.prev_time {
                    let dt = now.duration_since(prev_t).as_secs_f64();
                    if dt > 0.05 {
                        out.read_bps =
                            r_sec.saturating_sub(self.prev_read_sectors).saturating_mul(512) as f64
                                / dt;
                        out.write_bps =
                            w_sec.saturating_sub(self.prev_write_sectors).saturating_mul(512)
                                as f64
                                / dt;
                    }
                }
                self.prev_read_sectors = r_sec;
                self.prev_write_sectors = w_sec;
                self.prev_time = Some(now);
            }
        }

        if want_space {
            if let Some((used, total)) = read_statvfs_bytes("/") {
                out.used_bytes = used;
                out.total_bytes = total;
                out.usage_pct = if total > 0 {
                    (used as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
            }
        }

        if want_temp {
            let mut max_temp: Option<f64> = None;
            for src in &topo.disk_temps {
                if let Some(c) = read_millideg_c(&src.path) {
                    max_temp = Some(max_temp.map_or(c, |m| m.max(c)));
                    out.temps.push(NamedDiskTemp {
                        label: src.label.clone(),
                        temp_c: c,
                    });
                }
            }
            out.primary_temp_c = max_temp;
        }

        out
    }

    #[cfg(target_os = "windows")]
    pub fn read(
        &mut self,
        _topo: &HardwareTopology,
        want_io: bool,
        want_space: bool,
        _want_temp: bool,
    ) -> DiskReading {
        let mut out = DiskReading::default();

        if want_io {
            if !self.pdh_attempted {
                self.pdh_attempted = true;
                self.pdh_disk = WinDiskPdh::try_new();
            }
            if let Some(pdh) = &mut self.pdh_disk {
                let (r, w) = pdh.read_rates();
                out.read_bps = r;
                out.write_bps = w;
            }
        }

        if want_space {
            if let Some((used, total)) = read_win_disk_space() {
                out.used_bytes = used;
                out.total_bytes = total;
                out.usage_pct = if total > 0 {
                    (used as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
            }
        }

        out
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    pub fn read(
        &mut self,
        _topo: &HardwareTopology,
        _want_io: bool,
        _want_space: bool,
        _want_temp: bool,
    ) -> DiskReading {
        DiskReading::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_parse_diskstats() {
        let sample = "\
 259       0 nvme0n1 100 0 2000 50 200 0 4000 80 0 100 130
 259       1 nvme0n1p1 50 0 1000 25 100 0 2000 40 0 50 65
";
        let mut set = HashSet::new();
        set.insert("nvme0n1");
        let (r, w) = parse_diskstats(sample, &set);
        assert_eq!(r, 2000);
        assert_eq!(w, 4000);
    }
}
