use momo_core::{discover_hardware, EngineConfig, MomoEngine};
use std::env;

fn print_compact_bar(items: &[momo_core::CompactItem]) {
    let parts: Vec<String> = items
        .iter()
        .map(|i| {
            if i.label.is_empty() {
                i.value.clone()
            } else {
                format!("{}: {}", i.label, i.value)
            }
        })
        .collect();
    println!("{}", parts.join("  |  "));
}

fn print_popup_details(groups: &[momo_core::PopupGroup]) {
    for g in groups {
        println!("\n[{}] {}", g.group_label, g.aggregate_value);
        for item in &g.items {
            println!("  {:<24} {}", item.label, item.value);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("status");

    let mut cfg = EngineConfig::default();
    cfg.enable_threshold_colors = true;

    match cmd {
        "status" => {
            let topo = discover_hardware();
            let (_raw, fmt) = MomoEngine::sample_once_with(&topo, &cfg, true, 150);
            print_compact_bar(&fmt.compact_items);
            print_popup_details(&fmt.popup_groups);
        }
        "watch" => {
            let interval = args
                .get(2)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(1000)
                .max(250);
            let topo = discover_hardware();
            let mut engine = MomoEngine::new();
            cfg.update_interval_ms = interval;
            engine.configure(cfg.clone());
            engine.set_popup_open(true);
            engine.start();
            std::thread::sleep(std::time::Duration::from_millis(120));
            loop {
                print!("\x1B[2J\x1B[H");
                println!("Momo Live Monitor (interval: {} ms, Ctrl+C to exit)", interval);
                println!("{}", "=".repeat(64));
                if let Ok(items) =
                    serde_json::from_str::<Vec<momo_core::CompactItem>>(&engine.compact_json())
                {
                    print_compact_bar(&items);
                }
                if let Ok(groups) =
                    serde_json::from_str::<Vec<momo_core::PopupGroup>>(&engine.popup_json())
                {
                    print_popup_details(&groups);
                }
                std::thread::sleep(std::time::Duration::from_millis(interval));
                let _ = &topo;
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
                .get(2)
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
        "-h" | "--help" | "help" => {
            println!("Momo — Ultra-lightweight Rust system monitor for KDE Plasma 6");
            println!("\nUsage: momo <command> [args]");
            println!("  status           Show compact bar + detailed sensor summary (default)");
            println!("  watch [ms]       Live terminal monitor (default 1000 ms)");
            println!("  sensors          Dump discovered Linux hardware sensors as JSON");
            println!("  bench [iters]    Benchmark cold-start and steady-state latency");
            println!("  json             Output formatted compact & popup snapshot JSON");
        }
        other => {
            eprintln!("Unknown command: '{}'. Run 'momo --help' for usage.", other);
            std::process::exit(1);
        }
    }
}
