#[cfg(test)]
use eframe::egui;
use eframe::egui::{vec2, Color32, Painter, Pos2};

/// Draw the ringing alarm in a `size` square. Time is in seconds.
pub fn paint(p: &Painter, center: Pos2, size: f32, time: f64) {
    let s = size / 40.;
    let tilt = shake(time);
    let (sin, cos) = tilt.sin_cos();
    let at = |x: f32, y: f32| center + vec2(x * cos - y * sin, x * sin + y * cos) * s;
    let ink = Color32::from_rgb(38, 25, 49);
    let gold = Color32::from_rgb(255, 201, 56);
    let honey = Color32::from_rgb(230, 132, 28);
    let ivory = Color32::from_rgb(255, 250, 223);
    let pink = Color32::from_rgb(255, 218, 225);
    let line = |a, b, w: f32, color: Color32| {
        p.line_segment([a, b], (w * s, color));
    };
    let disk = |x, y, r: f32, color| {
        p.circle_filled(at(x, y), r * s, color);
    };

    line(at(0., -9.), at(0., -13.), 2., ink);
    disk(0., -13., 2., ink);
    disk(0., -13., 1.2, gold);
    for side in [-1., 1.] {
        let pt = |x: f32, y| at(x * side, y);
        line(pt(6., 11.), pt(9., 16.), 3., ink);
        line(pt(8., -12.), pt(5., -6.), 2., ink);
        // Slanted bell cap and rolled lip.
        disk(8.5 * side, -11., 5.4, ink);
        disk(8.5 * side, -11., 4.1, gold);
        disk(8. * side, -13., 1.2, ivory);
        for (width, color) in [(3.5, ink), (1.4, honey)] {
            line(pt(4., -12.), pt(12.5, -7.), width, color);
        }
        let pulse = 10. * tilt * side;
        line(pt(14., -13.), pt(15.5 + pulse * 0.5, -15.), 1.7, gold);
        line(pt(15.5, -9.), pt(17.5, -9. + pulse), 1.6, gold);
    }
    disk(0., 2., 13.5, ink);
    disk(0., 2., 12.1, honey);
    disk(0., 1.3, 11.5, gold);
    disk(0., 2., 9.8, ink);
    disk(0., 2., 8.7, ivory);
    for (x, y) in [(0., -7.), (7., 0.), (0., 7.), (-7., 0.)] {
        disk(x, 2. + y, 0.85, honey);
    }
    line(at(-3.8, -1.), at(0., 2.), 2.1, ink);
    line(at(0., 2.), at(4., -2.8), 1.8, ink);
    disk(0., 2., 1.5, Color32::from_rgb(230, 77, 82));

    // Overlap both fills after outlining to join each thumb to its palm.
    for side in [-1., 1.] {
        for (edge, color) in [(1.2, ink), (0., pink)] {
            disk(side * 13., 7., 3.7 + edge, color);
            disk(side * 10.8, 4.6, 2.2 + edge, color);
        }
        disk(side * 14., 6., 1., ivory);
    }
}

#[test]
fn clock_fits_at_each_tilt() {
    let ctx = egui::Context::default();
    let center = egui::pos2(60., 60.);
    for size in [24., 34., 44.] {
        let bounds = egui::Rect::from_center_size(center, vec2(size, size));
        for frame in 0..20 {
            let output = ctx.run(Default::default(), |ctx| {
                paint(&ctx.debug_painter(), center, size, frame as f64 / 100.);
            });
            assert!(!output.shapes.is_empty());
            for shape in output.shapes {
                assert!(bounds.contains_rect(shape.shape.visual_bounding_rect()));
            }
        }
    }
}

fn shake(time: f64) -> f32 {
    0.14 * (time * std::f64::consts::TAU * 5.0).sin() as f32
}

#[test]
fn shake_reverses_and_stays_bounded() {
    assert_eq!(shake(0.0), 0.0);
    assert!(shake(0.05) > 0.12);
    assert!(shake(0.15) < -0.12);
    for frame in 0..1000 {
        assert!(shake(frame as f64 / 120.0).abs() <= 0.14);
    }
}
