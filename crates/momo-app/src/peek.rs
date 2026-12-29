use crate::mascot::Mood;
use eframe::egui::{pos2, vec2, Color32, Painter, Rect, Stroke};

#[allow(clippy::too_many_arguments)]
pub fn paint(
    p: &Painter,
    rect: Rect,
    eyes: bool,
    mood: Mood,
    blink: f32,
    beat: Option<f32>,
    progress: Option<f32>,
    time: f64,
) {
    if !rect.is_positive() || !p.is_visible() {
        return;
    }
    let p = p.with_clip_rect(rect);
    let scale = (rect.width() / 64.0).min(rect.height() / 12.0).min(1.0);
    let beat = beat.unwrap_or_default().clamp(0.0, 1.0);
    let color = match mood {
        Mood::Hot(_) => Color32::from_rgb(255, 62, 72),
        _ => Color32::from_rgb(255, 202, 219),
    };
    let center = rect.center() - vec2(0.0, if progress.is_some() { scale } else { 0.0 });
    if eyes {
        let height = eye_height(blink, beat);
        let width = 3.0 + (3.0 - height).max(0.0) * 0.5;
        let sway = beat * (time * 4.3).sin() as f32;
        for x in [-6.5, 6.5] {
            let eye = Rect::from_center_size(
                center + vec2(x + sway, 0.0) * scale,
                vec2(width, height) * scale,
            );
            for (spread, alpha) in [(2.5, 0.07), (1.25, 0.16)] {
                p.rect_filled(
                    eye.expand(spread * scale),
                    5,
                    color.gamma_multiply(alpha * (1.0 + beat)),
                );
            }
            p.rect_filled(eye, 2, color);
        }
    } else {
        let half = vec2((11.0 + 3.0 * beat) * scale, 0.0);
        p.line_segment(
            [center - half, center + half],
            Stroke::new(1.5 * scale, color.gamma_multiply(0.7 + 0.3 * beat)),
        );
    }
    if let Some(progress) = progress {
        let width = 52.0 * scale;
        let length = elapsed(width, progress);
        if length > 0.0 {
            let start = pos2(center.x - width * 0.5, rect.center().y + 4.5 * scale);
            p.line_segment(
                [start, start + vec2(length, 0.0)],
                Stroke::new(scale, Color32::from_rgb(255, 175, 103)),
            );
        }
    }
}

fn eye_height(blink: f32, beat: f32) -> f32 {
    1.0 + (1.0 - blink.clamp(0.0, 1.0)) * (4.0 + 1.5 * beat)
}

fn elapsed(width: f32, progress: f32) -> f32 {
    width * progress.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_stays_inside_track() {
        assert_eq!(elapsed(52.0, 0.25), 13.0);
        assert_eq!(elapsed(32.0, -0.1), 0.0);
        assert_eq!(elapsed(32.0, 1.1), 32.0);
    }

    #[test]
    fn beat_lifts_open_eyes_but_never_reopens_a_blink() {
        let open = eye_height(0.0, 0.0);
        assert!(eye_height(0.0, 1.0) > open);
        assert!(eye_height(0.5, 0.0) < open);
        assert_eq!(eye_height(1.0, 1.0), 1.0);
    }
}
