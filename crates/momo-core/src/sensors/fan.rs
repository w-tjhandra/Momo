use crate::discovery::HardwareTopology;
#[cfg(target_os = "linux")]
use crate::sensors::read_u64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanReading {
    pub id: String,
    pub label: String,
    pub rpm: u64,
    pub pct: Option<f64>,
}

#[cfg(target_os = "linux")]
pub fn read_fans(topo: &HardwareTopology) -> Vec<FanReading> {
    let mut out = Vec::with_capacity(topo.fans.len());
    for src in &topo.fans {
        let Some(rpm) = read_u64(&src.input_path) else {
            continue;
        };
        let pct = src
            .pwm_path
            .as_ref()
            .and_then(|p| read_u64(p))
            .map(|pwm| ((pwm as f64 / 255.0) * 100.0).clamp(0.0, 100.0));
        out.push(FanReading {
            id: src.id.clone(),
            label: src.label.clone(),
            rpm,
            pct,
        });
    }
    out
}

#[cfg(not(target_os = "linux"))]
pub fn read_fans(_topo: &HardwareTopology) -> Vec<FanReading> {
    Vec::new()
}
