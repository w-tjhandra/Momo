use crate::{animation::smooth, mascot::Mood};
use eframe::egui::{self, vec2, Color32, FontFamily, FontId, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(13, 13, 18);
pub const SURFACE: Color32 = Color32::from_rgb(26, 26, 35);
pub const TEXT: Color32 = Color32::from_rgb(245, 243, 247);
pub const MUTED: Color32 = Color32::from_rgb(177, 174, 192);
pub const PINK: Color32 = Color32::from_rgb(255, 183, 204);
pub const CHART: [Color32; 4] = [
    Color32::from_rgb(130, 206, 255),
    Color32::from_rgb(190, 166, 255),
    Color32::from_rgb(125, 226, 188),
    Color32::from_rgb(255, 193, 132),
];

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("rounded".into()))
}
pub fn numeric(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("figures".into()))
}
pub fn install(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, family, bytes) in [
        (
            "Nunito",
            FontFamily::Proportional,
            include_bytes!("../fonts/Nunito550.ttf").as_slice(),
        ),
        (
            "Nunito bold",
            heading(18.).family,
            include_bytes!("../fonts/Nunito800.ttf").as_slice(),
        ),
        (
            "Manrope",
            numeric(13.).family,
            include_bytes!("../fonts/Manrope700.ttf").as_slice(),
        ),
    ] {
        defs.font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        let mut chain = vec![name.to_owned()];
        chain.extend(fallback.iter().cloned());
        defs.families.insert(family, chain);
    }
    ctx.set_fonts(defs);
    ctx.style_mut(|style| {
        let mut v = egui::Visuals::dark();
        v.window_fill = SURFACE;
        v.panel_fill = BG;
        v.widgets.noninteractive.fg_stroke.color = MUTED;
        v.widgets.noninteractive.bg_stroke.color = Color32::from_gray(48);
        v.widgets.inactive.weak_bg_fill = SURFACE;
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(46, 43, 57);
        v.selection.bg_fill = Color32::from_rgb(90, 56, 80);
        v.selection.stroke.color = PINK;
        v.widgets.inactive.fg_stroke.color = TEXT;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = egui::CornerRadius::same(7);
        }
        style.visuals = v;
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(13.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(13.));
    });
}

