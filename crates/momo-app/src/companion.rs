//! Contextual reactions are presentation only. Do not mask hardware warnings.
use crate::{animation::smooth, mascot::Mood, theme};
use eframe::egui::{self, vec2, Align2, Shape};
pub fn resolve(base: Mood, idle: bool, music: bool, charging: bool, pet: bool) -> Mood {
    match base {
        Mood::Hot(_) | Mood::Low => base,
        _ if charging => Mood::Charging,
        _ if pet => Mood::Happy,
        Mood::Chill if idle && !music => Mood::Sleeping,
        _ => base,
    }
}
#[derive(Default)]
pub struct Companion {
    previous: Option<(Mood, bool, bool)>,
    phrase: Option<(&'static str, f64)>,
    cooldown: f64,
    pet_at: Option<f64>,
}
impl Companion {
    pub fn pet(&mut self, now: f64) {
        self.pet_at = Some(now);
        self.phrase = Some(("More pets!", now));
        self.cooldown = self.cooldown.max(now + 45.);
    }
    pub fn happy(&self, now: f64) -> bool {
        self.pet_at.is_some_and(|t| now - t < 1.15)
    }
    pub fn observe(&mut self, now: f64, mood: Mood, playing: bool, night: bool) {
        let old = self.previous.replace((mood, playing, night));
        let (last, was_playing, was_night) = old.unwrap_or((Mood::Chill, false, false));
        if last != mood
            && (matches!(last, Mood::Sleeping | Mood::Hot(_) | Mood::Low | Mood::Busy)
                || matches!(mood, Mood::Hot(_) | Mood::Low))
        {
            self.phrase = None;
        }
        if was_playing && !playing && self.phrase.is_some_and(|(s, _)| s == "That's my jam!") {
            self.phrase = None;
        }
        if now < self.cooldown {
            return;
        }
        let message = match mood {
            Mood::Hot(_) if !matches!(last, Mood::Hot(_)) => "Getting toasty!",
            Mood::Low if last != mood => "Feed me, please.",
            Mood::Sleeping if last != mood => "Zzz...",
            Mood::Charging if last != mood => "Yummy!",
            Mood::Busy if last != mood => "Working hard!",
            Mood::Chill if playing && !was_playing => "That's my jam!",
            Mood::Chill if night && !was_night && old.is_some() => "Still awake?",
            _ => return,
        };
        self.phrase = Some((message, now));
        self.cooldown = now + 60.;
    }
    pub fn bubble(&self, now: f64) -> Option<(&'static str, f32)> {
        let (text, start) = self.phrase?;
        let age = (now - start) as f32;
        (age < 2.6).then(|| (text, smooth(age / 0.22) * smooth((2.6 - age) / 0.32)))
    }
    pub fn hearts(&self, p: &egui::Painter, center: egui::Pos2, now: f64) {
        let Some(start) = self.pet_at else {
            return;
        };
        for (n, sign) in [-1., 1., -1.].into_iter().enumerate() {
            let age = ((now - start) as f32 - n as f32 * 0.13) / 0.77;
            if !(0.0..1.).contains(&age) {
                continue;
            }
            let c = center + vec2(sign * (14. + 4. * age), 5. - 19. * age);
            let r = 1.9 * smooth(age / 0.2);
            let color = theme::PINK.linear_multiply(smooth((1. - age) / 0.35));
            for side in [-1., 1.] {
                p.circle_filled(c + vec2(side * r * 0.86, 0.), r, color);
            }
            p.add(Shape::convex_polygon(
                vec![
                    c + vec2(-1.75 * r, 0.3 * r),
                    c + vec2(1.75 * r, 0.3 * r),
                    c + vec2(0., 2.4 * r),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
}
pub fn speech(ui: &mut egui::Ui, text: &str, alpha: f32, width: f32) {
    if width < 8. {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(width - 4., 23.), egui::Sense::hover());
    let p = ui.painter_at(r);
    let bg = egui::Color32::from_rgb(59, 40, 61).linear_multiply(alpha);
    p.rect_filled(r.shrink2(vec2(3., 0.)), 10., bg);
    let tip = r.left_center();
    p.add(Shape::convex_polygon(
        vec![tip, tip + vec2(5., -4.), tip + vec2(5., 4.)],
        bg,
        egui::Stroke::NONE,
    ));
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        theme::heading(12.),
        theme::PINK.linear_multiply(alpha),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sleep_only_when_idle_and_calm() {
        let idle = |base, playing| resolve(base, true, playing, false, false);
        assert_eq!(idle(Mood::Chill, false), Mood::Sleeping);
        assert_eq!(idle(Mood::Chill, true), Mood::Chill);
        assert_eq!(
            resolve(Mood::Chill, false, false, false, false),
            Mood::Chill
        );
        assert_eq!(resolve(Mood::Chill, true, false, false, true), Mood::Happy);
        for base in [Mood::Hot(true), Mood::Hot(false), Mood::Low] {
            assert_eq!(resolve(base, true, true, true, true), base);
        }
    }
    #[test]
    fn chatter_is_edge_triggered_and_rate_limited() {
        let mut c = Companion::default();
        c.observe(0., Mood::Chill, false, false);
        assert!(c.bubble(0.5).is_none());
        c.observe(2., Mood::Chill, true, false);
        assert!(c.bubble(2.5).is_some());
        c.observe(6., Mood::Chill, false, false);
        c.observe(7., Mood::Chill, true, false);
        assert!(c.bubble(7.5).is_none());
        c.observe(65., Mood::Chill, true, false);
        assert!(c.bubble(65.5).is_none());
        c.observe(70., Mood::Sleeping, false, false);
        assert!(c.bubble(70.5).is_some());
        c.observe(71., Mood::Chill, false, false);
        assert!(c.bubble(71.1).is_none());
    }
}
