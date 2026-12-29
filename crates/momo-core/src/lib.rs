pub mod config;
pub mod discovery;
pub mod format;
pub mod profiles;
pub mod sensors;

pub use config::{
    config_dir, config_path, load_config, save_config, EngineConfig, GroupConfig, MemoryUnit,
    Persona, Thresholds, Visibility,
};
pub use discovery::{discover_hardware, HardwareTopology};
pub use format::{
    format_snapshot, CompactItem, CompactSegment, FormattedSnapshot, PopupGroup, PopupMetricItem,
    RawSnapshot,
};

use sensors::battery::read_battery;
use sensors::cpu::CpuSensor;
use sensors::disk::DiskSensor;
use sensors::fan::read_fans;
use sensors::gpu::GpuSensor;
use sensors::memory::read_memory;
use sensors::network::NetworkSensor;
use sensors::temp::read_temps;
use sensors::uptime::read_uptime;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

struct SharedState {
    running: bool,
    config: EngineConfig,
    popup_open: bool,
    rescan_requested: bool,
    refresh_requested: bool,
    hardware: HardwareTopology,
    formatted: FormattedSnapshot,
    raw: RawSnapshot,
    last_sample_us: u64,
    first_sample_ms: Option<f64>,
    callback: Option<Arc<dyn Fn() + Send + Sync>>,
}

fn rescan_due(requested: bool, gap: Duration) -> bool {
    requested || gap >= Duration::from_secs(30)
}

#[test]
fn phase9_long_sleep_refreshes_topology() {
    assert!(rescan_due(true, Duration::ZERO));
    assert!(!rescan_due(false, Duration::from_secs(11)));
    assert!(rescan_due(false, Duration::from_secs(60)));
}

struct Sampler {
    cpu: CpuSensor,
    gpu: GpuSensor,
    net: NetworkSensor,
    disk: DiskSensor,
}

impl Sampler {
    fn new() -> Self {
        Self {
            cpu: CpuSensor::default(),
            gpu: GpuSensor::default(),
            net: NetworkSensor::default(),
            disk: DiskSensor::default(),
        }
    }

    fn sample(
        &mut self,
        topo: &HardwareTopology,
        cfg: &EngineConfig,
        popup_open: bool,
    ) -> RawSnapshot {
        let mut raw = RawSnapshot::default();

        if cfg.should_poll_group("cpu", popup_open) {
            let want_freq = popup_open
                || cfg.is_sub_enabled("cpu", "freq")
                || cfg.is_metric_pinned("cpu.freq");
            let want_temp = popup_open
                || cfg.is_sub_enabled("cpu", "temp")
                || cfg.is_metric_pinned("cpu.temp");
            let want_load = popup_open
                || cfg.is_sub_enabled("cpu", "load1")
                || cfg.is_sub_enabled("cpu", "load5")
                || cfg.is_sub_enabled("cpu", "load15");
            let want_cores = popup_open && cfg.is_sub_enabled("cpu", "core");
            raw.cpu = self
                .cpu
                .read(topo, want_freq, want_temp, want_load, want_cores);
        }

        if cfg.should_poll_group("ram", popup_open) || cfg.should_poll_group("swap", popup_open) {
            let want_ram_temp = popup_open
                || cfg.is_sub_enabled("ram", "temp")
                || cfg.is_metric_pinned("ram.temp");
            raw.memory = read_memory(topo, want_ram_temp);
        }

        if cfg.should_poll_group("temp", popup_open) {
            raw.temps = read_temps(topo, &cfg.primary_temp_sensor, raw.cpu.temp_c);
        }

        if cfg.should_poll_group("gpu", popup_open) {
            raw.gpus = self
                .gpu
                .read_all(topo, &cfg.gpu_labels, cfg.allow_wake_suspended_gpu);
        }

        if cfg.should_poll_group("bat", popup_open) {
            raw.battery = read_battery(topo);
        }

        if cfg.should_poll_group("net", popup_open) {
            let want_sig = popup_open
                || cfg.is_sub_enabled("net", "signal")
                || cfg.is_metric_pinned("net.signal");
            let want_ip = popup_open
                || cfg.is_sub_enabled("net", "ip")
                || cfg.is_metric_pinned("net.ip");
            raw.network = self.net.read(want_sig, want_ip);
        }

        if cfg.should_poll_group("disk", popup_open) {
            let want_io = popup_open
                || cfg.is_sub_enabled("disk", "read")
                || cfg.is_sub_enabled("disk", "write")
                || cfg.is_metric_pinned("disk.read")
                || cfg.is_metric_pinned("disk.write");
            let want_space = popup_open
                || cfg.is_sub_enabled("disk", "usage")
                || cfg.is_sub_enabled("disk", "space")
                || cfg.is_metric_pinned("disk.usage")
                || cfg.is_metric_pinned("disk.space");
            let want_temp = popup_open
                || cfg.is_sub_enabled("disk", "temp")
                || cfg.is_metric_pinned("disk.temp");
            raw.disk = self.disk.read(topo, want_io, want_space, want_temp);
        }

        if cfg.should_poll_group("fan", popup_open) {
            raw.fans = read_fans(topo);
        }

        if cfg.should_poll_group("uptime", popup_open) {
            raw.uptime = read_uptime();
        }

        raw
    }
}

