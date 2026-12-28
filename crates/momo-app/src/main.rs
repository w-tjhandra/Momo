#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod tray;
mod win_taskbar;

use app::MomoApp;
use eframe::egui;
use std::env;

fn main() -> eframe::Result {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Momo App — Cross-platform standalone system monitor");
        println!("\nUsage: momo-app [options]");
        println!("  --minimized     Start hidden in the system tray");
        println!("  --floating      Use floating pill bar instead of Windows taskbar embed");
        println!("  --decorated     Show standard window title bar & borders");
        println!("  -h, --help      Show this help message");
        println!("\nConfig file: {}", momo_core::config_path().display());
        return Ok(());
    }

    let start_minimized = args.iter().any(|a| a == "--minimized");
    let force_floating = args.iter().any(|a| a == "--floating");
    let decorated = args.iter().any(|a| a == "--decorated");

    let config = momo_core::load_config();
    let taskbar_mode =
        cfg!(windows) && !force_floating && !decorated && config.windows_taskbar_embed;
    let start_hidden = start_minimized || taskbar_mode;

    // On Windows, eframe forces Frame 1 visible so hiding before Frame 1 breaks winit's
    // initial paint. Start off-screen instead, then hide cleanly right after Frame 1.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Momo")
        .with_inner_size([460.0, 38.0])
        .with_min_inner_size([220.0, 34.0])
        .with_decorations(decorated)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(true);

    if start_hidden {
        viewport = viewport.with_position(egui::pos2(-10_000.0, -10_000.0));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Momo",
        options,
        Box::new(move |cc| Ok(Box::new(MomoApp::new(cc, start_minimized, force_floating)))),
    )
}
