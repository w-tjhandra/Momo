use momo_core::config::SmartMode::{self, *};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_returns_to_work_without_sticky_overrides() {
        assert_eq!(resolve(Auto, false, false), Work);
        assert_eq!(resolve(Auto, false, true), Battery);
        assert_eq!(resolve(Auto, true, true), Gaming);
        assert_eq!(resolve(Auto, true, false), Gaming);
        assert_eq!(resolve(Auto, false, false), Work);
        for mode in [Off, Work, Gaming, Presentation, Battery] {
            assert_eq!(resolve(mode, true, true), mode);
        }
    }
    #[test]
    fn privacy_and_power_are_separate() {
        assert!(!quiet(Work) && !quiet(Battery) && !quiet(Off));
        assert!(quiet(Presentation) && quiet(Gaming));
        assert!(saver(Battery) && saver(Gaming));
        assert!(!saver(Work) && !saver(Off));
    }
}

/// Compute temporary overrides, never write them into the user's sensor profile.
pub fn resolve(mode: SmartMode, fullscreen: bool, discharging: bool) -> SmartMode {
    match mode {
        Auto if fullscreen => Gaming,
        Auto if discharging => Battery,
        Auto => Work,
        manual => manual,
    }
}
pub fn quiet(mode: SmartMode) -> bool {
    matches!(mode, Gaming | Presentation)
}
pub fn saver(mode: SmartMode) -> bool {
    matches!(mode, Gaming | Battery)
}

pub fn controls(ui: &mut eframe::egui::Ui, mode: &mut SmartMode, discharging: bool) -> bool {
    use crate::theme;
    use eframe::egui::{self, RichText};
    let before = *mode;
    for row in [[Off, Auto, Work], [Gaming, Presentation, Battery]] {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
            for option in row {
                let selected = *mode == option;
                let color = if selected {
                    theme::CHART[0]
                } else {
                    theme::MUTED
                };
                let fill = if selected {
                    theme::BG.lerp_to_gamma(color, 0.16)
                } else {
                    theme::BG
                };
                let btn = egui::Button::new(
                    RichText::new(format!("{option:?}"))
                        .font(theme::heading(13.))
                        .color(color),
                )
                .fill(fill)
                .corner_radius(11);
                if ui.add_sized([w.max(1.), 28.], btn).clicked() {
                    *mode = option;
                }
            }
        });
    }
    let active = resolve(*mode, false, discharging);
    ui.add_space(3.);
    if *mode == Auto {
        ui.label(
            RichText::new(format!(
                "Active: {active:?}   ·   Fullscreen: Gaming   ·   Unplugged: Battery"
            ))
            .size(12.)
            .color(theme::CHART[0]),
        );
    }
    let desc = match active {
        Work => "Metrics only in the pill. No speech bubbles or hover expansion.",
        Battery => "Battery saver on. No music in the pill or speech bubbles.",
        Gaming => "Hide in fullscreen. No Momo banners, hover or chatter. Saver on.",
        Presentation => "Hide in fullscreen. No Momo banners, music, hover or chatter.",
        _ => "Use your settings as saved. Smart modes never edit saved profiles.",
    };
    ui.label(RichText::new(desc).color(theme::MUTED).size(12.));
    *mode != before
}
