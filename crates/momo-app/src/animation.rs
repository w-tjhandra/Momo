//! Motion is presentation-only. All time values are monotonic seconds.
pub fn frame_ms(interacting: bool, animating: bool, mascot: bool, saver: bool) -> u64 {
    match (interacting, animating, mascot, saver) {
        (true, ..) => 16,
        (_, true, _, false) => 33,
        (_, true, _, true) => 50,
        (_, _, false, _) => 1000,
        (_, _, _, true) => 250,
        _ => 125,
    }
}

#[test]
fn phase9_idle_slows_without_throttling_input() {
    let idle = frame_ms(false, false, true, false);
    assert!(idle >= 100);
    assert!(frame_ms(false, false, true, true) > idle);
    assert_eq!(frame_ms(false, false, false, false), 1000);
    for saver in [false, true] {
        assert_eq!(frame_ms(true, true, true, saver), 16);
        assert!(frame_ms(false, true, true, saver) <= 50);
    }
}
#[derive(Default, Clone, Copy)]
pub struct Spring {
    pub x: f32,
    velocity: f32,
}
impl Spring {
    pub fn step(&mut self, target: f32, dt: f32, omega: f32, damping: f32) -> f32 {
        // Substep semi-implicit Euler so a slow compositor cannot destabilize the spring.
        let mut left = dt.clamp(0., 0.1);
        while left > 0. {
            let h = left.min(1. / 240.);
            self.velocity +=
                h * (omega * omega * (target - self.x) - 2. * damping * omega * self.velocity);
            self.x += h * self.velocity;
            left -= h;
        }
        if (self.x - target).abs() < 0.0001 && self.velocity.abs() < 0.002 {
            self.x = target;
            self.velocity = 0.;
        }
        self.x
    }
}
use crate::mascot::Mood;
use eframe::egui::{vec2, Vec2};

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn blend(old: Option<f64>, new: Option<f64>, p: f32) -> Option<f64> {
    new.map(|v| v + (old.unwrap_or(v) - v) * (1. - p as f64))
}
#[derive(Default)]
pub struct Motion {
    pub width: Spring,
    pub height: Spring,
    pub phase: f32,
    pub press: Spring,
    pub glow: Spring,
    pub face: Face,
    bars: [Option<Spring>; 4],
    pub dt: f32,
    pub accent: Option<eframe::egui::Color32>,
}
impl Motion {
    pub fn bar(&mut self, index: usize, value: Option<f32>, dt: f32) -> f32 {
        let Some(level) = value else {
            self.bars[index] = None;
            return 0.;
        };
        let track = self.bars[index].get_or_insert(Spring {
            x: level,
            velocity: 0.,
        });
        track.step(level, dt, 20., 0.83).clamp(0., 1.)
    }
    pub fn advance(&mut self, open: bool, dt: f32) {
        self.dt = dt;
        self.phase = (self.phase + dt * if open { 2.8 } else { -4.8 }).clamp(0., 1.);
    }
    pub fn fade(&self, delay: f32) -> f32 {
        smooth((self.phase - delay) / 0.34)
    }
    pub fn resize(&mut self, target: Vec2, dt: f32, down: bool) -> Vec2 {
        if self.width.x == 0. {
            self.width.x = target.x;
            self.height.x = target.y;
        }
        let compression = self.press.step(down as u8 as f32, dt, 46., 0.65);
        let opening = target.y > self.height.x;
        let w = self
            .width
            .step(target.x, dt, if opening { 31. } else { 34. }, 0.68);
        let h = self.height.step(
            target.y,
            dt,
            if opening { 22. } else { 32. },
            if opening { 0.78 } else { 0.95 },
        );
        vec2(w - 7. * compression, h - 3. * compression)
    }
}
#[derive(Default)]
pub struct Face {
    seed: u32,
    next_blink: f64,
    double: bool,
    next_idle: f64,
    idle: Vec2,
    pub shut: f32,
    pub eyes: [Spring; 2],
    pub tilt: Spring,
    pub ears: Spring,
    pub bounce: Spring,
    pub smile: Spring,
    pub heat: Spring,
    pub tired: Spring,
    pub star: Spring,
    pub focus: Spring,
    pub yawn: Spring,
    pub sleep: Spring,
    pub wink: Spring,
    pub sneeze: Spring,
    pub dancing: bool,
    pub night: bool,
    idle_action: u32,
    until: f64,
    pub active: bool,
}
impl Face {
    pub fn wake_ms(&self, now: f64, delay: u64) -> u64 {
        let until = self.next_blink.min(self.next_idle) - now;
        if until > 0. {
            delay.min((until * 1000.).ceil() as u64)
        } else {
            delay
        }
    }

