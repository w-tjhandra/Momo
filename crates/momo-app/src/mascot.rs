use eframe::egui::{self, vec2, Color32, Shape, Stroke};
use momo_core::{EngineConfig, RawSnapshot};
use std::collections::VecDeque;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    #[default]
    Chill,
    Busy,
    Hot(bool),
    Low,
    Charging,
    Happy,
    Sleeping,
}
impl Mood {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chill => "Chill",
            Self::Busy => "Working hard",
            Self::Hot(false) => "Getting toasty!",
            Self::Hot(true) => "Too hot!",
            Self::Low => "Low battery",
            Self::Charging => "Charging!",
            Self::Sleeping => "Zzz...",
            Self::Happy => "Hello!",
        }
    }
}

#[derive(Copy, Debug, Clone, PartialEq)]
pub struct Alert {
    pub sensor: &'static str,
    pub value: f64,
    pub limit: f64,
    pub unit: &'static str,
    pub critical: bool,
    pub gpu: Option<usize>,
}

/// Rank by severity, then relative excess. Equal scores keep the first sensor checked.
pub fn alert(r: &RawSnapshot, c: &EngineConfig) -> Option<Alert> {
    let t = &c.thresholds;
    let mut best = None;
    let mut rank = None;
    let mut check = |sensor, reading: Option<f64>, warn: f64, crit: f64, unit, gpu| {
        let Some(value) = reading else { return };
        let critical = value >= crit;
        if critical || value >= warn {
            let limit = if critical { crit } else { warn };
            let excess = (value - limit) / limit.abs().max(f64::MIN_POSITIVE);
            let score = Some((critical, excess));
            if score > rank {
                rank = score;
                best = Some(Alert {
                    sensor,
                    value,
                    limit,
                    unit,
                    critical,
                    gpu,
                });
            }
        }
    };
    check(
        "CPU load",
        Some(r.cpu.usage_pct),
        t.cpu_warn,
        t.cpu_crit,
        "%",
        None,
    );
    check(
        "CPU temp",
        r.cpu.temp_c,
        t.temp_warn,
        t.temp_crit,
        "°C",
        None,
    );
    check(
        "System temp",
        r.temps.primary_c,
        t.system_warn,
        t.system_crit,
        "°C",
        None,
    );
    for (i, g) in r.gpus.iter().enumerate() {
        check(
            "GPU temp",
            g.temp_c,
            t.gpu_temp_warn,
            t.gpu_temp_crit,
            "°C",
            Some(i),
        );
        check(
            "GPU load",
            g.usage_pct,
            t.gpu_warn,
            t.gpu_crit,
            "%",
            Some(i),
        );
    }
    best
}

pub fn classify(r: &RawSnapshot, c: &EngineConfig) -> Mood {
    if let Some(trigger) = alert(r, c) {
        Mood::Hot(trigger.critical)
    } else if r.battery.present
        && r.battery.status.eq_ignore_ascii_case("Discharging")
        && r.battery.capacity_pct < 20.
    {
        Mood::Low
    } else if r.cpu.usage_pct >= 40. {
        Mood::Busy
    } else {
        Mood::Chill
    }
}
#[derive(Default)]
pub struct Charge {
    previous: Option<bool>,
    until: f64,
}
impl Charge {
    pub fn active(&self, now: f64) -> bool {
        now < self.until
    }

    pub fn update(&mut self, charging: bool, now: f64) -> bool {
        if self.previous.replace(charging) == Some(false) && charging {
            self.until = now + 2.5;
        }
        if !charging {
            self.until = 0.;
        }
        self.active(now)
    }
}
#[derive(Default)]
pub struct History(pub VecDeque<(u64, [Option<f64>; 4])>);
impl History {
    pub fn record(&mut self, time: u64, data: [Option<f64>; 4]) {
        if self.0.back().is_some_and(|p| p.0 == time) {
            self.0.pop_back();
        }
        while self.0.front().is_some_and(|p| time >= p.0 + 60) {
            self.0.pop_front();
        }
        self.0.push_back((time, data));
    }
}

