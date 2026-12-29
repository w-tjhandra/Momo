use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::ffi::CStr;
#[cfg(target_os = "linux")]
use std::fs;
use std::time::Instant;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkReading {
    pub down_bps: f64,
    pub up_bps: f64,
    pub session_down_bytes: u64,
    pub session_up_bytes: u64,
    pub wifi_signal_pct: Option<f64>,
    pub local_ip: Option<String>,
    pub active_iface: Option<String>,
}

#[derive(Default)]
pub struct NetworkSensor {
    prev_rx: u64,
    prev_tx: u64,
    base_rx: Option<u64>,
    base_tx: Option<u64>,
    prev_time: Option<Instant>,
}

pub fn is_virtual_iface(name: &str) -> bool {
    name == "lo"
        || name.starts_with("docker")
        || name.starts_with("veth")
        || name.starts_with("br-")
        || name.starts_with("virbr")
        || name.starts_with("tailscale")
        || name.starts_with("wg")
        || name.starts_with("tun")
        || name.starts_with("tap")
}

pub fn parse_proc_net_dev(content: &str) -> (u64, u64, Option<String>) {
    let mut total_rx = 0u64;
    let mut total_tx = 0u64;
    let mut best_iface: Option<(u64, String)> = None;

    for line in content.lines().skip(2) {
        let Some((iface_part, data_part)) = line.split_once(':') else {
            continue;
        };
        let iface = iface_part.trim();
        if is_virtual_iface(iface) {
            continue;
        }
        let cols: Vec<&str> = data_part.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let rx = cols[0].parse::<u64>().unwrap_or(0);
        let tx = cols[8].parse::<u64>().unwrap_or(0);
        total_rx = total_rx.saturating_add(rx);
        total_tx = total_tx.saturating_add(tx);
        let sum = rx.saturating_add(tx);
        if best_iface
            .as_ref()
            .map(|(best, _)| sum > *best)
            .unwrap_or(true)
        {
            best_iface = Some((sum, iface.to_string()));
        }
    }

    (total_rx, total_tx, best_iface.map(|(_, n)| n))
}

impl NetworkSensor {
    pub(crate) fn invalidate_rate(&mut self) {
        self.prev_time = None;
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn observe(
        &mut self,
        now: Instant,
        sample: Option<(u64, u64, Option<String>)>,
    ) -> NetworkReading {
        let mut out = NetworkReading::default();
        if let Some((rx, tx, Some(iface))) = sample {
            out.active_iface = Some(iface);
            self.update_counters(now, rx, tx, &mut out);
        } else {
            self.invalidate_rate();
        }
        out
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn update_counters(&mut self, now: Instant, rx: u64, tx: u64, out: &mut NetworkReading) {
        let base_rx = *self.base_rx.get_or_insert(rx);
        let base_tx = *self.base_tx.get_or_insert(tx);
        out.session_down_bytes = rx.saturating_sub(base_rx);
        out.session_up_bytes = tx.saturating_sub(base_tx);

        if let Some(prev_t) = self.prev_time {
            let dt = now.duration_since(prev_t).as_secs_f64();
            if dt > 0.05 {
                out.down_bps = rx.saturating_sub(self.prev_rx) as f64 / dt;
                out.up_bps = tx.saturating_sub(self.prev_tx) as f64 / dt;
            }
        }
        self.prev_rx = rx;
        self.prev_tx = tx;
        self.prev_time = Some(now);
    }

    #[cfg(target_os = "linux")]
    pub fn read(&mut self, want_signal: bool, want_ip: bool) -> NetworkReading {
        let now = Instant::now();
        let sample = fs::read_to_string("/proc/net/dev")
            .ok()
            .map(|content| parse_proc_net_dev(&content));
        let mut out = self.observe(now, sample);

        if want_signal {
            out.wifi_signal_pct = read_wifi_signal_pct();
        }

        if want_ip {
            let ips = read_ipv4_map();
            if let Some(ref iface) = out.active_iface {
                out.local_ip = ips.get(iface).cloned();
            }
            if out.local_ip.is_none() {
                out.local_ip = ips.values().next().cloned();
            }
        }

        out
    }

    #[cfg(target_os = "windows")]
    pub fn read(&mut self, _want_signal: bool, want_ip: bool) -> NetworkReading {
        let now = Instant::now();
        let mut out = self.observe(now, read_win_if_totals());

        if want_ip {
            out.local_ip = read_win_ipv4();
        }

        out
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    pub fn read(&mut self, _want_signal: bool, _want_ip: bool) -> NetworkReading {
        let _ = (&self.prev_rx, &self.prev_tx, &self.base_rx, &self.base_tx, &self.prev_time);
        NetworkReading::default()
    }
}

#[cfg(target_os = "windows")]
fn read_win_if_totals() -> Option<(u64, u64, Option<String>)> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_TABLE2,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr) != 0 || table_ptr.is_null() {
            return None;
        }

        let count = (*table_ptr).NumEntries as usize;
        let first_row = (*table_ptr).Table.as_ptr();
        let rows = std::slice::from_raw_parts(first_row, count);

        let mut total_rx = 0u64;
        let mut total_tx = 0u64;
        let mut best: Option<(u64, String)> = None;

        for row in rows {
            // Skip non-operational, loopback (24), tunnel (131), and non-physical adapters.
            if row.OperStatus != IfOperStatusUp
                || row.Type == 24
                || row.Type == 131
                || row.PhysicalAddressLength == 0
            {
                continue;
            }
            let rx = row.InOctets;
            let tx = row.OutOctets;
            total_rx = total_rx.saturating_add(rx);
            total_tx = total_tx.saturating_add(tx);
            let sum = rx.saturating_add(tx);
            if best.as_ref().map(|(b, _)| sum > *b).unwrap_or(true) {
                let end = row
                    .Alias
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(row.Alias.len());
                let name = String::from_utf16_lossy(&row.Alias[..end]);
                best = Some((sum, name));
            }
        }

        FreeMibTable(table_ptr as *const _);
        Some((total_rx, total_tx, best.map(|(_, n)| n)))
    }
}

