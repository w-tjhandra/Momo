use crate::discovery::HardwareTopology;
#[cfg(target_os = "linux")]
use crate::sensors::{read_string, read_u64};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatteryReading {
    pub present: bool,
    pub name: String,
    pub capacity_pct: f64,
    pub status: String,
    pub power_w: Option<f64>,
    pub health_pct: Option<f64>,
}

#[cfg(target_os = "linux")]
pub fn read_battery(topo: &HardwareTopology) -> BatteryReading {
    let Some(bat) = topo.batteries.first() else {
        return BatteryReading::default();
    };

    let capacity_pct = read_u64(&bat.path.join("capacity")).unwrap_or(0) as f64;
    let status = read_string(&bat.path.join("status")).unwrap_or_else(|| "Unknown".into());

    let power_w = read_u64(&bat.path.join("power_now"))
        .map(|uw| uw as f64 / 1_000_000.0)
        .or_else(|| {
            let current = read_u64(&bat.path.join("current_now"))?;
            let voltage = read_u64(&bat.path.join("voltage_now"))?;
            // uA * uV = pW -> / 1e12 = W
            Some((current as f64 * voltage as f64) / 1_000_000_000_000.0)
        });

    let health_pct = read_u64(&bat.path.join("energy_full"))
        .zip(read_u64(&bat.path.join("energy_full_design")))
        .or_else(|| {
            read_u64(&bat.path.join("charge_full"))
                .zip(read_u64(&bat.path.join("charge_full_design")))
        })
        .and_then(|(full, design)| {
            if design > 0 {
                Some(((full as f64 / design as f64) * 100.0).clamp(0.0, 100.0))
            } else {
                None
            }
        });

    BatteryReading {
        present: true,
        name: bat.name.clone(),
        capacity_pct,
        status,
        power_w,
        health_pct,
    }
}

#[cfg(target_os = "windows")]
pub fn read_battery(_topo: &HardwareTopology) -> BatteryReading {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    unsafe {
        let mut sps: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut sps) == 0 {
            return BatteryReading::default();
        }
        let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryFlag == 255;
        if no_battery {
            return BatteryReading::default();
        }

        let capacity_pct = if sps.BatteryLifePercent <= 100 {
            sps.BatteryLifePercent as f64
        } else {
            0.0
        };

        let status = if (sps.BatteryFlag & 8) != 0 {
            "Charging"
        } else if sps.ACLineStatus == 1 {
            if sps.BatteryLifePercent >= 100 {
                "Full"
            } else {
                "AC"
            }
        } else {
            "Discharging"
        }
        .to_string();

        BatteryReading {
            present: true,
            name: "BAT0".into(),
            capacity_pct,
            status,
            power_w: None,
            health_pct: None,
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_battery(_topo: &HardwareTopology) -> BatteryReading {
    BatteryReading::default()
}
