use crate::discovery::HardwareTopology;
#[cfg(target_os = "linux")]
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

/// Converts Windows ACPI `High Precision Temperature` (tenths of Kelvin) to °C.
#[allow(dead_code)]
pub fn kelvin_tenths_to_c(raw: f64) -> Option<f64> {
    if !raw.is_finite() || raw <= 0.0 {
        return None;
    }
    let c = (raw / 10.0) - 273.15;
    if (0.0..=150.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "windows")]
pub fn read_temps(
    _topo: &HardwareTopology,
    _primary_override: &str,
    _cpu_temp_fallback: Option<f64>,
) -> TempReading {
    use crate::sensors::win_pdh::PdhQuery;

    let mut out = TempReading::default();
    let Some(mut query) = PdhQuery::new() else {
        return out;
    };
    let Some(counter) =
        query.add_english_counter(r"\Thermal Zone Information(_Total)\High Precision Temperature")
    else {
        return out;
    };
    if !query.collect_single() {
        return out;
    }
    if let Some(raw) = query.read_double(counter) {
        if let Some(c) = kelvin_tenths_to_c(raw) {
            out.primary_c = Some(c);
            out.primary_label = "ACPI".into();
            out.sensors.push(NamedTemp {
                id: "acpi:total".into(),
                label: "ACPI Thermal Zone".into(),
                temp_c: c,
            });
        }
    }
    out
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_temps(
    _topo: &HardwareTopology,
    _primary_override: &str,
    _cpu_temp_fallback: Option<f64>,
) -> TempReading {
    TempReading::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kelvin_tenths_to_c() {
        // 3231.5 tenths of K = 323.15 K = 50.0°C
        let c = kelvin_tenths_to_c(3231.5).unwrap();
        assert!((c - 50.0).abs() < 0.05);
        assert!(kelvin_tenths_to_c(0.0).is_none());
        assert!(kelvin_tenths_to_c(5000.0).is_none());
    }
}
