use crate::discovery::{GpuDeviceInfo, GpuVendor, HardwareTopology};
use crate::sensors::{read_millideg_c, read_string, read_u64};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, CString};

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

// Minimal NVML C-ABI structs & function signatures for dynamic loading
#[repr(C)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
struct NvmlMemory {
    total: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

type NvmlDevice = *mut std::ffi::c_void;

type FnNvmlInit = unsafe extern "C" fn() -> c_int;
type FnNvmlShutdown = unsafe extern "C" fn() -> c_int;
type FnNvmlGetHandleByPci = unsafe extern "C" fn(*const c_char, *mut NvmlDevice) -> c_int;
type FnNvmlGetUtil = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> c_int;
type FnNvmlGetMem = unsafe extern "C" fn(NvmlDevice, *mut NvmlMemory) -> c_int;
type FnNvmlGetTemp = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnNvmlGetClock = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnNvmlGetPower = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;

struct NvmlClient {
    _lib: libloading::Library,
    fn_shutdown: FnNvmlShutdown,
    fn_get_handle_by_pci: FnNvmlGetHandleByPci,
    fn_get_util: FnNvmlGetUtil,
    fn_get_mem: FnNvmlGetMem,
    fn_get_temp: FnNvmlGetTemp,
    fn_get_clock: FnNvmlGetClock,
    fn_get_power: FnNvmlGetPower,
    handles: HashMap<String, NvmlDevice>,
}

unsafe impl Send for NvmlClient {}

impl NvmlClient {
    fn try_load() -> Option<Self> {
        unsafe {
            let lib = libloading::Library::new("libnvidia-ml.so.1").ok()?;
            let fn_init: libloading::Symbol<FnNvmlInit> = lib.get(b"nvmlInit_v2\0").ok()?;
            if fn_init() != 0 {
                return None;
            }
            let fn_shutdown: FnNvmlShutdown = *lib.get(b"nvmlShutdown\0").ok()?;
            let fn_get_handle_by_pci: FnNvmlGetHandleByPci =
                *lib.get(b"nvmlDeviceGetHandleByPciBusId_v2\0").ok()?;
            let fn_get_util: FnNvmlGetUtil = *lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let fn_get_mem: FnNvmlGetMem = *lib.get(b"nvmlDeviceGetMemoryInfo\0").ok()?;
            let fn_get_temp: FnNvmlGetTemp = *lib.get(b"nvmlDeviceGetTemperature\0").ok()?;
            let fn_get_clock: FnNvmlGetClock = *lib.get(b"nvmlDeviceGetClockInfo\0").ok()?;
            let fn_get_power: FnNvmlGetPower = *lib.get(b"nvmlDeviceGetPowerUsage\0").ok()?;

            Some(Self {
                _lib: lib,
                fn_shutdown,
                fn_get_handle_by_pci,
                fn_get_util,
                fn_get_mem,
                fn_get_temp,
                fn_get_clock,
                fn_get_power,
                handles: HashMap::new(),
            })
        }
    }

    fn query_pci(&mut self, pci_slot: &str, out: &mut GpuReading) -> bool {
        let dev = if let Some(&h) = self.handles.get(pci_slot) {
            h
        } else {
            let Ok(c_slot) = CString::new(pci_slot) else {
                return false;
            };
            let mut h: NvmlDevice = std::ptr::null_mut();
            let rc = unsafe { (self.fn_get_handle_by_pci)(c_slot.as_ptr(), &mut h) };
            if rc != 0 || h.is_null() {
                return false;
            }
            self.handles.insert(pci_slot.to_string(), h);
            h
        };

        unsafe {
            let mut util = NvmlUtilization { gpu: 0, memory: 0 };
            if (self.fn_get_util)(dev, &mut util) == 0 {
                out.usage_pct = Some(util.gpu as f64);
            }
            let mut mem = NvmlMemory {
                total: 0,
                free: 0,
                used: 0,
            };
            if (self.fn_get_mem)(dev, &mut mem) == 0 {
                out.vram_used_bytes = Some(mem.used);
                out.vram_total_bytes = Some(mem.total);
            }
            let mut temp: c_uint = 0;
            // NVML_TEMPERATURE_GPU == 0
            if (self.fn_get_temp)(dev, 0, &mut temp) == 0 {
                out.temp_c = Some(temp as f64);
            }
            let mut clock: c_uint = 0;
            // NVML_CLOCK_GRAPHICS == 0
            if (self.fn_get_clock)(dev, 0, &mut clock) == 0 {
                out.freq_mhz = Some(clock as u64);
            }
            let mut power_mw: c_uint = 0;
            if (self.fn_get_power)(dev, &mut power_mw) == 0 {
                out.power_w = Some(power_mw as f64 / 1000.0);
            }
        }
        true
    }
}

impl Drop for NvmlClient {
    fn drop(&mut self) {
        unsafe {
            (self.fn_shutdown)();
        }
    }
}

#[derive(Default)]
pub struct GpuSensor {
    nvml: Option<NvmlClient>,
    nvml_attempted: bool,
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

            match gpu.vendor {
                GpuVendor::Nvidia => {
                    // Crucial for hybrid laptops: never wake a runtime-suspended dGPU
                    let runtime_status =
                        read_string(&gpu.device_dir.join("power/runtime_status")).unwrap_or_default();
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

            results.push(reading);
        }

        results
    }
}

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
