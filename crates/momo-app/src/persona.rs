use crate::{animation::Face, mascot::Mood};
use eframe::egui::{self, vec2, Color32, Painter, Pos2, Shape, Stroke};
use momo_core::Persona;

#[allow(clippy::too_many_arguments)]
pub fn paint(
    p: &Painter,
    center: Pos2,
    size: f32,
    persona: Persona,
    mood: Mood,
    f: &Face,
    music: Option<f32>,
    time: f64,
) {
    match persona {
        Persona::Cute => crate::mascot::paint(p, center, size, f, music, time),
        Persona::Minimal => minimal(p, center, size / 32., mood),
        Persona::Cool => cool(p, center, size / 32., mood, f, music, time),
    }
}

const CYAN: Color32 = Color32::from_rgb(83, 233, 255);
const GLASS: Color32 = Color32::from_rgb(7, 17, 31);

fn light(mood: Mood) -> Color32 {
    match mood {
        Mood::Chill => CYAN,
        Mood::Busy => Color32::from_rgb(152, 186, 255),
        Mood::Hot(false) => Color32::from_rgb(255, 171, 71),
        Mood::Hot(true) => Color32::from_rgb(255, 93, 109),
        Mood::Low => Color32::from_rgb(255, 213, 92),
        Mood::Charging => Color32::from_rgb(88, 245, 176),
        Mood::Happy => Color32::from_rgb(255, 157, 225),
        Mood::Sleeping => Color32::from_rgb(190, 176, 255),
    }
}

// Keep motion inputs out of this path. A dark backing preserves contrast on light themes.
fn minimal(p: &Painter, center: Pos2, s: f32, mood: Mood) {
    let accent = light(mood);
    p.circle_filled(center, 15. * s, GLASS);
    p.circle_stroke(center, 12.6 * s, Stroke::new(2. * s, accent));
    let path: &[(f32, f32)] = match mood {
        Mood::Chill => &[
            (-8., 0.),
            (-4., 0.),
            (-2., -5.),
            (1., 5.),
            (4., 0.),
            (8., 0.),
        ],
        Mood::Busy => &[
            (-8., 2.),
            (-5., -4.),
            (-2., 4.),
            (2., -4.),
            (5., 4.),
            (8., -2.),
        ],
        Mood::Hot(false) => &[(-6., 3.), (0., -3.), (6., 3.)],
        Mood::Hot(true) => &[(-6., 6.), (0., 0.), (6., 6.)],
        Mood::Low => &[(-6., 3.), (6., 3.)],
        Mood::Charging => &[(2., -7.), (-4., 1.), (4., -1.), (-2., 7.)],
        Mood::Happy => &[(-6., 0.), (-2., 4.), (6., -4.)],
        Mood::Sleeping => &[(-4., -4.), (4., -4.), (-4., 4.), (4., 4.)],
    };
    let trace = |offset: f32| {
        p.add(Shape::line(
            path.iter()
                .map(|&(x, y)| center + vec2(x, y + offset) * s)
                .collect(),
            Stroke::new(2.2 * s, accent),
        ));
    };
    trace(0.);
    if mood == Mood::Hot(true) {
        trace(-6.);
    }
}

