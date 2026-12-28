use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempSensorSource {
    pub id: String,
    pub label: String,
    pub hwmon_name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuDeviceInfo {
    pub id: String,
    pub card_name: String,
    pub vendor: GpuVendor,
    pub default_label: String,
    pub pci_slot: Option<String>,
    pub device_dir: PathBuf,
    pub hwmon_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryDeviceInfo {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanSensorSource {
    pub id: String,
    pub label: String,
    pub input_path: PathBuf,
    pub pwm_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskTempSource {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HardwareTopology {
    pub cpu_temp: Option<TempSensorSource>,
    pub ram_temp: Option<TempSensorSource>,
    pub system_temps: Vec<TempSensorSource>,
    pub coolant_temps: Vec<TempSensorSource>,
    pub gpus: Vec<GpuDeviceInfo>,
    pub batteries: Vec<BatteryDeviceInfo>,
    pub ac_adapters: Vec<PathBuf>,
    pub fans: Vec<FanSensorSource>,
    pub disk_names: Vec<String>,
    pub disk_temps: Vec<DiskTempSource>,
    pub cpu_core_count: usize,
}

#[cfg(target_os = "linux")]
fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

#[cfg(target_os = "linux")]
fn sorted_dir_entries(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    entries.sort();
    entries
}

#[cfg(target_os = "linux")]
pub fn discover_hardware() -> HardwareTopology {
    let mut topo = HardwareTopology::default();

    if let Ok(rd) = fs::read_dir("/sys/devices/system/cpu") {
        topo.cpu_core_count = rd
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name();
                let s = name.to_string_lossy();
                s.starts_with("cpu") && s.len() > 3 && s[3..].chars().all(|c| c.is_ascii_digit())
            })
            .count();
    }

    discover_hwmon(&mut topo);
    discover_gpus(&mut topo);
    discover_power_supply(&mut topo);
    discover_disks(&mut topo);

    if topo.cpu_temp.is_none() {
        for tz in sorted_dir_entries(Path::new("/sys/class/thermal")) {
            let name = tz.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let tz_type = read_trimmed(&tz.join("type")).unwrap_or_default();
            let temp_path = tz.join("temp");
            if !temp_path.exists() {
                continue;
            }
            let lower = tz_type.to_lowercase();
            if lower.contains("pkg") || lower.contains("cpu") || lower.contains("x86_pkg_temp") {
                topo.cpu_temp = Some(TempSensorSource {
                    id: format!("thermal:{}", name),
                    label: tz_type,
                    hwmon_name: "thermal".into(),
                    path: temp_path,
                });
                break;
            }
        }
    }

    topo
}

#[cfg(target_os = "linux")]
fn discover_hwmon(topo: &mut HardwareTopology) {
    let hwmon_root = Path::new("/sys/class/hwmon");
    let mut cpu_temp_priority: u8 = 0;

    for hwmon in sorted_dir_entries(hwmon_root) {
        let hw_name = read_trimmed(&hwmon.join("name")).unwrap_or_default();
        let hw_lower = hw_name.to_lowercase();
        let hw_dir_name = hwmon
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("hwmon")
            .to_string();

        for idx in 1..=20 {
            let input = hwmon.join(format!("temp{}_input", idx));
            if !input.exists() {
                continue;
            }
            let label = read_trimmed(&hwmon.join(format!("temp{}_label", idx)))
                .unwrap_or_else(|| format!("{} #{}", hw_name, idx));
            let label_lower = label.to_lowercase();
            let id = format!("{}:temp{}", hw_name, idx);

            // DDR5 memory temperature (spd5118 / jc42)
            if hw_lower.contains("spd5118") || hw_lower.contains("jc42") {
                if topo.ram_temp.is_none() {
                    topo.ram_temp = Some(TempSensorSource {
                        id: id.clone(),
                        label: label.clone(),
                        hwmon_name: hw_name.clone(),
                        path: input.clone(),
                    });
                }
                continue;
            }

            // AIO coolant sensor
            if label_lower.contains("coolant")
                || label_lower.contains("liquid")
                || hw_lower.contains("corsair")
                || hw_lower.contains("kraken")
                || hw_lower.contains("nzxt")
                || hw_lower.contains("aquacomputer")
            {
                topo.coolant_temps.push(TempSensorSource {
                    id: id.clone(),
                    label: label.clone(),
                    hwmon_name: hw_name.clone(),
                    path: input.clone(),
                });
                continue;
            }

            // Disk temperatures (nvme / drivetemp)
            if hw_lower == "nvme" || hw_lower == "drivetemp" {
                if idx == 1 || label_lower.contains("composite") {
                    let disk_label = if hw_lower == "nvme" {
                        format!("NVMe ({})", hw_dir_name)
                    } else {
                        format!("Drive ({})", hw_dir_name)
                    };
                    topo.disk_temps.push(DiskTempSource {
                        label: disk_label,
                        path: input.clone(),
                    });
                }
                continue;
            }

            // CPU temperature candidates
            let mut candidate_prio = 0u8;
            if hw_lower == "coretemp" {
                if label_lower.contains("package") {
                    candidate_prio = 100;
                } else if label_lower.contains("core 0") {
                    candidate_prio = 85;
                }
            } else if hw_lower == "k10temp" || hw_lower == "zenpower" {
                if label_lower.contains("tdie") {
                    candidate_prio = 100;
                } else if label_lower.contains("tctl") {
                    candidate_prio = 95;
                } else {
                    candidate_prio = 80;
                }
            } else if (hw_lower == "thinkpad" || hw_lower == "dell_smm") && label_lower == "cpu" {
                candidate_prio = 70;
            }

            if candidate_prio > cpu_temp_priority {
                cpu_temp_priority = candidate_prio;
                topo.cpu_temp = Some(TempSensorSource {
                    id: id.clone(),
                    label: label.clone(),
                    hwmon_name: hw_name.clone(),
                    path: input.clone(),
                });
            }

            // System / chipset / motherboard / ACPI sensors
            let is_system_board = hw_lower.starts_with("pch")
                || hw_lower.starts_with("nct")
                || hw_lower.starts_with("it87")
                || hw_lower.starts_with("asus")
                || hw_lower.starts_with("gigabyte")
                || hw_lower == "acpitz"
                || hw_lower == "thinkpad"
                || hw_lower == "dell_smm";

            if is_system_board && !label_lower.contains("gpu") {
                let nice_label = if label == format!("{} #{}", hw_name, idx) {
                    hw_name.clone()
                } else {
                    format!("{} ({})", label, hw_name)
                };
                let src = TempSensorSource {
                    id,
                    label: nice_label,
                    hwmon_name: hw_name.clone(),
                    path: input,
                };
                if hw_lower.starts_with("pch")
                    || hw_lower.starts_with("nct")
                    || hw_lower.starts_with("it87")
                {
                    topo.system_temps.insert(0, src);
                } else {
                    topo.system_temps.push(src);
                }
            }
        }

        // Fans
        for idx in 1..=12 {
            let input = hwmon.join(format!("fan{}_input", idx));
            if !input.exists() {
                continue;
            }
            let label = read_trimmed(&hwmon.join(format!("fan{}_label", idx)))
                .unwrap_or_else(|| format!("Fan {}", topo.fans.len() + 1));
            let pwm = hwmon.join(format!("pwm{}", idx));
            topo.fans.push(FanSensorSource {
                id: format!("fan{}", topo.fans.len() + 1),
                label,
                input_path: input,
                pwm_path: if pwm.exists() { Some(pwm) } else { None },
            });
        }
    }
}

#[cfg(target_os = "linux")]
fn discover_gpus(topo: &mut HardwareTopology) {
    let drm_root = Path::new("/sys/class/drm");
    let mut gpu_idx = 0usize;

    for entry in sorted_dir_entries(drm_root) {
        let Some(name) = entry.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        if !name[4..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }

        let device_dir = entry.join("device");
        let vendor_hex = read_trimmed(&device_dir.join("vendor")).unwrap_or_default();
        let vendor = match vendor_hex.to_lowercase().as_str() {
            "0x10de" => GpuVendor::Nvidia,
            "0x1002" => GpuVendor::Amd,
            "0x8086" => GpuVendor::Intel,
            _ => GpuVendor::Unknown,
        };

        let pci_slot = read_trimmed(&device_dir.join("uevent")).and_then(|u| {
            u.lines()
                .find_map(|l| l.strip_prefix("PCI_SLOT_NAME="))
                .map(|s| s.to_string())
        });

        let hwmon_dir = sorted_dir_entries(&device_dir.join("hwmon"))
            .into_iter()
            .next();

        let default_label = match vendor {
            GpuVendor::Intel => "iGPU".into(),
            GpuVendor::Nvidia => "dGPU".into(),
            GpuVendor::Amd => {
                if gpu_idx == 0 {
                    "GPU".into()
                } else {
                    format!("GPU {}", gpu_idx + 1)
                }
            }
            GpuVendor::Unknown => format!("GPU {}", gpu_idx + 1),
        };

        topo.gpus.push(GpuDeviceInfo {
            id: format!("gpu{}", gpu_idx),
            card_name: name,
            vendor,
            default_label,
            pci_slot,
            device_dir,
            hwmon_dir,
        });
        gpu_idx += 1;
    }

    if topo.gpus.len() == 1 {
        topo.gpus[0].default_label = "GPU".into();
    }
}

#[cfg(target_os = "linux")]
fn discover_power_supply(topo: &mut HardwareTopology) {
    for entry in sorted_dir_entries(Path::new("/sys/class/power_supply")) {
        let Some(name) = entry.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        let ps_type = read_trimmed(&entry.join("type")).unwrap_or_default();
        if ps_type == "Battery" || name.starts_with("BAT") {
            topo.batteries.push(BatteryDeviceInfo { name, path: entry });
        } else if ps_type == "Mains" || name.starts_with("AC") || name.starts_with("ADP") {
            topo.ac_adapters.push(entry);
        }
    }
}

#[cfg(target_os = "linux")]
fn discover_disks(topo: &mut HardwareTopology) {
    for entry in sorted_dir_entries(Path::new("/sys/block")) {
        let Some(name) = entry.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        if name.starts_with("loop")
            || name.starts_with("ram")
            || name.starts_with("zram")
            || name.starts_with("dm-")
            || name.starts_with("sr")
            || name.starts_with("fd")
        {
            continue;
        }
        topo.disk_names.push(name);
    }
}

#[cfg(target_os = "windows")]
pub fn discover_hardware() -> HardwareTopology {
    use crate::sensors::nvml::NvmlClient;
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

    let mut topo = HardwareTopology::default();

    unsafe {
        let mut sys_info: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut sys_info);
        topo.cpu_core_count = sys_info.dwNumberOfProcessors as usize;

        let mut sps: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut sps) != 0
            && (sps.BatteryFlag & 128) == 0
            && sps.BatteryFlag != 255
        {
            topo.batteries.push(BatteryDeviceInfo {
                name: "BAT0".into(),
                path: PathBuf::new(),
            });
        }
    }

    if let Some(mut nvml) = NvmlClient::try_load() {
        let count = nvml.device_count();
        for i in 0..count {
            let label = nvml
                .device_name(i)
                .unwrap_or_else(|| if count == 1 { "GPU".into() } else { format!("GPU {}", i + 1) });
            topo.gpus.push(GpuDeviceInfo {
                id: format!("gpu{}", i),
                card_name: i.to_string(),
                vendor: GpuVendor::Nvidia,
                default_label: label,
                pci_slot: None,
                device_dir: PathBuf::new(),
                hwmon_dir: None,
            });
        }
    }

    if topo.gpus.is_empty() {
        topo.gpus.push(GpuDeviceInfo {
            id: "gpu0".into(),
            card_name: "0".into(),
            vendor: GpuVendor::Unknown,
            default_label: "GPU".into(),
            pci_slot: None,
            device_dir: PathBuf::new(),
            hwmon_dir: None,
        });
    }

    // Sentinel so disk I/O polling activates on Windows when enabled.
    topo.disk_names.push("_Total".into());

    topo
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn discover_hardware() -> HardwareTopology {
    HardwareTopology::default()
}
