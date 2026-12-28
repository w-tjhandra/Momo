use crate::sensors::gpu::GpuReading;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void, CStr, CString};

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

type NvmlDevice = *mut c_void;

type FnNvmlInit = unsafe extern "C" fn() -> c_int;
type FnNvmlShutdown = unsafe extern "C" fn() -> c_int;
type FnNvmlGetCount = unsafe extern "C" fn(*mut c_uint) -> c_int;
type FnNvmlGetHandleByIndex = unsafe extern "C" fn(c_uint, *mut NvmlDevice) -> c_int;
type FnNvmlGetHandleByPci = unsafe extern "C" fn(*const c_char, *mut NvmlDevice) -> c_int;
type FnNvmlGetName = unsafe extern "C" fn(NvmlDevice, *mut c_char, c_uint) -> c_int;
type FnNvmlGetUtil = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> c_int;
type FnNvmlGetMem = unsafe extern "C" fn(NvmlDevice, *mut NvmlMemory) -> c_int;
type FnNvmlGetTemp = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnNvmlGetClock = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnNvmlGetPower = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;

pub struct NvmlClient {
    _lib: libloading::Library,
    fn_shutdown: FnNvmlShutdown,
    #[allow(dead_code)]
    fn_get_count: Option<FnNvmlGetCount>,
    #[allow(dead_code)]
    fn_get_handle_by_index: Option<FnNvmlGetHandleByIndex>,
    #[allow(dead_code)]
    fn_get_handle_by_pci: Option<FnNvmlGetHandleByPci>,
    #[allow(dead_code)]
    fn_get_name: Option<FnNvmlGetName>,
    fn_get_util: FnNvmlGetUtil,
    fn_get_mem: FnNvmlGetMem,
    fn_get_temp: FnNvmlGetTemp,
    fn_get_clock: FnNvmlGetClock,
    fn_get_power: FnNvmlGetPower,
    pci_handles: HashMap<String, NvmlDevice>,
    idx_handles: HashMap<u32, NvmlDevice>,
}

unsafe impl Send for NvmlClient {}

impl NvmlClient {
    pub fn try_load() -> Option<Self> {
        #[cfg(target_os = "windows")]
        const LIB_CANDIDATES: &[&str] = &[
            "nvml.dll",
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
        ];

        #[cfg(not(target_os = "windows"))]
        const LIB_CANDIDATES: &[&str] = &["libnvidia-ml.so.1", "libnvidia-ml.so"];

        unsafe {
            let mut loaded = None;
            for name in LIB_CANDIDATES {
                if let Ok(lib) = libloading::Library::new(name) {
                    loaded = Some(lib);
                    break;
                }
            }
            let lib = loaded?;

            let fn_init: libloading::Symbol<FnNvmlInit> = lib.get(b"nvmlInit_v2\0").ok()?;
            if fn_init() != 0 {
                return None;
            }
            let fn_shutdown: FnNvmlShutdown = *lib.get(b"nvmlShutdown\0").ok()?;
            let fn_get_count: Option<FnNvmlGetCount> =
                lib.get(b"nvmlDeviceGetCount_v2\0").ok().map(|s| *s);
            let fn_get_handle_by_index: Option<FnNvmlGetHandleByIndex> = lib
                .get(b"nvmlDeviceGetHandleByIndex_v2\0")
                .ok()
                .map(|s| *s);
            let fn_get_handle_by_pci: Option<FnNvmlGetHandleByPci> = lib
                .get(b"nvmlDeviceGetHandleByPciBusId_v2\0")
                .ok()
                .map(|s| *s);
            let fn_get_name: Option<FnNvmlGetName> =
                lib.get(b"nvmlDeviceGetName\0").ok().map(|s| *s);
            let fn_get_util: FnNvmlGetUtil = *lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let fn_get_mem: FnNvmlGetMem = *lib.get(b"nvmlDeviceGetMemoryInfo\0").ok()?;
            let fn_get_temp: FnNvmlGetTemp = *lib.get(b"nvmlDeviceGetTemperature\0").ok()?;
            let fn_get_clock: FnNvmlGetClock = *lib.get(b"nvmlDeviceGetClockInfo\0").ok()?;
            let fn_get_power: FnNvmlGetPower = *lib.get(b"nvmlDeviceGetPowerUsage\0").ok()?;

            Some(Self {
                _lib: lib,
                fn_shutdown,
                fn_get_count,
                fn_get_handle_by_index,
                fn_get_handle_by_pci,
                fn_get_name,
                fn_get_util,
                fn_get_mem,
                fn_get_temp,
                fn_get_clock,
                fn_get_power,
                pci_handles: HashMap::new(),
                idx_handles: HashMap::new(),
            })
        }
    }

    #[allow(dead_code)]
    pub fn device_count(&self) -> u32 {
        let Some(f) = self.fn_get_count else {
            return 0;
        };
        let mut count: c_uint = 0;
        let rc = unsafe { f(&mut count) };
        if rc == 0 {
            count
        } else {
            0
        }
    }

    #[allow(dead_code)]
    pub fn device_name(&mut self, idx: u32) -> Option<String> {
        let dev = self.handle_by_index(idx)?;
        let f = self.fn_get_name?;
        let mut buf = [0u8; 96];
        let rc = unsafe { f(dev, buf.as_mut_ptr() as *mut c_char, buf.len() as c_uint) };
        if rc != 0 {
            return None;
        }
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) };
        Some(cstr.to_string_lossy().trim().to_string())
    }

    fn handle_by_index(&mut self, idx: u32) -> Option<NvmlDevice> {
        if let Some(&h) = self.idx_handles.get(&idx) {
            return Some(h);
        }
        let f = self.fn_get_handle_by_index?;
        let mut h: NvmlDevice = std::ptr::null_mut();
        let rc = unsafe { f(idx, &mut h) };
        if rc != 0 || h.is_null() {
            return None;
        }
        self.idx_handles.insert(idx, h);
        Some(h)
    }

    fn handle_by_pci(&mut self, pci_slot: &str) -> Option<NvmlDevice> {
        if let Some(&h) = self.pci_handles.get(pci_slot) {
            return Some(h);
        }
        let f = self.fn_get_handle_by_pci?;
        let c_slot = CString::new(pci_slot).ok()?;
        let mut h: NvmlDevice = std::ptr::null_mut();
        let rc = unsafe { f(c_slot.as_ptr(), &mut h) };
        if rc != 0 || h.is_null() {
            return None;
        }
        self.pci_handles.insert(pci_slot.to_string(), h);
        Some(h)
    }

    fn fill_metrics(&self, dev: NvmlDevice, out: &mut GpuReading) {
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
    }

    #[allow(dead_code)]
    pub fn query_pci(&mut self, pci_slot: &str, out: &mut GpuReading) -> bool {
        let Some(dev) = self.handle_by_pci(pci_slot) else {
            return false;
        };
        self.fill_metrics(dev, out);
        true
    }

    #[allow(dead_code)]
    pub fn query_index(&mut self, idx: u32, out: &mut GpuReading) -> bool {
        let Some(dev) = self.handle_by_index(idx) else {
            return false;
        };
        self.fill_metrics(dev, out);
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
