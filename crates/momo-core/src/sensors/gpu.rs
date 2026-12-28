#[cfg(target_os = "linux")]
use crate::discovery::GpuDeviceInfo;
use crate::discovery::{GpuVendor, HardwareTopology};
use crate::sensors::nvml::NvmlClient;
#[cfg(target_os = "linux")]
use crate::sensors::{read_millideg_c, read_string, read_u64};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuReading {
    pub id: String,
    pub label: String,
    pub vendor: String,
    pub suspended: bool,
    pub usage_pct: Option<f64>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub temp_c: Option<f64>,
    pub freq_mhz: Option<u64>,
    pub power_w: Option<f64>,
}

#[derive(Default)]
pub struct GpuSensor {
    nvml: Option<NvmlClient>,
    nvml_attempted: bool,
    #[cfg(target_os = "windows")]
    pdh_gpu: Option<WinGpuPdh>,
    #[cfg(target_os = "windows")]
    pdh_attempted: bool,
}

#[cfg(target_os = "windows")]
struct WinGpuPdh {
    query: crate::sensors::win_pdh::PdhQuery,
    counter: crate::sensors::win_pdh::PdhCounterHandle,
}

#[cfg(target_os = "windows")]
impl WinGpuPdh {
    fn try_new() -> Option<Self> {
        let query = crate::sensors::win_pdh::PdhQuery::new()?;
        let counter = query.add_english_counter(r"\GPU Engine(*engtype_3D)\Utilization Percentage")?;
        Some(Self { query, counter })
    }

    fn read_usage_pct(&mut self) -> Option<f64> {
        if !self.query.collect() {
            return None;
        }
        self.query
            .read_double(self.counter)
            .map(|v| v.clamp(0.0, 100.0))
    }
}

impl GpuSensor {
    pub fn read_all(
        &mut self,
        topo: &HardwareTopology,
        labels: &HashMap<String, String>,
        allow_wake_suspended: bool,
    ) -> Vec<GpuReading> {
        let mut results = Vec::with_capacity(topo.gpus.len());

        for gpu in &topo.gpus {
            let label = labels
                .get(&gpu.id)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| gpu.default_label.clone());

            let vendor_str = match gpu.vendor {
                GpuVendor::Nvidia => "nvidia",
                GpuVendor::Amd => "amd",
                GpuVendor::Intel => "intel",
                GpuVendor::Unknown => "unknown",
            }
            .to_string();

            let mut reading = GpuReading {
                id: gpu.id.clone(),
                label,
                vendor: vendor_str,
                ..Default::default()
            };

            #[cfg(target_os = "linux")]
            match gpu.vendor {
                GpuVendor::Nvidia => {
                    // Crucial for hybrid laptops: never wake a runtime-suspended dGPU
                    let runtime_status = read_string(&gpu.device_dir.join("power/runtime_status"))
                        .unwrap_or_default();
                    if runtime_status == "suspended" && !allow_wake_suspended {
                        reading.suspended = true;
                        results.push(reading);
                        continue;
                    }
                    if !self.nvml_attempted {
                        self.nvml_attempted = true;
                        self.nvml = NvmlClient::try_load();
                    }
                    if let (Some(client), Some(slot)) = (&mut self.nvml, gpu.pci_slot.as_deref()) {
                        client.query_pci(slot, &mut reading);
                    }
                }
                GpuVendor::Amd => read_amd_sysfs(gpu, &mut reading),
                GpuVendor::Intel => read_intel_sysfs(gpu, &mut reading),
                GpuVendor::Unknown => read_generic_hwmon(gpu, &mut reading),
            }

            #[cfg(target_os = "windows")]
            {
                let _ = allow_wake_suspended;
                match gpu.vendor {
                    GpuVendor::Nvidia => {
                        if !self.nvml_attempted {
                            self.nvml_attempted = true;
                            self.nvml = NvmlClient::try_load();
                        }
                        if let Some(client) = &mut self.nvml {
                            let idx = gpu.card_name.parse::<u32>().unwrap_or(0);
                            client.query_index(idx, &mut reading);
                        }
                    }
                    _ => {
                        if !self.pdh_attempted {
                            self.pdh_attempted = true;
                            self.pdh_gpu = WinGpuPdh::try_new();
                        }
                        if let Some(pdh) = &mut self.pdh_gpu {
                            reading.usage_pct = pdh.read_usage_pct();
                        }
                    }
                }
            }

            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            {
                let _ = allow_wake_suspended;
                let _ = &self.nvml;
                let _ = self.nvml_attempted;
            }

            results.push(reading);
        }

        results
    }
}

#[cfg(target_os = "linux")]
fn read_amd_sysfs(gpu: &GpuDeviceInfo, out: &mut GpuReading) {
    if let Some(u) = read_u64(&gpu.device_dir.join("gpu_busy_percent")) {
        out.usage_pct = Some(u as f64);
    }
    if let Some(used) = read_u64(&gpu.device_dir.join("mem_info_vram_used")) {
        out.vram_used_bytes = Some(used);
    }
    if let Some(total) = read_u64(&gpu.device_dir.join("mem_info_vram_total")) {
        out.vram_total_bytes = Some(total);
    }
    read_generic_hwmon(gpu, out);
}

#[cfg(target_os = "linux")]
fn read_intel_sysfs(gpu: &GpuDeviceInfo, out: &mut GpuReading) {
    // Check modern xe / i915 gt freq paths via drm card dir parent
    let card_dir = std::path::Path::new("/sys/class/drm").join(&gpu.card_name);
    let freq_candidates = [
        card_dir.join("gt_cur_freq_mhz"),
        card_dir.join("gt/gt0/rps_cur_freq_mhz"),
    ];
    for p in &freq_candidates {
        if let Some(mhz) = read_u64(p) {
            out.freq_mhz = Some(mhz);
            break;
        }
    }
    read_generic_hwmon(gpu, out);
}

#[cfg(target_os = "linux")]
fn read_generic_hwmon(gpu: &GpuDeviceInfo, out: &mut GpuReading) {
    let Some(hwmon) = &gpu.hwmon_dir else {
        return;
    };
    if out.temp_c.is_none() {
        out.temp_c = read_millideg_c(&hwmon.join("temp1_input"));
    }
    if out.power_w.is_none() {
        if let Some(uw) = read_u64(&hwmon.join("power1_average"))
            .or_else(|| read_u64(&hwmon.join("power1_input")))
        {
            out.power_w = Some(uw as f64 / 1_000_000.0);
        }
    }
    if out.freq_mhz.is_none() {
        if let Some(hz) = read_u64(&hwmon.join("freq1_input")) {
            out.freq_mhz = Some(hz / 1_000_000);
        }
    }
}