    fn random(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed as f64 / u32::MAX as f64
    }
    pub fn tick(&mut self, now: f64, dt: f32, cursor: Option<Vec2>, mood: Mood, pressed: bool) {
        if self.next_blink == 0. {
            self.seed = now.to_bits() as u32;
            self.next_blink = now + 2. + self.random() * 4.;
            self.next_idle = now + 4.;
        }
        let age = (now - self.next_blink) as f32;
        self.shut = smooth(age / 0.07) * (1. - smooth((age - 0.08) / 0.12));
        if age >= 0.20 {
            self.double = !self.double && self.random() < 0.16;
            self.next_blink = now
                + if self.double {
                    0.105
                } else {
                    2. + self.random() * 5.
                };
        }
        if now >= self.next_idle {
            self.idle_action = (self.random() * 10.) as u32;
            self.idle = vec2(
                if self.random() < 0.5 { -0.95 } else { 0.95 },
                self.random() as f32 - 0.6,
            );
            self.until = now + 0.85 + self.random();
            self.next_idle = now + 7. + self.random() * 10.;
        }
        if cursor.is_some() {
            self.until = now;
            self.next_idle = self.next_idle.max(now + 3.);
        }
        let idle = now < self.until && mood == Mood::Chill && !self.dancing;
        let left = self.until - now;
        let look = cursor.map(|v| v / (v.length() + 18.)).unwrap_or(if idle {
            self.idle
        } else {
            Vec2::ZERO
        });
        self.eyes[0].step(look.x, dt, 27., 0.76);
        self.eyes[1].step(look.y, dt, 24., 0.78);
        self.tilt
            .step(look.x * if idle { 0.15 } else { 0.095 }, dt, 12., 0.73);
        let wiggle = if idle && self.idle_action >= 6 {
            ((self.until - now) as f32 * 14.).sin()
        } else {
            0.
        };
        self.ears.step(wiggle, dt, 33., 0.62);
        let mut changing = false;
        for (spring, on) in [
            (&mut self.smile, mood == Mood::Happy),
            (&mut self.heat, matches!(mood, Mood::Hot(_))),
            (&mut self.star, mood == Mood::Charging),
            (&mut self.focus, mood == Mood::Busy),
            (&mut self.tired, mood == Mood::Low),
            (&mut self.sleep, mood == Mood::Sleeping),
            (
                &mut self.wink,
                idle && self.idle_action == 4 && left < 0.55 && left > 0.22,
            ),
            (
                &mut self.sneeze,
                idle && self.idle_action == 5 && left < 0.38 && left > 0.20,
            ),
            (
                &mut self.yawn,
                idle && (self.idle_action == 9 || (self.night && self.idle_action == 2)),
            ),
        ] {
            let goal = on as u8 as f32;
            changing |= (spring.step(goal, dt, 22., 0.92) - goal).abs() > 0.01;
        }
        self.bounce.step(pressed as u8 as f32, dt, 36., 0.48);
        self.active =
            changing || idle || self.next_blink - now < 0.09 || self.bounce.velocity.abs() > 0.1;
    }
}

#[test]
fn phase9_saver_does_not_sleep_through_blink() {
    let mut face = Face::default();
    face.next_blink = 3.125;
    face.next_idle = 8.;
    face.tick(3., 0.05, None, Mood::Chill, false);
    assert!(face.wake_ms(3., 250) <= 125);
    assert_eq!(face.wake_ms(3., 16), 16);
}

