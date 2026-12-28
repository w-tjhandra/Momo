use crate::theme;
use eframe::egui::{self, pos2, vec2, Stroke};
use std::{
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
#[path = "media/linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "media/windows.rs"]
mod platform;

fn timestamp(s: &str) -> Option<u64> {
    let (min, rest) = s.split_once(':')?;
    let (sec, frac) = rest.split_once('.').unwrap_or((rest, ""));
    if frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sec = sec.parse::<u32>().ok()?;
    if sec >= 60 {
        return None;
    }
    Some(
        min.parse::<u32>().ok()? as u64 * 60000
            + sec as u64 * 1000
            + frac.parse::<u64>().unwrap_or(0) * 10u64.pow(3 - frac.len() as u32),
    )
}
fn parse(text: &str) -> Vec<(u64, String)> {
    let mut lines = vec![];
    for mut s in text.trim_start_matches('\u{feff}').lines() {
        let mut times = Vec::new();
        while let Some((tag, rest)) = s.strip_prefix('[').and_then(|t| t.split_once(']')) {
            let Some(t) = timestamp(tag) else { break };
            times.push(t);
            s = rest;
        }
        let text: String = s.trim().chars().take(256).collect();
        for t in times {
            lines.push((t, text.clone()));
        }
    }
    lines.sort_by_key(|v| v.0);
    lines
}
fn context(lines: &[(u64, String)], ms: u64) -> [&str; 3] {
    let i = lines.partition_point(|v| v.0 <= ms);
    let at = |idx: usize| lines.get(idx).map_or("", |v| v.1.as_str());
    [
        i.checked_sub(2).map_or("", at),
        line(lines, ms).unwrap_or(""),
        at(i),
    ]
}
fn line(lines: &[(u64, String)], ms: u64) -> Option<&str> {
    let i = lines.partition_point(|v| v.0 <= ms);
    let s = lines.get(i.checked_sub(1)?)?.1.as_str();
    (!s.is_empty()).then_some(s)
}
use std::ops::Range;
type Word = (u64, Range<usize>);
// Enhanced LRC uses absolute timestamps and UTF-8 byte boundaries.
fn words(mut input: &str) -> (String, Vec<Word>) {
    let mut clean = String::new();
    let mut tags = Vec::new();
    while let Some((prefix, rest)) = input.split_once('<') {
        clean.push_str(prefix);
        if let Some((ms, suffix)) = rest
            .split_once('>')
            .and_then(|(tag, s)| Some((timestamp(tag)?, s)))
        {
            tags.push((ms, clean.len()));
            input = suffix;
        } else {
            clean.push('<');
            input = rest;
        }
    }
    clean.push_str(input);
    let cues = tags
        .iter()
        .enumerate()
        .map(|(i, &(t, b))| (t, b..tags.get(i + 1).map_or(clean.len(), |v| v.1)))
        .collect();
    (clean, cues)
}
fn highlight(tags: &[Word], ms: u64) -> Option<Range<usize>> {
    tags.iter()
        .rev()
        .find(|v| v.0 <= ms)
        .map(|v| v.1.clone())
        .filter(|r| !r.is_empty())
}
fn clock_ms(ms: u64, offset: i32) -> Option<u64> {
    ms.checked_add_signed(offset.clamp(-5000, 5000) as i64)
}
fn slide(elapsed: u64) -> f32 {
    (1. - elapsed as f32 / 260.).max(0.).powi(3)
}
fn karaoke(ui: &mut egui::Ui, lines: &[(u64, String)], time: Option<u64>, playing: bool) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.), egui::Sense::hover());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 12., theme::SURFACE);
    let ms = time.unwrap_or_default();
    let i = if time.is_some() {
        lines.partition_point(|v| v.0 <= ms)
    } else {
        0
    };
    let shift = if i > 0 {
        slide(ms - lines[i - 1].0)
    } else {
        0.
    };
    if playing && shift > 0. {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    let [prev, current, next] = if time.is_some() {
        context(lines, ms)
    } else {
        ["", "", lines[0].1.as_str()]
    };
    let older = i.checked_sub(3).map_or("", |k| lines[k].1.as_str());
    for (n, raw) in [older, prev, current, next].into_iter().enumerate() {
        if raw.is_empty() {
            continue;
        }
        let distance = n as f32 - 2. + shift;
        let focus = (1. - distance.abs()).max(0.);
        let (text, tags) = words(raw);
        let font = theme::heading(13. + 3. * focus);
        let color = egui::Color32::from(egui::lerp(
            egui::Rgba::from(theme::MUTED)..=egui::Rgba::from(if tags.is_empty() {
                theme::PINK
            } else {
                theme::TEXT
            }),
            focus,
        ))
        .gamma_multiply((2. - distance.abs()).clamp(0., 1.));
        let mut job = egui::text::LayoutJob::simple_singleline(text.clone(), font, color);
        if let Some(range) = highlight(&tags, ms).filter(|_| n == 2) {
            let normal = job.sections[0].format.clone();
            job.sections.clear();
            for (r, col) in [
                (0..range.start, color),
                (range.clone(), theme::PINK),
                (range.end..text.len(), color),
            ] {
                if !r.is_empty() {
                    job.sections.push(egui::text::LayoutSection {
                        leading_space: 0.,
                        byte_range: r,
                        format: egui::TextFormat {
                            color: col,
                            ..normal.clone()
                        },
                    });
                }
            }
        }
        job.wrap = egui::text::TextWrapping::truncate_at_width((area.width() - 24.).max(1.));
        let g = painter.layout_job(job);
        let rect = egui::Rect::from_center_size(area.center() + vec2(0., distance * 27.), g.size());
        if g.elided {
            ui.interact(rect, ui.id().with(("verse", n)), egui::Sense::hover())
                .on_hover_text(text);
        }
        use egui::emath::GuiRounding;
        painter.galley(
            rect.min.round_to_pixels(painter.pixels_per_point()),
            g,
            color,
        );
    }
}
fn filename(artist: &str, title: &str) -> String {
    let stem = if artist.is_empty() {
        title.to_owned()
    } else {
        format!("{artist} - {title}")
    };
    format!(
        "{}.lrc",
        stem.replace(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c), "_")
    )
}
use std::{
    fs,
    path::{Path, PathBuf},
};
fn key(s: &str) -> String {
    let mut s = s.trim().to_lowercase();
    for suffix in [
        "official music video",
        "official video",
        "official audio",
        "lyrics",
        "lyric video",
        "audio",
    ] {
        for tag in [format!("({suffix})"), format!("[{suffix}]")] {
            if let Some(body) = s.strip_suffix(&tag) {
                s = body.trim_end().to_owned();
            }
        }
    }
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}
fn resolve(dir: &Path, artist: &str, title: &str) -> Option<PathBuf> {
    if title.trim().is_empty() {
        return None;
    }
    let exact = dir.join(filename(artist, title));
    if fs::symlink_metadata(&exact).is_ok_and(|m| m.is_file()) {
        return Some(exact);
    }
    let artist = key(artist.strip_suffix(" - Topic").unwrap_or(artist));
    let normalized = title.replace(['—', '–'], "-");
    let title = key(normalized
        .split_once(" - ")
        .filter(|(a, _)| key(a) == artist)
        .map_or(&normalized[..], |(_, t)| t));
    if title.is_empty() {
        return None;
    }
    let mut found = None;
    for item in fs::read_dir(dir).ok()?.flatten() {
        let path = item.path();
        if !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("lrc"))
            || !item.file_type().is_ok_and(|v| v.is_file())
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let stem = stem.replace(['—', '–'], "-");
        let (a, t) = stem.split_once(" - ").unwrap_or(("", &stem));
        if key(a) == artist && key(t) == title {
            if found.is_some() {
                return None;
            }
            found = Some(path);
        }
    }
    found
}
fn lyrics(path: &Path) -> Vec<(u64, String)> {
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 262144) {
        return vec![];
    }
    std::fs::read_to_string(path)
        .map(|s| parse(&s))
        .unwrap_or_default()
}
#[derive(Clone, Copy)]
enum Action {
    Volume(i8),
    Seek(u64),
    Previous,
    Toggle,
    Next,
}
#[derive(Default)]
struct Track {
    seekable: bool,
    #[cfg(target_os = "linux")]
    art_url: String,
    source: String,
    title: String,
    artist: String,
    playing: bool,
    position: Option<u64>,
    duration: u64,
}
#[derive(Default)]
struct Display {
    cover: Option<Cover>,
    volume: Option<(Option<u8>, Instant)>,
    track: Track,
    lines: Vec<(u64, String)>,
    progress_ms: Option<u64>,
    levels: [f32; 24],
}
pub struct Media {
    tx: mpsc::SyncSender<(String, Action)>,
    state: Arc<Mutex<Display>>,
}
impl Media {
    pub fn start(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::sync_channel::<(String, Action)>(4);
        let state = Arc::new(Mutex::new(Display::default()));
        let out = state.clone();
        std::thread::spawn(move || {
            let mut player = platform::Player::default();
            let mut meter = None;
            let mut refresh = Instant::now();
            let mut started = refresh;
            let mut retry = refresh;
            let mut name = String::new();
            let mut lyric_stamp = None;
            let dir = momo_core::config_path().with_file_name("lyrics");
            let mut dir_stamp = None;
            let mut matched = None;
            let mut art_key = String::new();

            let mut playing = false;
            loop {
                let now = Instant::now();
                if now >= refresh {
                    let track = player.read().unwrap_or_default();
                    playing = track.playing;
                    let file = filename(&track.artist, &track.title);
                    let changed = name != file;
                    let modified = fs::metadata(&dir).and_then(|m| m.modified()).ok();
                    if changed || modified != dir_stamp {
                        matched = resolve(&dir, &track.artist, &track.title);
                        dir_stamp = modified;
                    }
                    let stamp = matched.as_ref().and_then(|p| {
                        fs::symlink_metadata(p)
                            .ok()
                            .filter(|m| m.is_file() && m.len() <= 262144)
                            .map(|m| (p.clone(), m.len(), m.modified().ok()))
                    });
                    let new_lines = (changed || stamp != lyric_stamp).then(|| {
                        stamp
                            .as_ref()
                            .map(|(p, _, _)| lyrics(p))
                            .unwrap_or_default()
                    });
                    lyric_stamp = stamp;
                    name = file;
                    let key = format!("{}:{}", track.source, name);
                    #[cfg(target_os = "linux")]
                    let key = key + &track.art_url;

                    let mut new_cover = None;
                    if art_key != key {
                        let art = if track.source.is_empty() {
                            None
                        } else {
                            let dir = momo_core::config_path().with_file_name("covers");
                            let stem = name.trim_end_matches(".lrc");
                            ["png", "jpg", "jpeg"]
                                .iter()
                                .find_map(|ext| read_art(&dir.join(format!("{stem}.{ext}"))))
                                .or_else(|| player.art(&track))
                                .and_then(|data| cover(&ctx, data))
                        };
                        new_cover = Some(art);
                        art_key = key;
                    }
                    started = Instant::now();
                    refresh = started + Duration::from_millis(if playing { 750 } else { 1500 });
                    if !playing {
                        meter = None;
                        retry = started;
                    }
                    let mut d = out.lock().unwrap();
                    if let Some(lines) = new_lines {
                        d.lines = lines;
                    }
                    if let Some(art) = new_cover {
                        d.cover = art;
                    }
                    d.progress_ms = track.position;
                    d.track = track;
                    if changed || !playing {
                        d.levels.fill(0.);
                    }
                }
                if playing && meter.is_none() && now >= retry {
                    meter = platform::Meter::open();
                    retry = now + Duration::from_secs(5);
                }
                let level = meter.as_mut().and_then(platform::Meter::peak);
                if level.is_none() {
                    meter = None;
                }
                {
                    let mut d = out.lock().unwrap();
                    if playing {
                        d.levels.rotate_left(1);
                        d.levels[23] = level.unwrap_or(0.).clamp(0., 1.).sqrt();
                    }
                    let elapsed = if playing {
                        started.elapsed().as_millis() as u64
                    } else {
                        0
                    };
                    d.progress_ms = d.track.position.map(|ms| ms.saturating_add(elapsed));
                }
                ctx.request_repaint();
                let wait = if playing {
                    Duration::from_millis(50)
                } else {
                    Duration::from_millis(1500)
                };
                match rx.recv_timeout(wait) {
                    Ok((_, Action::Volume(step))) => {
                        let v = platform::volume(step);
                        out.lock().unwrap().volume = Some((v, Instant::now()));
                        ctx.request_repaint();
                    }
                    Ok((source, action)) => {
                        player.control(&source, action);
                        refresh = Instant::now();
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {}
                }
            }
        });
        Self { tx, state }
    }
    pub fn music(&self) -> Option<f32> {
        let d = self.state.lock().unwrap();
        d.track.playing.then(|| pulse(&d.levels))
    }
    pub fn scroll(&self, ctx: &egui::Context) {
        let (delta, now) = ctx.input(|i| (i.raw_scroll_delta.y, i.time));
        if delta == 0. {
            return;
        }
        let id = egui::Id::new("volume-scroll");
        let step = ctx.data_mut(|data| {
            // Some X11 drivers report wheel events on both press and release.
            let (v, last, dir) = data.get_temp_mut_or_default::<(f32, f64, i8)>(id);
            if now - *last < 0.135 && delta.signum() as i8 == *dir {
                return 0;
            }
            if now - *last > 0.5 && *dir != 0 {
                *v = 0.;
                *dir = 0;
            }

            *v += delta.clamp(-24., 24.);
            if v.abs() >= 12. {
                let s = v.signum() as i8;
                *v = 0.;
                *last = now;
                *dir = s;
                s
            } else {
                0
            }
        });
        if step != 0 {
            let _ = self.tx.try_send((String::new(), Action::Volume(step)));
        }
    }
    pub fn compact(&self, ui: &mut egui::Ui) {
        let d = self.state.lock().unwrap();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), egui::Sense::hover());
        let y = r.center().y;
        let mut x = r.left() + 6.;
        if let Some(art) = &d.cover {
            art.paint(
                ui,
                egui::Rect::from_center_size(pos2(x + 12., y), vec2(24., 24.)),
            );
            x += 34.;
        }
        let p = ui.painter_at(r);
        let color = d.cover.as_ref().map_or(theme::CHART[1], |a| a.color);
        for (i, v) in d.levels[12..].iter().enumerate() {
            let px = r.right() - 4. - (11 - i) as f32 * 3.5;
            let h = 1.5 + v * 10.;
            p.line_segment(
                [pos2(px, y - h), pos2(px, y + h)],
                Stroke::new(2_f32, color.lerp_to_gamma(theme::PINK, *v)),
            );
        }
        let volume = d.volume_text();
        let text = volume.as_deref().unwrap_or(&d.track.title);
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.chars().take(120).collect(),
            theme::heading(14.),
            theme::TEXT,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((r.right() - x - 52.).max(1.));
        let g = p.layout_job(job);
        p.galley(pos2(x, y - g.size().y / 2.), g, theme::TEXT);
    }
    pub fn show(&self, ui: &mut egui::Ui, show_lyrics: &mut bool, offset: &mut i32) {
        let d = self.state.lock().unwrap();
        let t = &d.track;
        let tint = d.cover.as_ref().map_or(theme::CHART[1], |art| art.color);
        let (wave, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 76.), egui::Sense::hover());
        let p = ui.painter_at(wave);
        p.rect_filled(wave, 14., theme::SURFACE);
        let step = (wave.width() - 28.).max(1.) / 47.;
        for i in 0..48 {
            let j = i / 2;
            let level = if i % 2 == 0 {
                d.levels[j]
            } else {
                (d.levels[j] + d.levels[(j + 1).min(23)]) * 0.5
            };
            let h = 1.5 + level * 30.;
            let c = pos2(wave.left() + 14. + i as f32 * step, wave.center().y);
            p.rect_filled(
                egui::Rect::from_center_size(c, vec2(step * 0.56, h * 2.)),
                3.,
                tint.lerp_to_gamma(theme::PINK, i as f32 / 47.),
            );
        }
        if t.source.is_empty() {
            ui.add_space(8.);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Nothing playing")
                        .font(theme::heading(16.))
                        .color(theme::TEXT),
                );
                ui.label(
                    egui::RichText::new("Start playback in a supported player.")
                        .color(theme::MUTED),
                );
            });
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 50.), egui::Sense::hover());
        let p = ui.painter_at(rect);
        if ui.is_enabled() && ui.rect_contains_pointer(rect.union(wave)) {
            self.scroll(ui.ctx());
        }
        let mut x = rect.left() + 5.;
        if let Some(art) = &d.cover {
            art.paint(
                ui,
                egui::Rect::from_center_size(pos2(x + 20., rect.center().y), vec2(40., 40.)),
            );
            x += 52.;
        }
        let y = rect.center().y;
        let left = x + 3.;
        let right = rect.right() - 114.;
        if right <= left {
            return;
        }
        let clip = p.with_clip_rect(egui::Rect::from_min_max(
            pos2(left, rect.top()),
            pos2(right, rect.bottom()),
        ));
        let volume = d.volume_text();
        let label = if let Some(s) = volume.as_deref() {
            s
        } else if t.artist.is_empty() {
            if t.playing {
                "Playing"
            } else {
                "Paused"
            }
        } else {
            &t.artist
        };
        for (s, dy, font, color) in [
            (t.title.as_str(), -10., theme::heading(15.), theme::TEXT),
            (label, 10., egui::FontId::proportional(12.), theme::MUTED),
        ] {
            let mut job = egui::text::LayoutJob::simple_singleline(
                s.chars().take(180).collect(),
                font,
                color,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(right - left);
            let g = clip.layout_job(job);
            let h = g.size().y;
            clip.galley(pos2(left, y + dy - h / 2.), g, color);
        }
        for (i, (action, tip)) in [
            (Action::Previous, "Previous"),
            (Action::Toggle, if t.playing { "Pause" } else { "Play" }),
            (Action::Next, "Next"),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(rect.right() - 92. + i as f32 * 36., y);
            let r = egui::Rect::from_center_size(c, vec2(32., 32.));
            let resp = ui
                .interact(r, ui.id().with(("transport", i)), egui::Sense::click())
                .on_hover_text(tip);
            if resp.clicked() {
                let _ = self.tx.try_send((t.source.clone(), action));
            }
            let col = if i == 1 { theme::BG } else { theme::TEXT };
            if i == 1 || resp.hovered() {
                p.circle_filled(
                    c,
                    if resp.hovered() { 16. } else { 15. },
                    if i == 1 { theme::PINK } else { theme::SURFACE },
                );
            }
            if i == 1 && t.playing {
                for dx in [-3., 3.] {
                    p.line_segment(
                        [c + vec2(dx, -6.), c + vec2(dx, 6.)],
                        Stroke::new(3_f32, col),
                    );
                }
            } else {
                let dir = if i == 0 { -1. } else { 1. };
                p.add(egui::Shape::convex_polygon(
                    vec![
                        c + vec2(-5. * dir, -6.),
                        c + vec2(-5. * dir, 6.),
                        c + vec2(5. * dir, 0.),
                    ],
                    col,
                    Stroke::NONE,
                ));
                if i != 1 {
                    p.line_segment(
                        [c + vec2(6. * dir, -6.), c + vec2(6. * dir, 6.)],
                        Stroke::new(2_f32, col),
                    );
                }
            }
        }
        if let Some(ms) = d.progress_ms.filter(|_| t.duration > 0) {
            let (hit, response) = ui.allocate_exact_size(
                vec2(ui.available_width(), 14.),
                if t.seekable {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::hover()
                },
            );
            let bar = egui::Rect::from_center_size(hit.center(), vec2(hit.width(), 4.));
            let mut ratio = (ms as f32 / t.duration as f32).min(1.);
            if t.seekable && (response.hovered() || response.dragged() || response.drag_stopped()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .or_else(|| ui.input(|i| i.pointer.latest_pos()))
                {
                    let fraction = ((pos.x - hit.left()) / hit.width()).clamp(0., 1.);
                    let target = seek_ms(fraction, t.duration);
                    if response.dragged() {
                        ratio = fraction;
                    }
                    if response.clicked() || response.drag_stopped() {
                        let _ = self.tx.try_send((t.source.clone(), Action::Seek(target)));
                    }
                    response.on_hover_text(format!("{}:{:02}", target / 60000, target / 1000 % 60));
                }
            }
            let accent = d.cover.as_ref().map_or(theme::CHART[1], |a| a.color);
            ui.painter().rect_filled(bar, 2., theme::SURFACE);
            let mut filled = bar;
            filled.set_width(bar.width() * ratio);
            ui.painter().rect_filled(filled, 2., accent);
            if t.seekable {
                ui.painter()
                    .circle_filled(filled.right_center(), 4., accent);
            }
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.checkbox(show_lyrics, "Show Lyrics");
            if let Some(ms) = d.progress_ms.filter(|_| t.duration > 0) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let time = |v: u64| format!("{}:{:02}", v / 60000, v / 1000 % 60);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} / {}",
                            time(ms.min(t.duration)),
                            time(t.duration)
                        ))
                        .font(theme::numeric(12.))
                        .color(theme::MUTED),
                    );
                });
            }
        });
        if !*show_lyrics {
            return;
        }
        ui.add_space(5.);
        if let Some(ms) = d.progress_ms.filter(|_| !d.lines.is_empty()) {
            karaoke(ui, &d.lines, clock_ms(ms, *offset), t.playing);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Lyrics timing").color(theme::MUTED));
                if ui
                    .small_button("−")
                    .on_hover_text("Show lyrics 100 ms later")
                    .clicked()
                {
                    *offset = offset.saturating_sub(100).clamp(-5000, 5000);
                }
                ui.label(
                    egui::RichText::new(format!("{:+} ms", *offset)).font(theme::numeric(12.)),
                );
                if ui
                    .small_button("+")
                    .on_hover_text("Show lyrics 100 ms earlier")
                    .clicked()
                {
                    *offset = offset.saturating_add(100).clamp(-5000, 5000);
                }
                if ui.small_button("Reset").clicked() {
                    *offset = 0;
                }
            });
        } else {
            let path = momo_core::config_path()
                .with_file_name("lyrics")
                .join(filename(&t.artist, &t.title));
            let msg = if d.progress_ms.is_none() {
                "Player does not report playback position."
            } else {
                "No synced lyrics. Add a timed .lrc file:"
            };
            ui.label(egui::RichText::new(msg).color(theme::MUTED));
            if d.progress_ms.is_some() {
                ui.add(egui::Label::new(path.display().to_string()).truncate())
                    .on_hover_text(path.display().to_string());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synced_lines_seek_and_clear() {
        let l = parse("[00:03.120]second\n[00:01.5][00:05.00]first\n[00:04.00]\n[bad]oops");
        assert_eq!(line(&l, 1499), None);
        assert_eq!(line(&l, 1500), Some("first"));
        assert_eq!(line(&l, 3120), Some("second"));
        assert_eq!(line(&l, 4010), None);
        assert_eq!(line(&l, 5000), Some("first"));
        assert_eq!(line(&l, 1600), Some("first"));
    }
    #[test]
    fn metadata_cannot_escape_lyrics_directory() {
        assert_eq!(filename("A/B", "..\\Title"), "A_B - .._Title.lrc");
    }
}
fn seek_ms(ratio: f32, duration: u64) -> u64 {
    ((ratio.clamp(0., 1.) as f64 * duration as f64).round() as u64).min(duration.saturating_sub(1))
}
fn adjust(value: u8, step: i8) -> u8 {
    (value as i16 + 3 * step as i16).clamp(0, 100) as u8
}
// Derive a short impulse from peaks above the preceding 400 ms floor.
fn pulse(levels: &[f32; 24]) -> f32 {
    let floor = levels[12..20].iter().sum::<f32>() / 8.;
    levels[20..]
        .iter()
        .enumerate()
        .map(|(i, v)| ((v - floor - 0.06) * 2.8).clamp(0., 1.) * (i + 1) as f32 / 4.)
        .fold(0., f32::max)
}
const ART_LIMIT: u64 = 5 * 1024 * 1024;
fn read_art(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.is_file() || m.len() > ART_LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(ART_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}
struct Cover {
    image: egui::TextureHandle,
    color: egui::Color32,
}
fn cover(ctx: &egui::Context, bytes: Vec<u8>) -> Option<Cover> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(80 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .ok()?
        .resize_to_fill(96, 96, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut bins = [[0u32; 4]; 512];
    for pix in img.pixels() {
        let [r, g, b, a] = pix.0;
        if a < 128 {
            continue;
        }
        let bin =
            &mut bins[((r as usize >> 5) << 6) | ((g as usize >> 5) << 3) | (b as usize >> 5)];
        bin[0] += 1;
        bin[1] += r as u32;
        bin[2] += g as u32;
        bin[3] += b as u32;
    }
    let [n, r, g, b] = *bins.iter().max_by_key(|v| v[0])?;
    if n == 0 {
        return None;
    }
    let color = egui::Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8)
        .lerp_to_gamma(egui::Color32::WHITE, 0.22);
    let image = ctx.load_texture(
        "momo-cover",
        egui::ColorImage::from_rgba_unmultiplied([96, 96], &img),
        egui::TextureOptions::LINEAR,
    );
    Some(Cover { image, color })
}
impl Cover {
    fn paint(&self, ui: &egui::Ui, rect: egui::Rect) {
        for pad in [6., 4., 2.] {
            ui.painter()
                .rect_filled(rect.expand(pad), 10., self.color.linear_multiply(0.09));
        }
        egui::Image::new(&self.image)
            .corner_radius(7.)
            .paint_at(ui, rect);
    }
}
impl Display {
    fn volume_text(&self) -> Option<String> {
        let (v, at) = self.volume?;
        (at.elapsed() < Duration::from_millis(1250))
            .then(|| v.map_or_else(|| "Volume unavailable".into(), |n| format!("Volume  {n}%")))
    }
}

#[cfg(test)]
mod phase4 {
    use super::*;
    #[test]
    fn scrub_stays_inside_track() {
        assert_eq!(seek_ms(0.25, 60000), 15000);
        assert_eq!(seek_ms(-1., 60000), 0);
        assert_eq!(seek_ms(1.5, 60000), 59999);
    }
    #[test]
    fn volume_never_amplifies() {
        assert_eq!(adjust(99, 1), 100);
        assert_eq!(adjust(1, -1), 0);
        assert_eq!(adjust(40, 1), 43);
    }
    #[test]
    fn pulse_needs_a_rising_edge() {
        assert_eq!(pulse(&[0.5; 24]), 0.);
        let mut l = [0.; 24];
        l[23] = 0.65;
        assert!(pulse(&l) > 0.5);
    }
}
#[cfg(test)]
#[test]
fn lyric_context_follows_seeks_and_gaps() {
    let lines = parse("[00:01.00]a\n[00:02.00]b\n[00:03.00]c\n[00:04.00]");
    assert_eq!(context(&lines, 500), ["", "", "a"]);
    assert_eq!(context(&lines, 2500), ["a", "b", "c"]);
    assert_eq!(context(&lines, 4000), ["c", "", ""]);
    assert_eq!(context(&lines, 1000), ["", "a", "b"]);
}
#[test]
fn smart_match() {
    let dir = std::env::temp_dir().join(format!("momo-lrc-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let p = dir.join("MoMo — PULSE.LRC");
    std::fs::write(&p, "[00:00]A").unwrap();
    assert_eq!(
        resolve(&dir, "Momo", "Pulse (Official Audio)"),
        Some(p.clone())
    );
    assert_eq!(resolve(&dir, "Other", "Pulse"), None);
    assert_eq!(
        resolve(&dir, "Momo - Topic", "Momo - Pulse [Lyrics]"),
        Some(p.clone())
    );
    std::fs::copy(&p, dir.join("momo - pulse.lrc")).unwrap();
    assert_eq!(resolve(&dir, "Momo", "Pulse"), None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn karaoke_words_and_seeks() {
    let (text, cues) = words("<00:01>Ready <00:02.5>go<00:03>");
    assert_eq!(text, "Ready go");
    assert_eq!(highlight(&cues, 2600), Some(6..8));
    assert_eq!(highlight(&cues, 1200), Some(0..6));
    assert_eq!(highlight(&cues, 3000), None);
    assert_eq!(words("3 < 4").0, "3 < 4");
    assert_eq!(clock_ms(300, -500), None);
    assert_eq!(clock_ms(300, 500), Some(800));
    assert_eq!(slide(0), 1.);
    assert_eq!(slide(300), 0.);
}
