use std::time::{Duration, Instant};
#[derive(Default, Clone, Copy)]
enum State {
    #[default]
    Ready,
    Running(Instant),
    Paused(Duration),
    Done,
}
pub struct Focus {
    minutes: u32,
    state: State,
    pub sound: bool,
}
impl Default for Focus {
    fn default() -> Self {
        Self {
            minutes: 25,
            state: State::Ready,
            sound: true,
        }
    }
}
impl Focus {
    fn start(&mut self, t: Instant) {
        self.state =
            State::Running(t + Duration::from_secs(self.minutes.clamp(1, 180) as u64 * 60));
    }
    pub fn tick(&mut self, t: Instant) -> bool {
        if matches!(self.state, State::Running(end) if t>=end) {
            self.state = State::Done;
            return true;
        }
        false
    }
}
impl Focus {
    fn toggle(&mut self, t: Instant) {
        match self.state {
            State::Running(end) if t < end => self.state = State::Paused(end - t),
            State::Running(_) => {}
            State::Paused(left) => self.state = State::Running(t + left),
            _ => self.start(t),
        }
    }
    pub fn remaining(&self, t: Instant) -> Duration {
        match self.state {
            State::Running(end) => end.saturating_duration_since(t),
            State::Paused(left) => left,
            State::Ready => Duration::from_secs(self.minutes as u64 * 60),
            State::Done => Duration::ZERO,
        }
    }
    pub fn progress(&self, now: Instant) -> Option<f32> {
        self.active()
            .then(|| 1. - self.remaining(now).as_secs_f32() / (self.minutes as f32 * 60.))
    }
    pub fn reset(&mut self) {
        self.state = State::Ready;
    }
    pub fn active(&self) -> bool {
        !matches!(self.state, State::Ready)
    }
    pub fn done(&self) -> bool {
        matches!(self.state, State::Done)
    }
    pub fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }
}
impl Focus {
    fn label(&self, t: Instant) -> String {
        let left = self.remaining(t).as_nanos().div_ceil(1_000_000_000);
        format!("{:02}:{:02}", left / 60, left % 60)
    }
}

use crate::theme;
use eframe::egui::{self, vec2, RichText};
impl Focus {
    pub fn pill(&self, ui: &mut egui::Ui) {
        let color = theme::CHART[3];
        ui.add_space(12.);
        if self.done() {
            ui.label(
                RichText::new("Time’s up!")
                    .font(theme::heading(17.))
                    .color(color),
            );
            ui.add_space(7.);
            ui.label(
                RichText::new("Tap to dismiss")
                    .font(theme::heading(12.))
                    .color(theme::MUTED),
            );
        } else {
            ui.label(
                RichText::new(if self.running() { "Focus" } else { "Paused" })
                    .font(theme::heading(13.))
                    .color(color),
            );
            ui.add_space(5.);
            ui.label(
                RichText::new(self.label(Instant::now()))
                    .font(theme::numeric(16.))
                    .color(theme::TEXT),
            );
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let color = theme::CHART[3];
        ui.add_space(9.);
        egui::Frame::NONE
            .fill(theme::SURFACE)
            .corner_radius(18)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let caption = match self.state {
                        State::Ready => "Study or work",
                        State::Running(_) => "In focus",
                        State::Paused(_) => "Paused",
                        State::Done => "Time’s up! Take a break.",
                    };
                    ui.label(
                        RichText::new(caption)
                            .font(theme::heading(15.))
                            .color(color),
                    );
                    ui.label(
                        RichText::new(self.label(now))
                            .font(theme::numeric(40.))
                            .color(theme::TEXT),
                    );
                    let progress =
                        1. - self.remaining(now).as_secs_f32() / (self.minutes as f32 * 60.);
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .fill(color)
                            .desired_width(266.)
                            .desired_height(4.),
                    );
                    ui.add_space(10.);
                    if !self.active() {
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 262.).max(0.) / 2.);
                            for m in [15, 25, 50] {
                                if ui
                                    .add_sized(
                                        [48., 26.],
                                        egui::Button::new(format!("{m}m"))
                                            .selected(m == self.minutes)
                                            .corner_radius(12),
                                    )
                                    .clicked()
                                {
                                    self.minutes = m;
                                }
                            }
                            ui.add_sized(
                                [84., 26.],
                                egui::DragValue::new(&mut self.minutes)
                                    .range(1..=180)
                                    .suffix(" min"),
                            )
                            .on_hover_text("Click to type or drag · 1–180 minutes");
                        });
                        ui.add_space(5.);
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(
                            (ui.available_width() - if self.active() { 220. } else { 120. })
                                .max(0.)
                                / 2.,
                        );
                        let action = match self.state {
                            State::Ready => "Start",
                            State::Running(_) => "Pause",
                            State::Paused(_) => "Resume",
                            State::Done => "Again",
                        };
                        let active = self.active();
                        if ui
                            .add_sized(
                                vec2(120., 33.),
                                egui::Button::new(
                                    RichText::new(action)
                                        .font(theme::heading(15.))
                                        .color(theme::BG),
                                )
                                .fill(color)
                                .corner_radius(16),
                            )
                            .clicked()
                        {
                            self.toggle(Instant::now());
                        }
                        if active
                            && ui
                                .add_sized(
                                    [92., 33.],
                                    egui::Button::new(if self.done() {
                                        "Dismiss"
                                    } else {
                                        "Reset"
                                    })
                                    .corner_radius(16),
                                )
                                .clicked()
                        {
                            self.reset();
                        }
                    });
                    if !self.done() {
                        ui.add_space(4.);
                        ui.checkbox(&mut self.sound, "Alarm sound");
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_alarm_even_after_delayed_frame() {
        let mut f = Focus::default();
        f.minutes = 1;
        let t = Instant::now();
        f.start(t);
        assert!(!f.tick(t + Duration::from_millis(59999)));
        assert!(f.tick(t + Duration::from_secs(64)));
        assert!(!f.tick(t + Duration::from_secs(65)));
    }
    #[test]
    fn pause_preserves_subseconds_and_reset_cancels() {
        let mut f = Focus::default();
        f.minutes = 1;
        let t = Instant::now();
        f.start(t);
        f.toggle(t + Duration::from_millis(10500));
        assert_eq!(
            f.remaining(t + Duration::from_secs(90)),
            Duration::from_millis(49500)
        );
        f.toggle(t + Duration::from_secs(100));
        assert!(!f.tick(t + Duration::from_secs(149)));
        assert!(f.tick(t + Duration::from_secs(150)));
        f.start(t);
        f.reset();
        assert!(!f.tick(t + Duration::from_secs(160)));
    }
    #[test]
    fn label_rounds_up_until_deadline() {
        let mut f = Focus::default();
        let t = Instant::now();
        f.start(t);
        assert_eq!(f.label(t + Duration::from_millis(1499999)), "00:01");
        assert_eq!(f.label(t), "25:00");
    }
}
