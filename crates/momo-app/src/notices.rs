//! One ephemeral banner. Never copy notification titles, bodies or history.
use eframe::egui;
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};
#[derive(Default)]
pub struct Banner {
    pub title: String,
    pub count: u8,
    until: f64,
}
impl Banner {
    pub fn push(&mut self, title: &str, now: f64) {
        self.count = if self.active(now) {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.title = title
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(48)
            .collect();
        if self.title.is_empty() {
            self.title = "Desktop".into()
        }
        self.until = now + 3.5;
    }
    pub fn active(&self, now: f64) -> bool {
        self.count > 0 && now < self.until
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    pub fn paint(&self, ui: &mut egui::Ui, now: f64) {
        use crate::theme;
        let r = ui.available_rect_before_wrap();
        let p = ui.painter_at(r);
        let x = r.left() + 6.;
        let y = r.center().y;
        let left = egui::pos2(x, y - 11.);
        let mut job = egui::text::LayoutJob::simple_singleline(
            self.title.clone(),
            theme::heading(15.),
            theme::TEXT,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 66.).max(1.));
        let g = p.layout_job(job);
        p.galley(left - egui::vec2(0., 8.), g, theme::TEXT);
        let label = if self.count == 1 {
            "New notification".into()
        } else {
            format!("{} new notifications", self.count)
        };
        p.text(
            egui::pos2(x, y + 10.),
            egui::Align2::LEFT_CENTER,
            label,
            theme::heading(12.),
            theme::MUTED,
        );
        let center = egui::pos2(r.right() - 21., y);
        p.circle_filled(center, 15., theme::SURFACE);
        let angle = std::f32::consts::TAU * ((self.until - now) / 3.5).clamp(0., 1.) as f32;
        let points = (0..=40)
            .map(|i| {
                center
                    + egui::Vec2::angled(angle * i as f32 / 40. - std::f32::consts::FRAC_PI_2) * 14.
            })
            .collect();
        p.add(egui::Shape::line(
            points,
            egui::Stroke::new(2_f32, theme::PINK),
        ));
        for d in [-1., 1.] {
            let v = egui::vec2(4., 4. * d);
            p.line_segment(
                [center - v, center + v],
                egui::Stroke::new(1.5_f32, theme::TEXT),
            );
        }
    }
}
enum Event {
    Ready,
    New(String),
    Unavailable,
}
struct Sink {
    tx: SyncSender<Event>,
    ctx: egui::Context,
}
impl Sink {
    fn send(&self, e: Event) {
        if self.tx.try_send(e).is_ok() {
            self.ctx.request_repaint()
        }
    }
}
pub struct Feed {
    rx: Receiver<Event>,
    _stop: SyncSender<()>,
    pub status: &'static str,
}
impl Feed {
    pub fn start(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::sync_channel(12);
        let (stop, quit) = mpsc::sync_channel(1);
        let sink = Sink {
            tx,
            ctx: ctx.clone(),
        };
        #[cfg(windows)]
        let request = windows::UI::Notifications::Management::UserNotificationListener::Current()
            .and_then(|l| l.RequestAccessAsync());
        std::thread::spawn(move || {
            #[cfg(target_os = "linux")]
            let result = listen(&sink, quit);
            #[cfg(windows)]
            let result = request.and_then(|op| listen(&sink, quit, op));
            if result.is_err() {
                sink.send(Event::Unavailable)
            }
        });
        Self {
            rx,
            _stop: stop,
            status: "Connecting…",
        }
    }
    pub fn poll(&mut self, b: &mut Banner, now: f64, compact: bool) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Ready => self.status = "Listening · message text hidden",
                Event::Unavailable => self.status = "Unavailable · check desktop permissions",
                Event::New(name) if compact => b.push(&name, now),
                _ => {}
            }
        }
    }
}
#[cfg(target_os = "linux")]
fn listen(sink: &Sink, quit: Receiver<()>) -> Result<(), dbus::Error> {
    let bus = dbus::blocking::Connection::new_session()?;
    let rule="type='method_call',destination='org.freedesktop.Notifications',path='/org/freedesktop/Notifications',interface='org.freedesktop.Notifications',member='Notify'";
    let (): () = bus
        .with_proxy(
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            Duration::from_secs(2),
        )
        .method_call(
            "org.freedesktop.DBus.Monitoring",
            "BecomeMonitor",
            (vec![rule], 0u32),
        )?;
    sink.send(Event::Ready);
    while matches!(quit.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        if let Some(msg) = bus
            .channel()
            .blocking_pop_message(Duration::from_millis(350))?
        {
            if msg.member().as_deref() == Some("Notify")
                && msg.interface().as_deref() == Some("org.freedesktop.Notifications")
            {
                if let Some(name) = msg.get1::<&str>() {
                    sink.send(Event::New(name.chars().take(48).collect()));
                }
            }
        }
    }
    Ok(())
}
#[cfg(windows)]
fn listen(
    sink: &Sink,
    quit: Receiver<()>,
    request: windows::Foundation::IAsyncOperation<
        windows::UI::Notifications::Management::UserNotificationListenerAccessStatus,
    >,
) -> windows::core::Result<()> {
    use windows::{
        Foundation::TypedEventHandler,
        UI::Notifications::{
            Management::{
                UserNotificationListener as Listener,
                UserNotificationListenerAccessStatus as Status,
            },
            UserNotificationChangedEventArgs as Args, UserNotificationChangedKind as Kind,
        },
    };
    if request.get()? != Status::Allowed {
        sink.send(Event::Unavailable);
        return Ok(());
    }
    let listener = Listener::Current()?;
    let out = Sink {
        tx: sink.tx.clone(),
        ctx: sink.ctx.clone(),
    };
    let token = listener.NotificationChanged(&TypedEventHandler::<Listener, Args>::new(
        move |_, event| {
            if event
                .as_ref()
                .is_some_and(|e| e.ChangeKind().ok() == Some(Kind::Added))
            {
                out.send(Event::New("Windows".into()));
            }
            Ok(())
        },
    ))?;
    sink.send(Event::Ready);
    while quit.recv_timeout(Duration::from_secs(10)) == Err(mpsc::RecvTimeoutError::Timeout) {
        if listener.GetAccessStatus().ok() != Some(Status::Allowed) {
            sink.send(Event::Unavailable);
            break;
        }
    }
    listener.RemoveNotificationChanged(token)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn burst_is_bounded_and_expires() {
        let mut b = Banner::default();
        b.push("Calendar", 1.);
        b.push("Mail", 2.);
        assert_eq!(b.title, "Mail");
        assert_eq!(b.count, 2);
        assert!(b.active(4.));
        assert!(!b.active(6.));
        b.push("Next", 8.);
        assert_eq!(b.count, 1);
        b.clear();
        assert!(!b.active(8.1));
    }
    #[test]
    fn labels_are_short_and_single_line() {
        let mut b = Banner::default();
        b.push("   App\n\t", 1.);
        assert_eq!(b.title, "App");
        b.push(&"a".repeat(300), 2.);
        assert!(b.title.len() <= 48);
    }
}
