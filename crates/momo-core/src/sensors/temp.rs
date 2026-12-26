use crate::discovery::HardwareTopology;
use crate::sensors::read_millideg_c;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedTemp {
    pub id: String,
    pub label: String,
    pub temp_c: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TempReading {
    pub primary_c: Option<f64>,
    pub primary_label: String,
    pub sensors: Vec<NamedTemp>,
    pub coolants: Vec<NamedTemp>,
}

pub fn read_temps(
    topo: &HardwareTopology,
    primary_override: &str,
    cpu_temp_fallback: Option<f64>,
) -> TempReading {
    let mut out = TempReading::default();

    for src in &topo.system_temps {
        if let Some(c) = read_millideg_c(&src.path) {
            if c > 0.0 {
                out.sensors.push(NamedTemp {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    temp_c: c,
                });
            }
        }
    }

    for src in &topo.coolant_temps {
        if let Some(c) = read_millideg_c(&src.path) {
            if c > 0.0 {
                out.coolants.push(NamedTemp {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    temp_c: c,
                });
            }
        }
    }

    if !primary_override.is_empty() {
        if let Some(found) = out
            .sensors
            .iter()
            .chain(out.coolants.iter())
            .find(|s| s.id == primary_override)
        {
            out.primary_c = Some(found.temp_c);
            out.primary_label = found.label.clone();
            return out;
        }
    }

    if let Some(first) = out.sensors.first() {
        out.primary_c = Some(first.temp_c);
        out.primary_label = first.label.clone();
    } else if let Some(cpu_c) = cpu_temp_fallback.or_else(|| {
        topo.cpu_temp
            .as_ref()
            .and_then(|s| read_millideg_c(&s.path))
    }) {
        out.primary_c = Some(cpu_c);
        out.primary_label = "CPU".into();
    }

    out
}