pub struct MomoEngine {
    shared: Arc<(Mutex<SharedState>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Default for MomoEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MomoEngine {
    /// Non-blocking constructor (<0.5ms). Hardware discovery & polling happen
    /// asynchronously on the dedicated `momo-poller` thread once `start()` is called.
    pub fn new() -> Self {
        let state = SharedState {
            running: false,
            config: EngineConfig::default(),
            popup_open: false,
            rescan_requested: false,
            refresh_requested: false,
            hardware: HardwareTopology::default(),
            formatted: FormattedSnapshot::default(),
            raw: RawSnapshot::default(),
            last_sample_us: 0,
            first_sample_ms: None,
            callback: None,
        };
        Self {
            shared: Arc::new((Mutex::new(state), Condvar::new())),
            worker: None,
        }
    }

    pub fn set_callback<F>(&self, cb: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let (lock, _) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.callback = Some(Arc::new(cb));
        }
    }

    pub fn start(&mut self) {
        if self.worker.is_some() {
            return;
        }
        {
            let (lock, _) = &*self.shared;
            if let Ok(mut st) = lock.lock() {
                st.running = true;
            }
        }

        let shared = Arc::clone(&self.shared);
        let handle = thread::Builder::new()
            .name("momo-poller".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let start_t = Instant::now();
                let mut sampler = Sampler::new();
                let mut topo = discover_hardware();
                // Instant can exclude suspend on Linux. Use wall time only for gap detection.
                let mut last_poll = std::time::SystemTime::now();
                let mut first = true;

                {
                    let (lock, _) = &*shared;
                    if let Ok(mut st) = lock.lock() {
                        st.hardware = topo.clone();
                    }
                }

                loop {
                    let (cfg, popup_open, do_rescan, running) = {
                        let (lock, _) = &*shared;
                        let mut st = match lock.lock() {
                            Ok(g) => g,
                            Err(_) => break,
                        };
                        let rescan = st.rescan_requested;
                        st.rescan_requested = false;
                        st.refresh_requested = false;
                        (st.config.clone(), st.popup_open, rescan, st.running)
                    };

                    if !running {
                        break;
                    }

                    let now = std::time::SystemTime::now();
                    let gap = now.duration_since(last_poll).unwrap_or_default();
                    last_poll = now;
                    if rescan_due(do_rescan, gap) {
                        sampler.net.invalidate_rate();
                        sampler.gpu = GpuSensor::default();
                        sampler.disk = DiskSensor::default();
                        topo = discover_hardware();
                        let (lock, _) = &*shared;
                        if let Ok(mut st) = lock.lock() {
                            st.hardware = topo.clone();
                        }
                    }

                    let tick_start = Instant::now();
                    let raw = sampler.sample(&topo, &cfg, popup_open);
                    let formatted = format_snapshot(&cfg, &raw, popup_open);
                    let elapsed_us = tick_start.elapsed().as_micros() as u64;

                    let cb = {
                        let (lock, _) = &*shared;
                        let Ok(mut st) = lock.lock() else {
                            break;
                        };
                        st.raw = raw;
                        st.formatted = formatted;
                        st.last_sample_us = elapsed_us;
                        if first {
                            first = false;
                            st.first_sample_ms = Some(start_t.elapsed().as_secs_f64() * 1000.0);
                        }
                        st.callback.clone()
                    };

                    if let Some(f) = cb {
                        f();
                    }

                    let wait = Duration::from_millis(cfg.clamped_interval_ms());
                    let (lock, cvar) = &*shared;
                    let Ok(guard) = lock.lock() else {
                        break;
                    };
                    if !guard.running || guard.refresh_requested || guard.rescan_requested {
                        continue;
                    }
                    let _ = cvar.wait_timeout(guard, wait);
                }
            })
            .ok();

        self.worker = handle;
    }

