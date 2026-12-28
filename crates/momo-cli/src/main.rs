use momo_core::{
    config_path, discover_hardware, load_config, CompactItem, EngineConfig, MomoEngine, PopupGroup,
};
use std::env;
use std::io::{self, Write};
use std::time::Duration;

fn format_compact_bar(items: &[CompactItem]) -> String {
    items
        .iter()
        .map(|i| {
            if i.label.is_empty() {
                i.value.clone()
            } else {
                format!("{}: {}", i.label, i.value)
            }
        })
        .collect::<Vec<_>>()
        .join("  |  ")
}

fn format_tooltip(groups: &[PopupGroup]) -> String {
    let mut lines = Vec::new();
    for g in groups {
        lines.push(format!("[{}] {}", g.group_label, g.aggregate_value));
        for item in &g.items {
            lines.push(format!("  {:<22} {}", item.label, item.value));
        }
    }
    lines.join("\n")
}

fn classify_severity(items: &[CompactItem], cfg: &EngineConfig) -> &'static str {
    let mut has_warn = false;
    for item in items {
        if !cfg.critical_color.is_empty() && item.color == cfg.critical_color {
            return "critical";
        }
        if !cfg.warning_color.is_empty() && item.color == cfg.warning_color {
            has_warn = true;
        }
        for seg in &item.segments {
            if !cfg.critical_color.is_empty() && seg.color == cfg.critical_color {
                return "critical";
            }
            if !cfg.warning_color.is_empty() && seg.color == cfg.warning_color {
                has_warn = true;
            }
        }
    }
    if has_warn {
        "warning"
    } else {
        "normal"
    }
}

fn print_compact_bar(items: &[CompactItem]) {
    println!("{}", format_compact_bar(items));
}

fn print_popup_details(groups: &[PopupGroup]) {
    for g in groups {
        println!("\n[{}] {}", g.group_label, g.aggregate_value);
        for item in &g.items {
            println!("  {:<24} {}", item.label, item.value);
        }
    }
}

