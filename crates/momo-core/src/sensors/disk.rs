use crate::discovery::HardwareTopology;
use crate::sensors::read_millideg_c;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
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
    prev_read_sectors: u64,
    prev_write_sectors: u64,
    prev_time: Option<Instant>,
}

pub fn parse_diskstats(content: &str, disk_names: &HashSet<&str>) -> (u64, u64) {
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

impl DiskSensor {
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