pub fn measure(ctx: &egui::Context, text: &str, font: FontId) -> Vec2 {
    ctx.fonts(|f| f.layout_no_wrap(text.to_owned(), font, TEXT).size())
}
// Same measurement for layout and painting; reserve three digits across telemetry changes.
pub fn slot(ctx: &egui::Context, value: &str) -> Vec2 {
    let exemplar = if value.ends_with('%') {
        "100%"
    } else if value.ends_with("°C") {
        "100°C"
    } else if value.len() == 5 && value.as_bytes()[2] == b':' {
        "00:00"
    } else {
        value
    };
    measure(ctx, exemplar, numeric(13.)).max(measure(ctx, value, numeric(13.)))
}
fn tone(mood: Mood) -> Color32 {
    match mood {
        Mood::Sleeping => CHART[1],
        Mood::Chill => CHART[2],
        Mood::Busy => CHART[0],
        Mood::Hot(false) => CHART[3],
        Mood::Hot(true) | Mood::Low => Color32::from_rgb(255, 113, 138),
        Mood::Happy => PINK,
        Mood::Charging => Color32::from_rgb(121, 230, 166),
    }
}
const TITLE_TRAVEL: f32 = 32.;
#[derive(Default)]
pub struct Title {
    current: Mood,
    previous: Mood,
    load: bool,
    previous_load: bool,
    changed: f64,
}
fn title_label(mood: Mood, load: bool) -> &'static str {
    match (mood, load) {
        (Mood::Hot(false), true) => "High load",
        (Mood::Hot(true), true) => "Critical load",
        _ => mood.label(),
    }
}
impl Title {
    pub fn update(&mut self, mood: Mood, now: f64, load: bool) {
        if mood != self.current || load != self.load {
            self.previous_load = self.load;
            self.load = load;
            self.previous = self.current;
            self.current = mood;
            self.changed = now;
        }
    }
    pub fn progress(&self, now: f64) -> f32 {
        smooth(((now - self.changed) / 0.24) as f32)
    }
    pub fn draw(&self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(vec2(180., 38.), egui::Sense::click_and_drag());
        let now = ui.input(|i| i.time);
        let p = self.progress(now);
        let tint = tone(self.previous).lerp_to_gamma(tone(self.current), p);
        let pen = ui.painter().with_clip_rect(rect);
        let origin = rect.left_center();
        if p < 1. {
            pen.text(
                origin - vec2(0., TITLE_TRAVEL * p),
                egui::Align2::LEFT_CENTER,
                title_label(self.previous, self.previous_load),
                heading(18.),
                tint.linear_multiply(1. - p),
            );
        }
        let bounce = if self.current == Mood::Charging {
            (p * std::f32::consts::PI).sin() * 5.
        } else {
            0.
        };
        let pulse = if self.current == Mood::Hot(true) {
            0.88 + 0.12 * (now as f32 * 4.).sin()
        } else {
            1.
        };
        pen.text(
            origin + vec2(0., TITLE_TRAVEL * (1. - p) - bounce),
            egui::Align2::LEFT_CENTER,
            title_label(self.current, self.load),
            heading(18.),
            tint.linear_multiply(p * pulse),
        );
        response
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Pin,
    Rescan,
    Monitor,
    Settings,
    Collapse,
    Star,
}
pub fn button(ui: &mut egui::Ui, icon: Action, selected: bool) -> bool {
    use Action::*;
    let hint = match icon {
        Pin if selected => "Unpin card",
        Pin => "Pin open",
        Rescan => "Rescan sensors",
        Monitor => "Open System Monitor / Task Manager",
        Settings => "Settings",
        Collapse => "Collapse",
        Star if selected => "Unpin metric",
        Star => "Pin metric",
    };
    let small = matches!(icon, Star);
    let (rect, r) = ui.allocate_exact_size(
        if small {
            vec2(24., 20.)
        } else {
            Vec2::splat(30.)
        },
        egui::Sense::click(),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    let p = ui.painter();
    let over = r.hovered() || r.has_focus();
    let c = rect.center();
    if !small || over {
        p.rect_filled(
            rect,
            9,
            if selected {
                Color32::from_rgb(73, 45, 64)
            } else if over {
                Color32::from_rgb(52, 49, 65)
            } else {
                SURFACE
            },
        );
    }
    let ink = if selected {
        PINK
    } else if over {
        TEXT
    } else if small {
        MUTED
    } else {
        Color32::from_gray(215)
    };
    let stroke = Stroke::new(1.45_f32, ink);
    let at = |x, y| c + vec2(x, y);
    let path = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        Pin => {
            path(&[
                (-4., -6.),
                (4., -6.),
                (3., -5.),
                (3., -1.),
                (5.5, 2.),
                (-5.5, 2.),
                (-3., -1.),
                (-3., -5.),
                (-4., -6.),
            ]);
            path(&[(0., 2.), (0., 7.)]);
        }
        Rescan => {
            p.add(egui::Shape::line(
                (0..=22)
                    .map(|j| {
                        let a = 0.22 + 5.47 * j as f32 / 22.;
                        at(6. * a.cos(), 6. * a.sin())
                    })
                    .collect(),
                stroke,
            ));
            path(&[(5., -7.), (5., -3.), (1., -3.)]);
        }
        Monitor => {
            p.rect_stroke(
                egui::Rect::from_center_size(c, vec2(15., 12.)),
                3,
                stroke,
                egui::StrokeKind::Middle,
            );
            path(&[
                (-5., 1.),
                (-3., 1.),
                (-1., -3.),
                (1., 3.),
                (3., 0.),
                (5., 0.),
            ]);
        }
        Settings => {
            p.circle_stroke(c, 5.4, stroke);
            p.circle_stroke(c, 2., stroke);
            for j in 0..8 {
                let v = egui::Vec2::angled(j as f32 * std::f32::consts::TAU / 8.);
                p.line_segment([c + v * 5., c + v * 7.5], Stroke::new(2.2_f32, ink));
            }
        }
        Collapse => path(&[(-5., 2.), (0., -3.), (5., 2.)]),
        Star => {
            let points: Vec<_> = (0..10)
                .map(|i| {
                    let angle = i as f32 * std::f32::consts::PI / 5.;
                    c + vec2(angle.sin(), -angle.cos()) * if i % 2 == 0 { 6.5 } else { 3.2 }
                })
                .collect();
            if selected {
                for j in 0..10 {
                    p.add(egui::Shape::convex_polygon(
                        vec![c, points[j], points[(j + 1) % 10]],
                        ink,
                        Stroke::NONE,
                    ));
                }
            }
            p.add(egui::Shape::closed_line(points, Stroke::new(1.1_f32, ink)));
        }
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_slots_are_stable_at_multiple_scales() {
        for scale in [1., 1.5, 2.] {
            let ctx = egui::Context::default();
            install(&ctx);
            ctx.set_pixels_per_point(scale);
            let _ = ctx.run(Default::default(), |ctx| {
                for values in [
                    ["1%", "88%", "100%"],
                    ["9°C", "77°C", "100°C"],
                    ["11:11", "08:58", "20:00"],
                ] {
                    let sizes = values.map(|v| slot(ctx, v));
                    assert_eq!(sizes[0], sizes[1]);
                    assert_eq!(sizes[1], sizes[2]);
                    for v in values {
                        assert!(measure(ctx, v, numeric(13.)).x <= sizes[0].x);
                    }
                }
                for mood in [
                    Mood::Hot(false),
                    Mood::Hot(true),
                    Mood::Low,
                    Mood::Charging,
                    Mood::Busy,
                    Mood::Chill,
                    Mood::Happy,
                ] {
                    let size = measure(ctx, mood.label(), heading(18.));
                    assert!(size.x < 180.);
                    assert!(TITLE_TRAVEL - 5. >= size.y, "overlap: {size:?}");
                }
            });
        }
    }
    #[test]
    fn utilization_is_not_temperature() {
        assert_eq!(title_label(Mood::Hot(false), true), "High load");
        assert_eq!(title_label(Mood::Hot(true), true), "Critical load");
        assert_eq!(title_label(Mood::Hot(true), false), "Too hot!");
    }
    #[test]
    fn transitions_do_not_restart_on_repaint() {
        let mut t = Title::default();
        t.update(Mood::Busy, 1., false);
        t.update(Mood::Busy, 1.4, false);
        assert_eq!(t.progress(1.4), 1.);
        t.update(Mood::Hot(false), 2., false);
        assert_eq!(t.previous, Mood::Busy);
        assert_eq!(t.progress(2.), 0.);
        assert!(t.progress(2.12) > 0.);
    }
}