    pub fn stop(&mut self) {
        {
            let (lock, cvar) = &*self.shared;
            if let Ok(mut st) = lock.lock() {
                st.running = false;
            }
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }

    pub fn configure(&self, cfg: EngineConfig) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.config = cfg;
            st.refresh_requested = true;
        }
        cvar.notify_all();
    }

    pub fn set_popup_open(&self, open: bool) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            if st.popup_open != open {
                st.popup_open = open;
                if open {
                    st.refresh_requested = true;
                }
            }
        }
        cvar.notify_all();
    }

    pub fn rescan(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.rescan_requested = true;
        }
        cvar.notify_all();
    }

    pub fn refresh_now(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.refresh_requested = true;
        }
        cvar.notify_all();
    }

    /// Read a consistent pair once per sample, not once per animation frame.
    pub fn snapshot(&self) -> Option<(RawSnapshot, FormattedSnapshot)> {
        let st = self.shared.0.lock().ok()?;
        st.first_sample_ms.map(|_| (st.raw.clone(), st.formatted.clone()))
    }

    pub fn compact_json(&self) -> String {
        let (lock, _) = &*self.shared;
        lock.lock()
            .ok()
            .and_then(|st| serde_json::to_string(&st.formatted.compact_items).ok())
            .unwrap_or_else(|| "[]".into())
    }

    pub fn popup_json(&self) -> String {
        let (lock, _) = &*self.shared;
        lock.lock()
            .ok()
            .and_then(|st| serde_json::to_string(&st.formatted.popup_groups).ok())
            .unwrap_or_else(|| "[]".into())
    }

    pub fn hardware_json(&self) -> String {
        let (lock, _) = &*self.shared;
        lock.lock()
            .ok()
            .and_then(|st| serde_json::to_string(&st.hardware).ok())
            .unwrap_or_else(|| "{}".into())
    }

    /// Synchronous helper for CLI tools (`momo status`, `momo watch`, `momo bench`).
    pub fn sample_once_with(
        topo: &HardwareTopology,
        cfg: &EngineConfig,
        popup_open: bool,
        delay_ms: u64,
    ) -> (RawSnapshot, FormattedSnapshot) {
        let mut sampler = Sampler::new();
        let _ = sampler.sample(topo, cfg, popup_open);
        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        let raw = sampler.sample(topo, cfg, popup_open);
        let fmt = format_snapshot(cfg, &raw, popup_open);
        (raw, fmt)
    }

    /// Returns `(discovery_ms, first_sample_ms, steady_avg_us, sample_count)`.
    pub fn benchmark(cfg: &EngineConfig, iterations: usize) -> (f64, f64, f64, usize) {
        let t0 = Instant::now();
        let topo = discover_hardware();
        let discovery_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let mut sampler = Sampler::new();
        let t1 = Instant::now();
        let raw0 = sampler.sample(&topo, cfg, true);
        let _ = format_snapshot(cfg, &raw0, true);
        let first_sample_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let mut total_us = 0.0f64;
        for _ in 0..iterations {
            let ti = Instant::now();
            let r = sampler.sample(&topo, cfg, false);
            let _ = format_snapshot(cfg, &r, false);
            total_us += ti.elapsed().as_secs_f64() * 1_000_000.0;
        }
        let avg_us = if iterations > 0 {
            total_us / iterations as f64
        } else {
            0.0
        };
        (discovery_ms, first_sample_ms, avg_us, iterations)
    }
}

impl Drop for MomoEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Launches the native system monitor / task manager on the current OS & DE.
pub fn launch_system_monitor() {
    use std::process::{Command, Stdio};

    #[cfg(target_os = "windows")]
    {
        if Command::new("taskmgr.exe")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_err()
        {
            let _ = Command::new("cmd")
                .args(["/C", "start", "", "taskmgr"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let candidates = [
            "plasma-systemmonitor",
            "gnome-system-monitor",
            "xfce4-taskmanager",
            "mate-system-monitor",
            "lxqt-taskmanager",
            "missioncenter",
            "resources",
        ];
        if let Some(path_var) = std::env::var_os("PATH") {
            for bin in candidates {
                for dir in std::env::split_paths(&path_var) {
                    let full = dir.join(bin);
                    if full.is_file() {
                        let _ = Command::new(full)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                        return;
                    }
                }
            }
        }
    }
}