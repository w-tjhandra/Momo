#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod animation;
mod app;
mod bell;
mod chime;
mod companion;
mod focus;
mod idle;
mod insight;
mod instance;
mod mascot;
mod media;
mod notices;
mod peek;
mod persona;
mod platform;
mod smart;
mod startup;
mod theme;
mod tray;
mod visibility;

use app::MomoApp;
use eframe::egui;
use std::env;

fn app_icon(size: u32) -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/momo.png"))
        .expect("embedded Momo icon")
        .thumbnail(size, size)
        .into_rgba8();
    egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Momo App — Cross-platform standalone system monitor");
        println!("\nUsage: momo-app [options]");
        println!("  --minimized     Start hidden in the system tray");
        println!("  --floating      Start with a draggable Living Notch");
        println!("  --decorated     Show standard window title bar & borders");
        println!("  -h, --help      Show this help message");
        println!("\nConfig file: {}", momo_core::config_path().display());
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    if args == ["--print-desktop-entry"] {
        match env::current_exe().and_then(|p| startup::desktop(&p)) {
            Ok(entry) => print!("{entry}"),
            Err(e) => {
                eprintln!("Launcher: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let start_minimized = args.iter().any(|a| a == "--minimized");
    let force_floating = args.iter().any(|a| a == "--floating");
    let decorated = args.iter().any(|a| a == "--decorated");

    let _instance = match instance::claim() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            eprintln!("Momo is already running in this session.");
            return Ok(());
        }
        Err(e) => {
            eprintln!("Cannot lock Momo instance: {e}");
            std::process::exit(1);
        }
    };
    let config = momo_core::load_config();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Momo")
        .with_icon(app_icon(128))
        .with_inner_size([360.0, 44.0])
        .with_min_inner_size([64.0, 12.0])
        .with_decorations(decorated)
        .with_transparent(true)
        .with_taskbar(!config.widget_mode)
        .with_resizable(false);

    if config.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    if start_minimized {
        viewport = viewport.with_position(egui::pos2(-10_000.0, -10_000.0));
    }

    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        #[cfg(target_os = "linux")]
        event_loop_builder: Some(Box::new(|builder| {
            // Wayland toplevels have no absolute positioning. Prefer XWayland when available.
            use winit::platform::x11::EventLoopBuilderExtX11;
            if x11rb::connect(None).is_ok() {
                builder.with_x11();
            }
        })),
        ..Default::default()
    };

    eframe::run_native(
        "Momo",
        options,
        Box::new(move |cc| {
            Ok(Box::new(MomoApp::new(
                cc,
                start_minimized,
                force_floating,
                config,
            )))
        }),
    )
}