fn main() {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let use_default = raw_args.iter().any(|a| a == "--default");
    let args: Vec<&str> = raw_args
        .iter()
        .filter(|a| a.as_str() != "--default")
        .map(|s| s.as_str())
        .collect();

    let cmd = args.first().copied().unwrap_or("status");

    let mut cfg = if use_default {
        let mut c = EngineConfig::default();
        c.enable_threshold_colors = true;
        c
    } else {
        load_config()
    };

    match cmd {
        "status" => {
            let topo = discover_hardware();
            let (_raw, fmt) = MomoEngine::sample_once_with(&topo, &cfg, true, 150);
            print_compact_bar(&fmt.compact_items);
            print_popup_details(&fmt.popup_groups);
        }
        "watch" => {
            let interval = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| cfg.clamped_interval_ms())
                .max(250);
            let mut engine = MomoEngine::new();
            cfg.update_interval_ms = interval;
            engine.configure(cfg);
            engine.set_popup_open(true);
            engine.start();
            std::thread::sleep(Duration::from_millis(120));
            loop {
                print!("\x1B[2J\x1B[H");
                println!(
                    "Momo Live Monitor (interval: {} ms, Ctrl+C to exit)",
                    interval
                );
                println!("{}", "=".repeat(64));
                if let Ok(items) = serde_json::from_str::<Vec<CompactItem>>(&engine.compact_json())
                {
                    print_compact_bar(&items);
                }
                if let Ok(groups) = serde_json::from_str::<Vec<PopupGroup>>(&engine.popup_json()) {
                    print_popup_details(&groups);
                }
                let _ = io::stdout().flush();
                std::thread::sleep(Duration::from_millis(interval));
            }
        }
        "bar" => {
            let once = args.iter().any(|a| *a == "--once");
            let interval = args
                .iter()
                .skip(1)
                .find(|a| **a != "--once")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| cfg.clamped_interval_ms())
                .max(250);
            if once {
                let topo = discover_hardware();
                let (_raw, fmt) = MomoEngine::sample_once_with(&topo, &cfg, false, 120);
                println!("{}", format_compact_bar(&fmt.compact_items));
                return;
            }
            let mut engine = MomoEngine::new();
            cfg.update_interval_ms = interval;
            engine.configure(cfg);
            engine.set_popup_open(false);
            engine.start();
            std::thread::sleep(Duration::from_millis(120));
            let mut stdout = io::stdout().lock();
            loop {
                if let Ok(items) = serde_json::from_str::<Vec<CompactItem>>(&engine.compact_json())
                {
                    if writeln!(stdout, "{}", format_compact_bar(&items)).is_err()
                        || stdout.flush().is_err()
                    {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(interval));
            }
        }
        "stream" => {
            let interval = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| cfg.clamped_interval_ms())
                .max(250);
            let mut engine = MomoEngine::new();
            cfg.update_interval_ms = interval;
            engine.configure(cfg);
            engine.set_popup_open(true);
            engine.start();
            std::thread::sleep(Duration::from_millis(120));
            let mut stdout = io::stdout().lock();
            loop {
                let line = format!(
                    "{{\"compact_items\":{},\"popup_groups\":{}}}",
                    engine.compact_json(),
                    engine.popup_json()
                );
                if writeln!(stdout, "{}", line).is_err() || stdout.flush().is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(interval));
            }
        }
        "waybar" => {
            let interval = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| cfg.clamped_interval_ms())
                .max(250);
            let cfg_for_cls = cfg.clone();
            let mut engine = MomoEngine::new();
            cfg.update_interval_ms = interval;
            engine.configure(cfg);
            engine.set_popup_open(true);
            engine.start();
            std::thread::sleep(Duration::from_millis(120));
            let mut stdout = io::stdout().lock();
            loop {
                let items: Vec<CompactItem> =
                    serde_json::from_str(&engine.compact_json()).unwrap_or_default();
                let groups: Vec<PopupGroup> =
                    serde_json::from_str(&engine.popup_json()).unwrap_or_default();
                let payload = serde_json::json!({
                    "text": format_compact_bar(&items),
                    "tooltip": format_tooltip(&groups),
                    "class": classify_severity(&items, &cfg_for_cls),
                });
                if writeln!(stdout, "{}", payload).is_err() || stdout.flush().is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(interval));
            }
        }
        "sensors" => {
            let topo = discover_hardware();
            println!(
                "{}",
                serde_json::to_string_pretty(&topo).unwrap_or_else(|_| "{}".into())
            );
        }
        "bench" => {
            let iters = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(20);
            let (disc_ms, first_ms, avg_us, count) = MomoEngine::benchmark(&cfg, iters);
            println!("Momo Rust Engine Benchmark");
            println!("--------------------------");
            println!("Hardware discovery (cold): {:.3} ms", disc_ms);
            println!("First full snapshot:       {:.3} ms", first_ms);
            println!("Total cold-to-ready:       {:.3} ms", disc_ms + first_ms);
            println!(
                "Steady-state panel tick:   {:.1} us ({:.3} ms avg over {} iters)",
                avg_us,
                avg_us / 1000.0,
                count
            );
        }
        "json" => {
            let topo = discover_hardware();
            let (_raw, fmt) = MomoEngine::sample_once_with(&topo, &cfg, true, 120);
            println!(
                "{}",
                serde_json::to_string_pretty(&fmt).unwrap_or_else(|_| "{}".into())
            );
        }
        "config-path" => {
            println!("{}", config_path().display());
        }
        "-h" | "--help" | "help" => {
            println!("Momo — Ultra-lightweight cross-platform Rust system monitor");
            println!("\nUsage: momo <command> [args] [--default]");
            println!("  status           Show compact bar + detailed sensor summary (default)");
            println!("  watch [ms]       Live terminal monitor");
            println!("  bar [--once] [ms] Single-line text bar (Polybar, XFCE GenMon, tmux)");
            println!("  stream [ms]      Newline-delimited JSON stream (Eww, AGS, custom UIs)");
            println!("  waybar [ms]      Waybar-native JSON stream (text, tooltip, class)");
            println!("  sensors          Dump discovered hardware sensors as JSON");
            println!("  bench [iters]    Benchmark cold-start and steady-state latency");
            println!("  json             Output formatted compact & popup snapshot JSON");
            println!("  config-path      Print shared config.json path");
            println!("\nFlags:");
            println!("  --default        Ignore config.json and use built-in defaults");
        }
        other => {
            eprintln!("Unknown command: '{}'. Run 'momo --help' for usage.", other);
            std::process::exit(1);
        }
    }
}
