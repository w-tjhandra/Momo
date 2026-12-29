#[derive(Default)]
pub struct Insight {
    last: Option<(String, bool)>,
    cleared: Option<f64>,
    pub load: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_event_expires_without_claiming_recovery() {
        let mut state = Insight::default();
        assert!(state.row(0.).is_none());
        state.record(1., Some(("CPU load".into(), false)));
        assert_eq!(state.row(1.), Some(("Warning", "CPU load")));
        state.record(2., Some(("GPU temp".into(), true)));
        assert_eq!(state.row(2.), Some(("Critical", "GPU temp")));
        state.record(3., None);
        state.record(7., None);
        assert_eq!(state.row(8.), Some(("Last alert", "GPU temp")));
        assert_eq!(state.row(9.), None);
    }
}

impl Insight {
    fn record(&mut self, now: f64, event: Option<(String, bool)>) {
        if event.is_some() {
            self.last = event;
            self.cleared = None;
        } else if self.last.is_some() {
            self.cleared.get_or_insert(now);
            if self.row(now).is_none() {
                *self = Self::default();
            }
        }
    }
    fn row(&self, now: f64) -> Option<(&'static str, &str)> {
        let (text, critical) = self.last.as_ref()?;
        let label = match self.cleared {
            Some(at) if now - at >= 6. => return None,
            Some(_) => "Last alert",
            None if *critical => "Critical",
            None => "Warning",
        };
        Some((label, text))
    }
}

impl Insight {
    pub fn sample(
        &mut self,
        now: f64,
        raw: &momo_core::RawSnapshot,
        cfg: &momo_core::EngineConfig,
    ) {
        let trigger = crate::mascot::alert(raw, cfg);
        self.load = trigger.is_some_and(|a| a.unit == "%");
        let event = trigger.map(|a| {
            let sensor = match a.gpu {
                Some(i) => format!("{} #{}", a.sensor, i + 1),
                None => a.sensor.to_owned(),
            };
            (
                format!(
                    "{sensor}   {:.1}{}   ·   limit {}{}",
                    a.value, a.unit, a.limit, a.unit
                ),
                a.critical,
            )
        });
        self.record(now, event);
    }
    pub fn draw(&self, ui: &mut eframe::egui::Ui) {
        use crate::theme;
        use eframe::egui::{self, vec2, Align2, Color32, Sense};
        let Some((label, detail)) = self.row(ui.input(|i| i.time)) else {
            return;
        };
        let accent = match label {
            "Critical" => Color32::from_rgb(255, 106, 122),
            "Warning" => theme::CHART[3],
            _ => theme::MUTED,
        };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 9, theme::BG.lerp_to_gamma(accent, 0.12));
        let start = r.left_center();
        p.circle_filled(start + vec2(13., 0.), 3., accent);
        p.text(
            start + vec2(24., 0.),
            Align2::LEFT_CENTER,
            label,
            theme::heading(13.),
            accent,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            detail.into(),
            theme::numeric(12.),
            theme::TEXT,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 116.).max(1.));
        let text = p.layout_job(job);
        p.galley(start + vec2(102., -text.size().y / 2.), text, theme::TEXT);
        resp.on_hover_text(format!("{detail}\nAdjust limits in Settings > Thresholds."));
    }
}
