use crate::config::EngineConfig;
use crate::sensors::battery::BatteryReading;
use crate::sensors::cpu::CpuReading;
use crate::sensors::disk::DiskReading;
use crate::sensors::fan::FanReading;
use crate::sensors::gpu::GpuReading;
use crate::sensors::memory::MemoryReading;
use crate::sensors::network::NetworkReading;
use crate::sensors::temp::TempReading;
use crate::sensors::uptime::UptimeReading;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompactSegment {
    pub key: String,
    pub text: String,
    pub color: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompactItem {
    pub key: String,
    pub label: String,
    pub icon: String,
    pub value: String,
    pub color: String,
    pub segments: Vec<CompactSegment>,
    pub hide_separator: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PopupMetricItem {
    pub id: String,
    pub label: String,
    pub value: String,
    pub color: String,
    pub pinned: bool,
    pub pinnable: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PopupGroup {
    pub key: String,
    pub group_label: String,
    pub icon: String,
    pub aggregate_value: String,
    pub aggregate_color: String,
    pub items: Vec<PopupMetricItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RawSnapshot {
    pub cpu: CpuReading,
    pub memory: MemoryReading,
    pub temps: TempReading,
    pub gpus: Vec<GpuReading>,
    pub battery: BatteryReading,
    pub network: NetworkReading,
    pub disk: DiskReading,
    pub fans: Vec<FanReading>,
    pub uptime: UptimeReading,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FormattedSnapshot {
    pub compact_items: Vec<CompactItem>,
    pub popup_groups: Vec<PopupGroup>,
}

pub fn format_rate(bps: f64) -> String {
    if bps < 1024.0 {
        format!("{:.0}B", bps.max(0.0))
    } else if bps < 1024.0 * 1024.0 {
        format!("{:.1}K", bps / 1024.0)
    } else if bps < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1}M", bps / (1024.0 * 1024.0))
    } else {
        format!("{:.2}G", bps / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_bytes_short(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{:.0}B", b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0}K", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1}M", b / (1024.0 * 1024.0))
    } else {
        format!("{:.1}G", b / (1024.0 * 1024.0 * 1024.0))
    }
}

fn seg(key: &str, text: String, color: String) -> CompactSegment {
    CompactSegment {
        key: key.into(),
        text,
        color,
    }
}

fn p_item(
    cfg: &EngineConfig,
    id: &str,
    label: &str,
    value: String,
    color: String,
    pinnable: bool,
) -> PopupMetricItem {
    PopupMetricItem {
        id: id.into(),
        label: label.into(),
        value,
        color,
        pinned: cfg.is_metric_pinned(id),
        pinnable,
    }
}

fn build_group_label(cfg: &EngineConfig, group_id: &str, fallback: &str) -> String {
    cfg.group(group_id)
        .map(|g| g.label.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn build_group_icon(cfg: &EngineConfig, group_id: &str, fallback: &str) -> String {
    cfg.group(group_id)
        .map(|g| g.icon.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn push_compact_segs(
    out: &mut Vec<CompactItem>,
    cfg: &EngineConfig,
    group_key: &str,
    label: &str,
    icon: &str,
    segments: Vec<CompactSegment>,
) {
    if segments.is_empty() {
        return;
    }
    if cfg.merge_family_metrics || segments.len() == 1 {
        let joined = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        let first_color = if segments.len() == 1 {
            segments[0].color.clone()
        } else {
            String::new()
        };
        out.push(CompactItem {
            key: group_key.into(),
            label: label.into(),
            icon: icon.into(),
            value: joined,
            color: first_color,
            segments: if segments.len() > 1 {
                segments
            } else {
                Vec::new()
            },
            hide_separator: false,
        });
    } else {
        for (idx, s) in segments.into_iter().enumerate() {
            out.push(CompactItem {
                key: s.key,
                label: if idx == 0 {
                    label.to_string()
                } else {
                    String::new()
                },
                icon: if idx == 0 {
                    icon.to_string()
                } else {
                    String::new()
                },
                value: s.text,
                color: s.color,
                segments: Vec::new(),
                hide_separator: idx > 0,
            });
        }
    }
}

pub fn format_snapshot(
    cfg: &EngineConfig,
    raw: &RawSnapshot,
    include_popup: bool,
) -> FormattedSnapshot {
    let mut compact_items = Vec::with_capacity(12);
    let mut popup_groups = if include_popup {
        Vec::with_capacity(10)
    } else {
        Vec::new()
    };

    let mem_div = cfg.memory_unit.divisor();
    let mem_suf = cfg.memory_unit.short_suffix();
    let th = &cfg.thresholds;

    for group_id in &cfg.metric_order {
        let show_panel = cfg.should_show_in_panel(group_id);
        let show_popup = include_popup && cfg.should_show_in_popup(group_id);
        let has_pinned = cfg.is_pinned_prefix(group_id);
        if !show_panel && !show_popup && !has_pinned {
            continue;
        }

        match group_id.as_str() {
            "cpu" => {
                let lbl = build_group_label(cfg, "cpu", "CPU");
                let ico = build_group_icon(cfg, "cpu", "cpu-symbolic");
                let usage_col = cfg.threshold_color_high(raw.cpu.usage_pct, th.cpu_warn, th.cpu_crit);
                let temp_col = raw
                    .cpu
                    .temp_c
                    .map(|t| cfg.threshold_color_high(t, th.temp_warn, th.temp_crit))
                    .unwrap_or_default();

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("cpu", "usage"))
                        || cfg.is_metric_pinned("cpu.usage")
                    {
                        segs.push(seg("cpu.usage", format!("{:.0}%", raw.cpu.usage_pct), usage_col.clone()));
                    }
                    if (show_panel && cfg.is_sub_enabled("cpu", "freq"))
                        || cfg.is_metric_pinned("cpu.freq")
                    {
                        if raw.cpu.freq_ghz > 0.0 {
                            segs.push(seg("cpu.freq", format!("{:.1}GHz", raw.cpu.freq_ghz), String::new()));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("cpu", "temp"))
                        || cfg.is_metric_pinned("cpu.temp")
                    {
                        if let Some(t) = raw.cpu.temp_c {
                            segs.push(seg("cpu.temp", format!("{:.0}°C", t), temp_col.clone()));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("cpu", "load1"))
                        || cfg.is_metric_pinned("cpu.load1")
                    {
                        segs.push(seg("cpu.load1", format!("{:.2}", raw.cpu.load1), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("cpu", "load5"))
                        || cfg.is_metric_pinned("cpu.load5")
                    {
                        segs.push(seg("cpu.load5", format!("{:.2}", raw.cpu.load5), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("cpu", "load15"))
                        || cfg.is_metric_pinned("cpu.load15")
                    {
                        segs.push(seg("cpu.load15", format!("{:.2}", raw.cpu.load15), String::new()));
                    }
                    push_compact_segs(&mut compact_items, cfg, "cpu", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = vec![p_item(
                        cfg,
                        "cpu.usage",
                        "Usage",
                        format!("{:.1}%", raw.cpu.usage_pct),
                        usage_col.clone(),
                        true,
                    )];
                    if raw.cpu.freq_ghz > 0.0 {
                        items.push(p_item(
                            cfg,
                            "cpu.freq",
                            "Frequency",
                            format!("{:.2} GHz", raw.cpu.freq_ghz),
                            String::new(),
                            true,
                        ));
                    }
                    if let Some(t) = raw.cpu.temp_c {
                        items.push(p_item(
                            cfg,
                            "cpu.temp",
                            "Temperature",
                            format!("{:.0}°C", t),
                            temp_col,
                            true,
                        ));
                    }
                    if !cfg!(target_os = "windows") {
                        items.push(p_item(
                            cfg,
                            "cpu.load1",
                            "Load (1m)",
                            format!("{:.2}", raw.cpu.load1),
                            String::new(),
                            true,
                        ));
                        items.push(p_item(
                            cfg,
                            "cpu.load5",
                            "Load (5m)",
                            format!("{:.2}", raw.cpu.load5),
                            String::new(),
                            true,
                        ));
                        items.push(p_item(
                            cfg,
                            "cpu.load15",
                            "Load (15m)",
                            format!("{:.2}", raw.cpu.load15),
                            String::new(),
                            true,
                        ));
                    }
                    for (i, pct) in raw.cpu.per_core_pct.iter().enumerate() {
                        items.push(p_item(
                            cfg,
                            &format!("cpu.core{}", i),
                            &format!("Core {}", i),
                            format!("{:.0}%", pct),
                            cfg.threshold_color_high(*pct, th.cpu_warn, th.cpu_crit),
                            false,
                        ));
                    }
                    popup_groups.push(PopupGroup {
                        key: "cpu".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: format!("{:.0}%", raw.cpu.usage_pct),
                        aggregate_color: usage_col,
                        items,
                    });
                }
            }
            "ram" => {
                let lbl = build_group_label(cfg, "ram", "RAM");
                let ico = build_group_icon(cfg, "ram", "memory-symbolic");
                let col = cfg.threshold_color_high(raw.memory.ram_pct, th.ram_warn, th.ram_crit);
                let used_g = raw.memory.ram_used_bytes as f64 / mem_div;
                let total_g = raw.memory.ram_total_bytes as f64 / mem_div;
                let used_str = format!("{:.1}/{:.1}{}", used_g, total_g, mem_suf);

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("ram", "percentage"))
                        || cfg.is_metric_pinned("ram.percentage")
                    {
                        segs.push(seg("ram.percentage", format!("{:.0}%", raw.memory.ram_pct), col.clone()));
                    }
                    if (show_panel && cfg.is_sub_enabled("ram", "used"))
                        || cfg.is_metric_pinned("ram.used")
                    {
                        segs.push(seg("ram.used", used_str.clone(), col.clone()));
                    }
                    if (show_panel && cfg.is_sub_enabled("ram", "temp"))
                        || cfg.is_metric_pinned("ram.temp")
                    {
                        if let Some(t) = raw.memory.ram_temp_c {
                            segs.push(seg(
                                "ram.temp",
                                format!("{:.0}°C", t),
                                cfg.threshold_color_high(t, th.ram_temp_warn, th.ram_temp_crit),
                            ));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "ram", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = vec![
                        p_item(
                            cfg,
                            "ram.percentage",
                            "Usage",
                            format!("{:.1}%", raw.memory.ram_pct),
                            col.clone(),
                            true,
                        ),
                        p_item(cfg, "ram.used", "Used / Total", used_str, String::new(), true),
                        p_item(
                            cfg,
                            "ram.free",
                            "Available",
                            format!("{:.1}{}", raw.memory.ram_free_bytes as f64 / mem_div, mem_suf),
                            String::new(),
                            false,
                        ),
                    ];
                    if let Some(t) = raw.memory.ram_temp_c {
                        items.push(p_item(
                            cfg,
                            "ram.temp",
                            "Temperature (DDR5)",
                            format!("{:.0}°C", t),
                            cfg.threshold_color_high(t, th.ram_temp_warn, th.ram_temp_crit),
                            true,
                        ));
                    }
                    popup_groups.push(PopupGroup {
                        key: "ram".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: format!("{:.0}%", raw.memory.ram_pct),
                        aggregate_color: col,
                        items,
                    });
                }
            }
            "swap" => {
                if raw.memory.swap_total_bytes == 0 {
                    continue;
                }
                let lbl = build_group_label(cfg, "swap", "SWAP");
                let ico = build_group_icon(cfg, "swap", "memory-symbolic");
                let col = cfg.threshold_color_high(raw.memory.swap_pct, th.swap_warn, th.swap_crit);
                let used_str = format!(
                    "{:.1}/{:.1}{}",
                    raw.memory.swap_used_bytes as f64 / mem_div,
                    raw.memory.swap_total_bytes as f64 / mem_div,
                    mem_suf
                );

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("swap", "percent"))
                        || cfg.is_metric_pinned("swap.percent")
                    {
                        segs.push(seg("swap.percent", format!("{:.0}%", raw.memory.swap_pct), col.clone()));
                    }
                    if (show_panel && cfg.is_sub_enabled("swap", "used"))
                        || cfg.is_metric_pinned("swap.used")
                    {
                        segs.push(seg("swap.used", used_str.clone(), col.clone()));
                    }
                    push_compact_segs(&mut compact_items, cfg, "swap", &lbl, &ico, segs);
                }

                if show_popup {
                    popup_groups.push(PopupGroup {
                        key: "swap".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: format!("{:.0}%", raw.memory.swap_pct),
                        aggregate_color: col.clone(),
                        items: vec![
                            p_item(cfg, "swap.percent", "Usage", format!("{:.1}%", raw.memory.swap_pct), col, true),
                            p_item(cfg, "swap.used", "Used / Total", used_str, String::new(), true),
                            p_item(
                                cfg,
                                "swap.free",
                                "Free",
                                format!("{:.1}{}", raw.memory.swap_free_bytes as f64 / mem_div, mem_suf),
                                String::new(),
                                false,
                            ),
                        ],
                    });
                }
            }
            "temp" => {
                let lbl = build_group_label(cfg, "temp", "TEMP");
                let ico = build_group_icon(cfg, "temp", "temperature-symbolic");
                let primary_col = raw
                    .temps
                    .primary_c
                    .map(|t| cfg.threshold_color_high(t, th.system_warn, th.system_crit))
                    .unwrap_or_default();

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("temp", "system"))
                        || cfg.is_metric_pinned("temp.system")
                    {
                        if let Some(t) = raw.temps.primary_c {
                            segs.push(seg("temp.system", format!("{:.0}°C", t), primary_col.clone()));
                        }
                    }
                    for s in &raw.temps.sensors {
                        let pid = format!("temp.{}", s.id);
                        if cfg.is_metric_pinned(&pid) {
                            segs.push(seg(
                                &pid,
                                format!("{:.0}°C", s.temp_c),
                                cfg.threshold_color_high(s.temp_c, th.system_warn, th.system_crit),
                            ));
                        }
                    }
                    for c in &raw.temps.coolants {
                        let pid = format!("temp.coolant.{}", c.id);
                        if (show_panel && cfg.is_sub_enabled("temp", "coolant"))
                            || cfg.is_metric_pinned(&pid)
                        {
                            segs.push(seg(
                                &pid,
                                format!("{:.0}°C", c.temp_c),
                                cfg.threshold_color_high(c.temp_c, 40.0, 50.0),
                            ));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "temp", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = Vec::new();
                    if let Some(t) = raw.temps.primary_c {
                        items.push(p_item(
                            cfg,
                            "temp.system",
                            &format!("System ({})", raw.temps.primary_label),
                            format!("{:.0}°C", t),
                            primary_col.clone(),
                            true,
                        ));
                    }
                    for s in &raw.temps.sensors {
                        items.push(p_item(
                            cfg,
                            &format!("temp.{}", s.id),
                            &s.label,
                            format!("{:.0}°C", s.temp_c),
                            cfg.threshold_color_high(s.temp_c, th.system_warn, th.system_crit),
                            true,
                        ));
                    }
                    for c in &raw.temps.coolants {
                        items.push(p_item(
                            cfg,
                            &format!("temp.coolant.{}", c.id),
                            &format!("Coolant ({})", c.label),
                            format!("{:.0}°C", c.temp_c),
                            cfg.threshold_color_high(c.temp_c, 40.0, 50.0),
                            true,
                        ));
                    }
                    if !items.is_empty() {
                        popup_groups.push(PopupGroup {
                            key: "temp".into(),
                            group_label: lbl,
                            icon: ico,
                            aggregate_value: raw
                                .temps
                                .primary_c
                                .map(|t| format!("{:.0}°C", t))
                                .unwrap_or_default(),
                            aggregate_color: primary_col,
                            items,
                        });
                    }
                }
            }
            "gpu" => {
                if raw.gpus.is_empty() {
                    continue;
                }
                let ico = build_group_icon(cfg, "gpu", "gpu-symbolic");
                let base_lbl = build_group_label(cfg, "gpu", "GPU");

                for gpu in &raw.gpus {
                    let lbl = if raw.gpus.len() > 1 {
                        gpu.label.clone()
                    } else {
                        base_lbl.clone()
                    };
                    let key = format!("gpu.{}", gpu.id);

                    if show_panel || has_pinned {
                        let mut segs = Vec::new();
                        if gpu.suspended {
                            if show_panel {
                                segs.push(seg(&format!("{}.state", key), "SLP".into(), String::new()));
                            }
                        } else {
                            if let Some(u) = gpu.usage_pct {
                                let mid = format!("{}.usage", key);
                                if (show_panel && cfg.is_sub_enabled("gpu", "usage"))
                                    || cfg.is_metric_pinned(&mid)
                                {
                                    segs.push(seg(
                                        &mid,
                                        format!("{:.0}%", u),
                                        cfg.threshold_color_high(u, th.gpu_warn, th.gpu_crit),
                                    ));
                                }
                            }
                            if let (Some(used), Some(total)) = (gpu.vram_used_bytes, gpu.vram_total_bytes) {
                                let mid = format!("{}.vram", key);
                                if (show_panel && cfg.is_sub_enabled("gpu", "vram"))
                                    || cfg.is_metric_pinned(&mid)
                                {
                                    if total > 0 {
                                        segs.push(seg(
                                            &mid,
                                            format!("{:.1}G", used as f64 / mem_div),
                                            String::new(),
                                        ));
                                    }
                                }
                            }
                            if let Some(t) = gpu.temp_c {
                                let mid = format!("{}.temp", key);
                                if (show_panel && cfg.is_sub_enabled("gpu", "temp"))
                                    || cfg.is_metric_pinned(&mid)
                                {
                                    segs.push(seg(
                                        &mid,
                                        format!("{:.0}°C", t),
                                        cfg.threshold_color_high(t, th.gpu_temp_warn, th.gpu_temp_crit),
                                    ));
                                }
                            }
                            if let Some(mhz) = gpu.freq_mhz {
                                let mid = format!("{}.freq", key);
                                if (show_panel && cfg.is_sub_enabled("gpu", "freq"))
                                    || cfg.is_metric_pinned(&mid)
                                {
                                    segs.push(seg(&mid, format!("{}MHz", mhz), String::new()));
                                }
                            }
                            if let Some(pw) = gpu.power_w {
                                let mid = format!("{}.power", key);
                                if (show_panel && cfg.is_sub_enabled("gpu", "power"))
                                    || cfg.is_metric_pinned(&mid)
                                {
                                    segs.push(seg(&mid, format!("{:.0}W", pw), String::new()));
                                }
                            }
                        }
                        push_compact_segs(&mut compact_items, cfg, &key, &lbl, &ico, segs);
                    }

                    if show_popup {
                        let mut items = Vec::new();
                        let agg = if gpu.suspended {
                            items.push(p_item(
                                cfg,
                                &format!("{}.state", key),
                                "Power State",
                                "Suspended (D3cold)".into(),
                                String::new(),
                                false,
                            ));
                            "Suspended".into()
                        } else {
                            if let Some(u) = gpu.usage_pct {
                                items.push(p_item(
                                    cfg,
                                    &format!("{}.usage", key),
                                    "Usage",
                                    format!("{:.0}%", u),
                                    cfg.threshold_color_high(u, th.gpu_warn, th.gpu_crit),
                                    true,
                                ));
                            }
                            if let (Some(used), Some(total)) = (gpu.vram_used_bytes, gpu.vram_total_bytes) {
                                items.push(p_item(
                                    cfg,
                                    &format!("{}.vram", key),
                                    "VRAM",
                                    format!("{:.1}/{:.1}{}", used as f64 / mem_div, total as f64 / mem_div, mem_suf),
                                    String::new(),
                                    true,
                                ));
                            }
                            if let Some(t) = gpu.temp_c {
                                items.push(p_item(
                                    cfg,
                                    &format!("{}.temp", key),
                                    "Temperature",
                                    format!("{:.0}°C", t),
                                    cfg.threshold_color_high(t, th.gpu_temp_warn, th.gpu_temp_crit),
                                    true,
                                ));
                            }
                            if let Some(mhz) = gpu.freq_mhz {
                                items.push(p_item(
                                    cfg,
                                    &format!("{}.freq", key),
                                    "Clock",
                                    format!("{} MHz", mhz),
                                    String::new(),
                                    true,
                                ));
                            }
                            if let Some(pw) = gpu.power_w {
                                items.push(p_item(
                                    cfg,
                                    &format!("{}.power", key),
                                    "Power",
                                    format!("{:.1} W", pw),
                                    String::new(),
                                    true,
                                ));
                            }
                            gpu.usage_pct
                                .map(|u| format!("{:.0}%", u))
                                .or_else(|| gpu.freq_mhz.map(|f| format!("{}MHz", f)))
                                .unwrap_or_default()
                        };
                        popup_groups.push(PopupGroup {
                            key,
                            group_label: lbl,
                            icon: ico.clone(),
                            aggregate_value: agg,
                            aggregate_color: String::new(),
                            items,
                        });
                    }
                }
            }
            "bat" => {
                if !raw.battery.present {
                    continue;
                }
                let lbl = build_group_label(cfg, "bat", "BAT");
                let ico = build_group_icon(cfg, "bat", "battery-symbolic");
                let is_charging = raw.battery.status.eq_ignore_ascii_case("charging");
                let col = if is_charging {
                    String::new()
                } else {
                    cfg.threshold_color_low(raw.battery.capacity_pct, th.bat_low_warn, th.bat_low_crit)
                };

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("bat", "percentage"))
                        || cfg.is_metric_pinned("bat.percentage")
                    {
                        let prefix = if is_charging { "+" } else { "" };
                        segs.push(seg(
                            "bat.percentage",
                            format!("{}{:.0}%", prefix, raw.battery.capacity_pct),
                            col.clone(),
                        ));
                    }
                    if (show_panel && cfg.is_sub_enabled("bat", "power"))
                        || cfg.is_metric_pinned("bat.power")
                    {
                        if let Some(pw) = raw.battery.power_w {
                            segs.push(seg("bat.power", format!("{:.1}W", pw), String::new()));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("bat", "health"))
                        || cfg.is_metric_pinned("bat.health")
                    {
                        if let Some(h) = raw.battery.health_pct {
                            segs.push(seg("bat.health", format!("{:.0}%", h), String::new()));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "bat", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = vec![
                        p_item(
                            cfg,
                            "bat.percentage",
                            "Charge",
                            format!("{:.0}% ({})", raw.battery.capacity_pct, raw.battery.status),
                            col.clone(),
                            true,
                        ),
                    ];
                    if let Some(pw) = raw.battery.power_w {
                        items.push(p_item(
                            cfg,
                            "bat.power",
                            "Power",
                            format!("{:.2} W", pw),
                            String::new(),
                            true,
                        ));
                    }
                    if let Some(h) = raw.battery.health_pct {
                        items.push(p_item(
                            cfg,
                            "bat.health",
                            "Health",
                            format!("{:.1}%", h),
                            String::new(),
                            true,
                        ));
                    }
                    popup_groups.push(PopupGroup {
                        key: "bat".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: format!("{:.0}%", raw.battery.capacity_pct),
                        aggregate_color: col,
                        items,
                    });
                }
            }
            "net" => {
                let lbl = build_group_label(cfg, "net", "NET");
                let ico = build_group_icon(cfg, "net", "network-symbolic");
                let down_s = format!("↓{}", format_rate(raw.network.down_bps));
                let up_s = format!("↑{}", format_rate(raw.network.up_bps));

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("net", "down"))
                        || cfg.is_metric_pinned("net.down")
                    {
                        segs.push(seg("net.down", down_s.clone(), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("net", "up"))
                        || cfg.is_metric_pinned("net.up")
                    {
                        segs.push(seg("net.up", up_s.clone(), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("net", "totalDown"))
                        || cfg.is_metric_pinned("net.totalDown")
                    {
                        segs.push(seg(
                            "net.totalDown",
                            format!("Σ↓{}", format_bytes_short(raw.network.session_down_bytes)),
                            String::new(),
                        ));
                    }
                    if (show_panel && cfg.is_sub_enabled("net", "totalUp"))
                        || cfg.is_metric_pinned("net.totalUp")
                    {
                        segs.push(seg(
                            "net.totalUp",
                            format!("Σ↑{}", format_bytes_short(raw.network.session_up_bytes)),
                            String::new(),
                        ));
                    }
                    if (show_panel && cfg.is_sub_enabled("net", "signal"))
                        || cfg.is_metric_pinned("net.signal")
                    {
                        if let Some(sig) = raw.network.wifi_signal_pct {
                            segs.push(seg("net.signal", format!("{:.0}%", sig), String::new()));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("net", "ip"))
                        || cfg.is_metric_pinned("net.ip")
                    {
                        if let Some(ref ip) = raw.network.local_ip {
                            segs.push(seg("net.ip", ip.clone(), String::new()));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "net", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = vec![
                        p_item(cfg, "net.down", "Download", format!("{}/s", format_rate(raw.network.down_bps)), String::new(), true),
                        p_item(cfg, "net.up", "Upload", format!("{}/s", format_rate(raw.network.up_bps)), String::new(), true),
                        p_item(cfg, "net.totalDown", "Session Down", format_bytes_short(raw.network.session_down_bytes), String::new(), true),
                        p_item(cfg, "net.totalUp", "Session Up", format_bytes_short(raw.network.session_up_bytes), String::new(), true),
                    ];
                    if let Some(sig) = raw.network.wifi_signal_pct {
                        items.push(p_item(cfg, "net.signal", "Wi-Fi Signal", format!("{:.0}%", sig), String::new(), true));
                    }
                    if let Some(ref ip) = raw.network.local_ip {
                        items.push(p_item(cfg, "net.ip", "Local IP", ip.clone(), String::new(), true));
                    }
                    popup_groups.push(PopupGroup {
                        key: "net".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: format!("{} {}", down_s, up_s),
                        aggregate_color: String::new(),
                        items,
                    });
                }
            }
            "disk" => {
                let lbl = build_group_label(cfg, "disk", "DSK");
                let ico = build_group_icon(cfg, "disk", "storage-symbolic");
                let space_col = cfg.threshold_color_high(raw.disk.usage_pct, th.disk_warn, th.disk_crit);
                let temp_col = raw
                    .disk
                    .primary_temp_c
                    .map(|t| cfg.threshold_color_high(t, th.disk_temp_warn, th.disk_temp_crit))
                    .unwrap_or_default();

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    if (show_panel && cfg.is_sub_enabled("disk", "read"))
                        || cfg.is_metric_pinned("disk.read")
                    {
                        segs.push(seg("disk.read", format!("R:{}", format_rate(raw.disk.read_bps)), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("disk", "write"))
                        || cfg.is_metric_pinned("disk.write")
                    {
                        segs.push(seg("disk.write", format!("W:{}", format_rate(raw.disk.write_bps)), String::new()));
                    }
                    if (show_panel && cfg.is_sub_enabled("disk", "usage"))
                        || cfg.is_metric_pinned("disk.usage")
                    {
                        if raw.disk.total_bytes > 0 {
                            segs.push(seg("disk.usage", format!("{:.0}%", raw.disk.usage_pct), space_col.clone()));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("disk", "space"))
                        || cfg.is_metric_pinned("disk.space")
                    {
                        if raw.disk.total_bytes > 0 {
                            segs.push(seg(
                                "disk.space",
                                format!(
                                    "{:.0}/{:.0}{}",
                                    raw.disk.used_bytes as f64 / mem_div,
                                    raw.disk.total_bytes as f64 / mem_div,
                                    mem_suf
                                ),
                                space_col.clone(),
                            ));
                        }
                    }
                    if (show_panel && cfg.is_sub_enabled("disk", "temp"))
                        || cfg.is_metric_pinned("disk.temp")
                    {
                        if let Some(t) = raw.disk.primary_temp_c {
                            segs.push(seg("disk.temp", format!("{:.0}°C", t), temp_col.clone()));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "disk", &lbl, &ico, segs);
                }

                if show_popup {
                    let mut items = vec![
                        p_item(cfg, "disk.read", "Read", format!("{}/s", format_rate(raw.disk.read_bps)), String::new(), true),
                        p_item(cfg, "disk.write", "Write", format!("{}/s", format_rate(raw.disk.write_bps)), String::new(), true),
                    ];
                    if raw.disk.total_bytes > 0 {
                        items.push(p_item(cfg, "disk.usage", "Root Usage", format!("{:.1}%", raw.disk.usage_pct), space_col.clone(), true));
                        items.push(p_item(
                            cfg,
                            "disk.space",
                            "Root Space",
                            format!(
                                "{:.1}/{:.1}{}",
                                raw.disk.used_bytes as f64 / mem_div,
                                raw.disk.total_bytes as f64 / mem_div,
                                mem_suf
                            ),
                            String::new(),
                            true,
                        ));
                    }
                    for dt in &raw.disk.temps {
                        items.push(p_item(
                            cfg,
                            "disk.temp",
                            &dt.label,
                            format!("{:.0}°C", dt.temp_c),
                            cfg.threshold_color_high(dt.temp_c, th.disk_temp_warn, th.disk_temp_crit),
                            true,
                        ));
                    }
                    popup_groups.push(PopupGroup {
                        key: "disk".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: if raw.disk.total_bytes > 0 {
                            format!("{:.0}%", raw.disk.usage_pct)
                        } else {
                            String::new()
                        },
                        aggregate_color: space_col,
                        items,
                    });
                }
            }
            "fan" => {
                if raw.fans.is_empty() {
                    continue;
                }
                let lbl = build_group_label(cfg, "fan", "FAN");
                let ico = build_group_icon(cfg, "fan", "fan-symbolic");

                if show_panel || has_pinned {
                    let mut segs = Vec::new();
                    for f in &raw.fans {
                        let pid = format!("fan.{}", f.id);
                        if show_panel || cfg.is_metric_pinned(&pid) {
                            segs.push(seg(&pid, format!("{}rpm", f.rpm), String::new()));
                        }
                    }
                    push_compact_segs(&mut compact_items, cfg, "fan", &lbl, &ico, segs);
                }

                if show_popup {
                    let items = raw
                        .fans
                        .iter()
                        .map(|f| {
                            let val = if let Some(pct) = f.pct {
                                format!("{} RPM ({:.0}%)", f.rpm, pct)
                            } else {
                                format!("{} RPM", f.rpm)
                            };
                            p_item(cfg, &format!("fan.{}", f.id), &f.label, val, String::new(), true)
                        })
                        .collect();
                    popup_groups.push(PopupGroup {
                        key: "fan".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: raw
                            .fans
                            .first()
                            .map(|f| format!("{} RPM", f.rpm))
                            .unwrap_or_default(),
                        aggregate_color: String::new(),
                        items,
                    });
                }
            }
            "uptime" => {
                let lbl = build_group_label(cfg, "uptime", "UPTIME");
                let ico = build_group_icon(cfg, "uptime", "system-symbolic");
                if show_panel || cfg.is_metric_pinned("uptime.uptime") {
                    push_compact_segs(
                        &mut compact_items,
                        cfg,
                        "uptime",
                        &lbl,
                        &ico,
                        vec![seg("uptime.uptime", raw.uptime.formatted.clone(), String::new())],
                    );
                }
                if show_popup {
                    popup_groups.push(PopupGroup {
                        key: "uptime".into(),
                        group_label: lbl,
                        icon: ico,
                        aggregate_value: raw.uptime.formatted.clone(),
                        aggregate_color: String::new(),
                        items: vec![p_item(
                            cfg,
                            "uptime.uptime",
                            "System Uptime",
                            raw.uptime.formatted.clone(),
                            String::new(),
                            true,
                        )],
                    });
                }
            }
            _ => {}
        }
    }

    FormattedSnapshot {
        compact_items,
        popup_groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_rates_and_bytes() {
        assert_eq!(format_rate(512.0), "512B");
        assert_eq!(format_rate(2048.0), "2.0K");
        assert_eq!(format_rate(3.5 * 1024.0 * 1024.0), "3.5M");
        assert_eq!(format_bytes_short(1024 * 1024 * 1024 * 2), "2.0G");
    }

    #[test]
    fn test_compact_and_popup_generation() {
        let mut cfg = EngineConfig::default();
        cfg.enable_threshold_colors = true;
        let mut raw = RawSnapshot::default();
        raw.cpu.usage_pct = 82.0;
        raw.cpu.freq_ghz = 3.2;
        raw.cpu.temp_c = Some(64.0);
        raw.memory.ram_pct = 50.0;
        raw.memory.ram_used_bytes = 8 * 1024 * 1024 * 1024;
        raw.memory.ram_total_bytes = 16 * 1024 * 1024 * 1024;
        raw.uptime.formatted = "2h 15m".into();

        let closed = format_snapshot(&cfg, &raw, false);
        assert!(closed.popup_groups.is_empty());
        let cpu_item = closed.compact_items.iter().find(|i| i.key == "cpu").unwrap();
        assert_eq!(cpu_item.segments.len(), 3);
        assert_eq!(cpu_item.segments[0].color, "#e5a50a");
        assert_eq!(cpu_item.segments[2].color, "#e5a50a");

        let open = format_snapshot(&cfg, &raw, true);
        assert!(open.popup_groups.iter().any(|g| g.key == "cpu"));
        assert!(open.popup_groups.iter().any(|g| g.key == "uptime"));
    }
}