// Draw in local coordinates so head tilt moves all features together.
pub fn paint(
    p: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    f: &crate::animation::Face,
    music: Option<f32>,
    time: f64,
) {
    let t = (time % 3600.) as f32;
    let s = size / 32.;
    let sleep = f.sleep.x.clamp(0., 1.);
    let sneeze = f.sneeze.x.clamp(0., 1.);
    let breath =
        ((t * 2.1).sin() + 0.25 * (t * 3.8).sin()) * (1. - sleep) + sleep * (t * 1.45).sin() * 1.5;
    let press = f.bounce.x;
    let beat = music.unwrap_or_default().clamp(0., 1.);
    let sway = beat * (t * 4.3).sin();
    let head = center
        + vec2(
            sway * 1.45,
            breath * 0.72 + press * 2. + beat * 2.9 + sleep * 1.6 + sneeze * 2.8,
        ) * s;
    let rotation =
        egui::emath::Rot2::from_angle(f.tilt.x + sway * 0.21 + sleep * 0.12 - sneeze * 0.12);
    let at = |x: f32, y: f32| {
        head + rotation
            * vec2(
                x * (1. + press * 0.07),
                y * (1. - press * 0.12 + breath * 0.025),
            )
            * s
    };
    let ink = Color32::from_rgb(38, 25, 49);
    let heat = f.heat.x.clamp(0., 1.);
    let tired = f.tired.x.clamp(0., 1.);
    let joy = f.smile.x.clamp(0., 1.);
    let star = f.star.x.clamp(0., 1.);
    let yawn = f.yawn.x.clamp(0., 1.);
    let line = |pts: &[(f32, f32)], width: f32| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            Stroke::new(width * s, ink),
        ));
    };
    for side in [-1., 1.] {
        let ear = at(side * 9., -8.2 + f.ears.x * side * 1.6 - joy * 1.2);
        p.circle_filled(ear, 5.25 * s, Color32::from_rgb(255, 166, 191));
        p.circle_filled(ear, 3.1 * s, Color32::from_rgb(235, 126, 162));
    }
    let outline = (0..32)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 32.;
            let (y, x) = angle.sin_cos();
            let squircle = |v: f32| v.signum() * v.abs().powf(0.8);
            at(14.5 * squircle(x), 11.5 * squircle(y))
        })
        .collect();
    p.add(Shape::convex_polygon(
        outline,
        Color32::from_rgb(255, (218. - 40. * tired) as u8, (225. - 52. * tired) as u8),
        Stroke::NONE,
    ));
    let look = vec2(f.eyes[0].x, f.eyes[1].x) * 1.15 * s;
    for side in [-1., 1.] {
        let x = side * 6.;
        let eye = at(x, -1.);
        p.add(egui::epaint::EllipseShape::filled(
            at(side * 10., 3.),
            vec2(2.65 + joy * 0.4, 1.75 + heat * 0.8) * s,
            Color32::from_rgb(255, (158. - 75. * heat) as u8, (181. - 95. * heat) as u8),
        ));
        let wink = if side > 0. {
            f.wink.x.clamp(0., 1.)
        } else {
            0.
        };
        let shut = joy
            .max(wink)
            .max(sleep)
            .max(sneeze)
            .max(heat)
            .max(tired)
            .max(f.shut)
            .max((beat * 1.35 - 0.22).max(0.) * (1. - star))
            .max(yawn)
            .max(press * 0.7)
            .clamp(0., 1.);
        let open = (1. - shut) * (1. - star);
        if open > 0.06 {
            p.add(egui::epaint::EllipseShape::filled(
                eye,
                vec2(3.55, 3.55 * open) * s,
                Color32::WHITE,
            ));
            let pupil = eye + vec2(look.x, look.y * open);
            p.add(egui::epaint::EllipseShape::filled(
                pupil,
                vec2(2.6, 2.6 * open) * s,
                ink,
            ));
            p.circle_filled(
                pupil - vec2(0.7, 0.85 * open) * s,
                0.8 * s * open,
                Color32::WHITE,
            );
        }
        if shut > 0.05 {
            let rise = joy * 2.5 - tired * 1.4 - yawn - sleep * 1.45 + wink * 2.2 + beat * 1.3;
            line(
                &[
                    (x - 2.65 + heat * (side * 2. + 2.65), -1. - heat * 2.),
                    (x - heat * side * 2.4, -1. - rise),
                    (x + 2.65 + heat * (side * 2. - 2.65), -1. + heat * 2.),
                ],
                1.8 * shut,
            );
        }
        if f.focus.x > 0.05 {
            line(
                &[(x + side * 2., -6.), (x - side * 2., -4.4)],
                1.7 * f.focus.x,
            );
        }
        if star > 0.02 {
            for j in 0..5 {
                let angle = j as f32 * std::f32::consts::TAU / 5. + 0.18 * (t * 6.).sin();
                p.line_segment(
                    [
                        eye,
                        eye + vec2(angle.sin(), -angle.cos())
                            * (3.8 + 0.45 * (t * 8.).sin())
                            * s
                            * star,
                    ],
                    Stroke::new(2. * s * star, ink),
                );
            }
        }
    }
    let curve = 1.6 + joy * 0.8 - 3. * tired - heat * 2.5 - sleep + beat * 0.65 - sneeze * 3.;
    let mouth: Vec<_> = (-6..=6)
        .map(|i| {
            let u = i as f32 / 6.;
            (
                u * (3. + joy + heat),
                3.4 + curve * (1. - u * u) + heat * (u * 6.).cos(),
            )
        })
        .collect();
    if yawn < 0.95 {
        line(&mouth, 1.6 * (1. - yawn));
    }
    if yawn > 0.05 {
        p.add(egui::epaint::EllipseShape::filled(
            at(0., 4.4),
            vec2(2.2, 2.8) * s * yawn,
            ink,
        ));
    }
    if sleep > 0.05 {
        let drift = (t * 0.57).fract();
        let alpha = sleep * (std::f32::consts::PI * drift).sin();
        p.text(
            center + vec2(14. + drift * 3., -6. - 9. * drift) * s,
            egui::Align2::CENTER_CENTER,
            "z",
            crate::theme::heading(10. * s),
            crate::theme::CHART[1].linear_multiply(alpha),
        );
    }
    if music.is_some() {
        let band = (0..=22)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / 22.;
                at(15. * a.cos(), -14. * a.sin())
            })
            .collect();
        p.add(Shape::line(band, Stroke::new(2.5 * s, ink)));
        let tint = crate::theme::CHART[1].lerp_to_gamma(crate::theme::CHART[0], beat);
        for side in [-1., 1.] {
            let c = at(side * 14.6, 1.);
            p.add(egui::epaint::EllipseShape::filled(
                c,
                vec2(3.4, 5.9) * s,
                ink,
            ));
            p.add(egui::epaint::EllipseShape::filled(
                c + vec2(side * s, 0.),
                vec2(2.0, 4.3) * s,
                tint,
            ));
        }
    }
    if heat > 0.01 {
        let progress = (t * 0.72).fract();
        let y = -8. + 13. * progress * progress;
        let blue =
            Color32::LIGHT_BLUE.linear_multiply(heat * (progress * std::f32::consts::PI).sin());
        p.circle_filled(at(13., y), 2. * s, blue);
        p.add(Shape::convex_polygon(
            vec![at(11., y), at(13., y - 4.), at(15., y)],
            blue,
            Stroke::NONE,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alert_ignores_missing_readings_and_includes_exact_bounds() {
        let mut r = RawSnapshot::default();
        let c = EngineConfig::default();
        r.gpus.push(Default::default());
        assert_eq!(alert(&r, &c), None);
        for (limit, critical) in [
            (c.thresholds.cpu_warn, false),
            (c.thresholds.cpu_crit, true),
        ] {
            r.cpu.usage_pct = limit;
            assert_eq!(
                alert(&r, &c),
                Some(Alert {
                    sensor: "CPU load",
                    value: limit,
                    limit,
                    unit: "%",
                    critical,
                    gpu: None,
                })
            );
        }
    }

    #[test]
    fn alert_prioritizes_severity_then_relative_excess_then_first_sensor() {
        let mut r = RawSnapshot::default();
        let mut c = EngineConfig::default();
        c.thresholds.cpu_warn = 80.;
        c.thresholds.cpu_crit = 99.;
        c.thresholds.temp_warn = 40.;
        c.thresholds.temp_crit = 90.;
        r.cpu.usage_pct = 90.;
        r.cpu.temp_c = Some(46.);
        assert_eq!(alert(&r, &c).unwrap().sensor, "CPU temp");
        r.cpu.temp_c = Some(45.);
        assert_eq!(alert(&r, &c).unwrap().sensor, "CPU load");
        r.temps.primary_c = Some(c.thresholds.system_crit);
        let hot = alert(&r, &c).unwrap();
        assert_eq!(hot.sensor, "System temp");
        assert!(hot.critical);
    }

    #[test]
    fn alert_reports_zero_based_gpu_and_keeps_critical_over_warning() {
        let mut r = RawSnapshot::default();
        let c = EngineConfig::default();
        r.gpus.push(Default::default());
        r.gpus.push(Default::default());
        let limit = c.thresholds.gpu_temp_crit;
        r.gpus[1].temp_c = Some(limit);
        r.gpus[1].usage_pct = Some(c.thresholds.gpu_warn);
        assert_eq!(
            alert(&r, &c),
            Some(Alert {
                sensor: "GPU temp",
                value: limit,
                limit,
                unit: "°C",
                critical: true,
                gpu: Some(1),
            })
        );
        r.gpus[0].usage_pct = Some(c.thresholds.gpu_crit + 1.);
        let hot = alert(&r, &c).unwrap();
        assert_eq!((hot.sensor, hot.gpu, hot.unit), ("GPU load", Some(0), "%"));
    }

    #[test]
    fn moods_respect_thresholds() {
        let mut r = RawSnapshot::default();
        let mut c = EngineConfig::default();
        assert_eq!(classify(&r, &c), Mood::Chill);
        r.cpu.usage_pct = 40.;
        assert_eq!(classify(&r, &c), Mood::Busy);
        c.thresholds.cpu_warn = 45.;
        r.cpu.usage_pct = 45.;
        assert_eq!(classify(&r, &c), Mood::Hot(false));
        r.cpu.usage_pct = 0.;
        r.battery.present = true;
        r.battery.status = "Discharging".into();
        r.battery.capacity_pct = 19.;
        assert_eq!(classify(&r, &c), Mood::Low);
        r.gpus.push(Default::default());
        r.gpus[0].temp_c = Some(97.);
        assert_eq!(classify(&r, &c), Mood::Hot(true));
    }
    #[test]
    fn history_is_one_minute_not_frames() {
        let mut h = History::default();
        for t in 0..180 {
            h.record(t / 2, [Some(t as f64); 4]);
        }
        assert_eq!(h.0.len(), 60);
        assert_eq!(h.0.front().unwrap().0, 30);
        assert_eq!(h.0.back().unwrap().1[0], Some(179.));
        h.record(150, [None; 4]);
        assert_eq!(h.0.len(), 1);
    }
    #[test]
    fn charge_only_on_transition() {
        let mut pop = Charge::default();
        assert!(!pop.update(false, 0.));
        assert!(pop.update(true, 1.));
        assert!(pop.update(true, 3.49));
        assert!(!pop.update(true, 3.5));
        assert!(!Charge::default().update(true, 2.));
    }
}