pub fn reading(previous: Option<&str>, current: &str, mix: f32) -> String {
    if mix < 1. {
        for unit in ["%", "°C"] {
            if let (Some(from), Some(to)) = (
                previous.and_then(|v| v.strip_suffix(unit)),
                current.strip_suffix(unit),
            ) {
                if let (Ok(x), Ok(y)) = (from.parse::<f64>(), to.parse::<f64>()) {
                    let value = x + (y - x) * mix as f64;
                    return format!("{value:.0}{unit}");
                }
            }
        }
    }
    current.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_reverses_without_teleporting() {
        let mut x = Spring::default();
        for _ in 0..4 {
            x.step(1., 0.016, 25., 0.76);
        }
        let before = x.x;
        assert!(before > 0. && before < 1.);
        x.step(0., 0.001, 25., 0.76);
        assert!(x.x > before);
        for _ in 0..80 {
            x.step(0., 0.016, 25., 0.76);
        }
        assert!(x.x.abs() < 0.001);
    }
    #[test]
    fn spring_settles_after_dropped_frames() {
        let mut s = Spring::default();
        for _ in 0..20 {
            s.step(490., 0.14, 28., 0.8);
        }
        assert!((s.x - 490.).abs() < 0.01);
    }
}

#[cfg(test)]
mod transitions {
    use super::*;
    #[test]
    fn reveal_has_order_and_reverses() {
        let mut motion = Motion::default();
        for _ in 0..10 {
            motion.advance(true, 0.016);
        }
        assert!(motion.fade(0.) > motion.fade(0.5));
        let before = motion.phase;
        motion.advance(false, 0.016);
        assert!(motion.phase < before);
        for _ in 0..50 {
            motion.advance(false, 0.016);
        }
        assert_eq!(motion.phase, 0.);
    }
    #[test]
    fn counter_keeps_missing_data_missing() {
        assert_eq!(blend(Some(80.), None, 0.5), None);
        assert_eq!(blend(None, Some(20.), 0.), Some(20.));
        assert_eq!(blend(Some(10.), Some(90.), 0.5), Some(50.));
    }
    #[test]
    fn blink_is_smooth_and_bounded() {
        let mut face = Face::default();
        face.next_blink = 1.;
        face.tick(1.07, 0.016, None, Mood::Chill, false);
        assert!(face.shut > 0.8);
        face.tick(1.28, 0.016, None, Mood::Chill, false);
        assert_eq!(face.shut, 0.);
    }
}

#[test]
fn display_only_interpolates_like_units() {
    assert_eq!(reading(Some("10%"), "90%", 0.5), "50%");
    assert_eq!(reading(Some("10%"), "90°C", 0.5), "90°C");
    assert_eq!(reading(Some("10%"), "90%", 1.), "90%");
}
#[test]
fn release_of_press_returns_to_pill() {
    let mut m = Motion::default();
    let pill = vec2(328., 44.);
    for _ in 0..8 {
        m.resize(pill, 0.016, true);
    }
    assert!(m.press.x > 0.8);
    let mut last = Vec2::ZERO;
    for _ in 0..50 {
        last = m.resize(pill, 0.016, false);
    }
    assert_eq!(last.round(), pill);
}
#[test]
fn progress_settles_without_leaking_across_missing_samples() {
    let mut m = Motion::default();
    assert_eq!(m.bar(0, Some(0.8), 0.016), 0.8);
    assert!(m.bar(0, Some(0.1), 0.016) > 0.1);
    assert_eq!(m.bar(0, None, 0.016), 0.);
    assert_eq!(m.bar(0, Some(0.1), 0.016), 0.1);
}
#[cfg(test)]
#[test]
fn night_yawn_yields_to_music_and_alerts() {
    let mut f = Face {
        next_blink: 100.,
        next_idle: 100.,
        idle_action: 2,
        until: 8.,
        ..Default::default()
    };
    for i in 0..20 {
        f.tick(1. + i as f64 / 60., 0.016, None, Mood::Chill, false);
    }
    assert!(f.yawn.x < 0.05);
    f.night = true;
    for i in 0..20 {
        f.tick(2. + i as f64 / 60., 0.016, None, Mood::Chill, false);
    }
    assert!(f.yawn.x > 0.9);
    f.dancing = true;
    for i in 0..20 {
        f.tick(3. + i as f64 / 60., 0.016, None, Mood::Chill, false);
    }
    assert!(f.yawn.x < 0.05);
    f.dancing = false;
    for i in 0..20 {
        f.tick(4. + i as f64 / 60., 0.016, None, Mood::Hot(true), false);
    }
    assert!(f.yawn.x < 0.05 && f.heat.x > 0.9);
}