fn cool(p: &Painter, center: Pos2, s: f32, mood: Mood, f: &Face, music: Option<f32>, time: f64) {
    let asleep = mood == Mood::Sleeping;
    let beat = if matches!(mood, Mood::Chill | Mood::Busy | Mood::Happy) {
        music.unwrap_or_default().clamp(0., 1.)
    } else {
        0.
    };
    let sway = beat * ((time % 3600.) as f32 * 4.3).sin();
    let rotation = egui::emath::Rot2::from_angle(f.tilt.x + 0.14 * sway);
    let head = center + vec2(0., f.bounce.x * 1.6 + beat * 1.8 + f.sleep.x) * s;
    let at = |x, y| head + rotation * vec2(x, y) * s;
    let accent = light(mood);
    let stripe = |x, y, dx, dy, width: f32, color| {
        p.line_segment([at(x, y), at(dx, dy)], Stroke::new(width * s, color));
    };

    // Machined shell, inset glass and narrow illuminated side vents.
    let panel = |w: f32, h: f32, cut: f32, fill, rim| {
        let x = w - cut;
        let y = h - cut;
        let points = vec![
            at(-x, -h),
            at(x, -h),
            at(w, -y),
            at(w, y),
            at(x, h),
            at(-x, h),
            at(-w, y),
            at(-w, -y),
        ];
        p.add(Shape::convex_polygon(points, fill, Stroke::new(s, rim)));
    };
    panel(
        14.,
        10.5,
        5.,
        Color32::from_rgb(57, 72, 91),
        Color32::from_rgb(159, 182, 201),
    );
    panel(12., 7., 3.5, GLASS, Color32::from_rgb(22, 34, 49));
    stripe(-7., -9., 7., -9., 1., Color32::from_rgb(126, 149, 174));
    stripe(-3., 8.8, 3., 8.8, 1.4, accent);
    for side in [-1., 1.] {
        let vent = 2.4 + beat * 1.9;
        stripe(side * 14.5, -vent, side * 14.5, vent, 2., accent);
        let x = side * 5.4 + f.eyes[0].x;
        let y = f.eyes[1].x + f.tired.x;
        let shut = if asleep {
            1.
        } else {
            let wink = if side > 0. { f.wink.x } else { 0. };
            f.shut.max(wink).max(f.sleep.x).clamp(0., 1.)
        };
        let open = 1. - shut;
        let (slant, height) = match mood {
            Mood::Hot(true) => (-2., 2.4),
            Mood::Hot(false) | Mood::Busy => (-1.3, 2.8),
            Mood::Low => (1.4, 2.),
            Mood::Charging => (0., 5.),
            _ => (-0.35, 3.8),
        };
        let eye = if asleep { accent } else { CYAN };
        let width = 1.4 + open * (height - 1.4);
        let end = y + slant * open;
        let start = y - slant * open * 0.5;
        let a = x - side * 1.6;
        let b = x + side * 1.6;
        stripe(a, start, b, end, width + 2., eye.gamma_multiply(0.16));
        stripe(a, start, b, end, width, eye);
    }
    if mood == Mood::Charging {
        stripe(0.7, -3., -0.9, 0., 1.3, accent);
        stripe(-0.9, 0., 0.9, 0., 1.3, accent);
        stripe(0.9, 0., -0.7, 3., 1.3, accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(persona: Persona, mood: Mood, shut: f32, music: Option<f32>, time: f64) -> Vec<Shape> {
        let mut face = Face::default();
        face.shut = shut;
        let output = egui::Context::default().run(Default::default(), |ctx| {
            paint(
                &ctx.debug_painter(),
                egui::pos2(32., 32.),
                32.,
                persona,
                mood,
                &face,
                music,
                time,
            );
        });
        output.shapes.into_iter().map(|s| s.shape).collect()
    }

    #[test]
    fn minimal_is_distinct_per_mood_and_ignores_motion() {
        let mut seen = Vec::new();
        for mood in [
            Mood::Chill,
            Mood::Busy,
            Mood::Hot(false),
            Mood::Hot(true),
            Mood::Low,
            Mood::Charging,
            Mood::Sleeping,
            Mood::Happy,
        ] {
            let glyph = draw(Persona::Minimal, mood, 0., None, 0.);
            assert!(!glyph.is_empty());
            assert_eq!(glyph, draw(Persona::Minimal, mood, 1., Some(1.), 42.));
            assert!(!seen.contains(&glyph), "duplicate glyph: {mood:?}");
            seen.push(glyph);
        }
    }

    #[test]
    fn visor_reacts_to_blink_and_beat_but_sleeps_through_both() {
        let visor = |mood, shut, music| draw(Persona::Cool, mood, shut, music, 1.);
        let open = visor(Mood::Chill, 0., None);
        assert_ne!(open, visor(Mood::Chill, 1., None));
        assert_ne!(open, visor(Mood::Chill, 0., Some(1.)));
        assert_eq!(
            visor(Mood::Sleeping, 0., None),
            visor(Mood::Sleeping, 1., Some(1.))
        );
        let mut seen = vec![open];
        for mood in [
            Mood::Hot(false),
            Mood::Hot(true),
            Mood::Low,
            Mood::Charging,
            Mood::Sleeping,
        ] {
            let face = visor(mood, 0., None);
            assert!(!seen.contains(&face), "duplicate visor: {mood:?}");
            seen.push(face);
        }
    }
}