#[cfg(target_os = "windows")]
fn read_win_ipv4() -> Option<String> {
    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut buf_len: u32 = 16 * 1024;
    let mut buf = vec![0u8; buf_len as usize];

    unsafe {
        let mut rc = GetAdaptersAddresses(
            AF_INET as u32,
            flags,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
            &mut buf_len,
        );
        if rc == ERROR_BUFFER_OVERFLOW {
            buf.resize(buf_len as usize, 0);
            rc = GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut buf_len,
            );
        }
        if rc != NO_ERROR {
            return None;
        }

        let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !cur.is_null() {
            let adapter = &*cur;
            // Skip loopback (24) and tunnel (131)
            if adapter.IfType != 24 && adapter.IfType != 131 {
                let mut u = adapter.FirstUnicastAddress;
                while !u.is_null() {
                    let addr = (*u).Address.lpSockaddr;
                    if !addr.is_null() && (*addr).sa_family == AF_INET {
                        let sin = &*(addr as *const SOCKADDR_IN);
                        let bytes = sin.sin_addr.S_un.S_addr.to_ne_bytes();
                        let ip = std::net::Ipv4Addr::from(bytes);
                        if !ip.is_loopback() && !ip.is_unspecified() {
                            return Some(ip.to_string());
                        }
                    }
                    u = (*u).Next;
                }
            }
            cur = adapter.Next;
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn read_wifi_signal_pct() -> Option<f64> {
    let raw = fs::read_to_string("/proc/net/wireless").ok()?;
    for line in raw.lines().skip(2) {
        let Some((_iface, rest)) = line.split_once(':') else {
            continue;
        };
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() < 3 {
            continue;
        }
        // Column 1 is link quality (usually out of 70), column 2 is dBm level
        if let Ok(qual) = cols[1].trim_end_matches('.').parse::<f64>() {
            if qual > 0.0 && qual <= 70.0 {
                return Some(((qual / 70.0) * 100.0).clamp(0.0, 100.0));
            }
        }
        if let Ok(dbm) = cols[2].trim_end_matches('.').parse::<f64>() {
            if dbm < 0.0 {
                let pct = (2.0 * (dbm + 100.0)).clamp(0.0, 100.0);
                return Some(pct);
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn read_ipv4_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 {
            return map;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                if !is_virtual_iface(&name)
                    && (*ifa.ifa_addr).sa_family as i32 == libc::AF_INET
                {
                    let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                    map.insert(name, ip.to_string());
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase9_resume_rebases_rates_but_keeps_session_bytes() {
        use std::time::Duration;
        let mut sensor = NetworkSensor::default();
        let start = Instant::now();
        let sample = |rx, tx| Some((rx, tx, Some("eth0".into())));
        sensor.observe(start, sample(100, 200));
        sensor.observe(start, Some((0, 0, None)));
        let out = sensor.observe(start + Duration::from_secs(1), sample(1100, 2200));
        assert_eq!((out.down_bps, out.up_bps), (0., 0.));
        assert_eq!((out.session_down_bytes, out.session_up_bytes), (1000, 2000));
        let out = sensor.observe(start + Duration::from_secs(3), sample(1300, 2300));
        assert_eq!((out.down_bps, out.up_bps), (100., 50.));
    }

    #[test]
    fn test_parse_proc_net_dev() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo:  100000 100 0 0 0 0 0 0 100000 100 0 0 0 0 0 0
docker0:  50000 50 0 0 0 0 0 0 50000 50 0 0 0 0 0 0
 wlan0:  200000 200 0 0 0 0 0 0 100000 150 0 0 0 0 0 0
";
        let (rx, tx, active) = parse_proc_net_dev(sample);
        assert_eq!(rx, 200000);
        assert_eq!(tx, 100000);
        assert_eq!(active.as_deref(), Some("wlan0"));
    }
}
