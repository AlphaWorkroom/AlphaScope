#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::*;
mod adjust;
mod gallery;
mod measure;
mod meter;
use measure::Tool;
mod theme;
use scope_capture::Event as CameraEvent;
use scope_capture::*;
use scope_core::{Settings, State, transform};
use std::{
    io,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use theme::Palette;
type Job = thread::JoinHandle<io::Result<PathBuf>>;
fn app_icon() -> IconData {
    let image = image::load_from_memory(include_bytes!("../../../assets/alphascope-256.png"))
        .expect("bundled icon")
        .into_rgba8();
    IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "AlphaScope",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(app_icon())
                .with_app_id("alphascope")
                .with_inner_size([1360., 850.])
                .with_min_inner_size([760., 500.])
                .with_decorations(false),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
struct App {
    cfg: Settings,
    page: usize,
    meter: meter::Meter,
    sampled: Instant,
    anchor: Vec2,
    delay: u32,
    countdown: Option<Instant>,
    gallery: gallery::Gallery,
    gallery_dirty: bool,
    adjustments: adjust::Adjust,
    raw: Option<Pixels>,
    measure: measure::Measurements,
    calibration: Option<f32>,
    reference: f32,
    loupe: bool,

    devices: Vec<String>,
    device: String,
    modes: Vec<Mode>,
    mode: Mode,
    stream: Option<Stream>,
    compatibility: bool,
    retry: Option<Instant>,
    baseline: Option<TextureHandle>,
    baseline_pixels: Option<Pixels>,
    split: f32,
    read_colour: bool,
    shots: usize,
    remaining: usize,
    next_shot: Option<Instant>,
    controls: Vec<Control>,
    error: String,
    frozen: bool,
    ruler: bool,
    line: Option<[Vec2; 2]>,
    grid: bool,
    reticle: bool,
    fps: f32,
    frames: u32,
    interval: Instant,
    scanned: Instant,
    seen: Vec<String>,
    manual: bool,
    scan: Option<mpsc::Receiver<io::Result<Vec<String>>>>,
    texture: Option<TextureHandle>,
    pixels: Option<Pixels>,
    icon: TextureHandle,
    brand: TextureHandle,
    zoom: f32,
    target: f32,
    pan: Vec2,
    mirror: bool,
    turn: usize,
    full: bool,
    inspector_visible: bool,
    activity: Instant,
    about: bool,
    state: State,
    writer: Option<mpsc::SyncSender<Pixels>>,
    movie: Option<Job>,
    still: Option<Job>,
    start: Instant,
    sent: u64,
    last: Instant,
    message: String,
    notice: Instant,
}
fn frame_fits(mode: &Mode, bytes: usize) -> bool {
    mode.0 > 0
        && mode.1 > 0
        && mode.0.checked_mul(mode.1).and_then(|n| n.checked_mul(4)) == Some(bytes)
}
fn accent(dark: bool) -> Color32 {
    Palette::get(dark).accent
}
fn card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let d = ui.visuals().dark_mode;
    Frame::new()
        .fill(Palette::get(d).chrome)
        .corner_radius(16)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 34.;
            ui.spacing_mut().item_spacing = vec2(6., 8.);
            ui.label(RichText::new(title).font(FontId::new(14., FontFamily::Name("bold".into()))));
            ui.add_space(1.);
            body(ui);
        });
}
fn button(ui: &mut Ui, w: f32, text: &str, kind: u8) -> bool {
    let d = ui.visuals().dark_mode;
    let a = accent(d);
    let p = Palette::get(d);
    let (fill, fg) = match kind {
        1 => (a, if d { p.bg } else { Color32::WHITE }),
        2 => (p.selection, p.text),
        3 => (
            p.toolbar,
            if d {
                Color32::from_rgb(242, 139, 130)
            } else {
                Color32::from_rgb(179, 38, 30)
            },
        ),
        _ => (p.toolbar, p.text),
    };
    let icon = kind == 1 && matches!(text, "Snap" | "Photo")
        || kind == 3 && matches!(text, "Record" | "Filmer" | "Enregistrer");
    let label = if icon {
        format!("      {text}")
    } else {
        text.to_owned()
    };
    let r = ui.add_sized(
        [w, 34.],
        Button::new(RichText::new(label).color(fg).size(14.))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(16),
    );
    if icon {
        let width = ui
            .painter()
            .layout_no_wrap(text.into(), FontId::proportional(14.), fg)
            .size()
            .x;
        let c = r.rect.center() - vec2(width * 0.5 + 3., 0.);
        let stroke = Stroke::new(1.4, fg);
        if kind == 1 {
            ui.painter().rect_stroke(
                Rect::from_center_size(c, vec2(15., 11.)),
                2,
                stroke,
                StrokeKind::Middle,
            );
            ui.painter().circle_stroke(c, 3., stroke);
            ui.painter()
                .line_segment([c + vec2(-3., -7.), c + vec2(3., -7.)], stroke);
        } else {
            ui.painter().circle_stroke(c, 7., stroke);
            ui.painter().circle_filled(c, 4., fg);
        }
    }
    if r.hovered() {
        ui.painter().rect_filled(r.rect, 16, a.gamma_multiply(0.12));
    }
    r.clicked()
}
fn wide(ui: &mut Ui, s: &str) -> bool {
    button(ui, ui.available_width(), s, 0)
}
fn pair(ui: &mut Ui, title: &str, kind: u8, opts: [&str; 2], flag: &mut bool) -> bool {
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let half = (ui.available_width() - gap) / 2.;
        let w = (half - gap) / 2.;
        let hit = button(ui, half, title, kind);
        for (i, name) in opts.iter().enumerate() {
            if button(ui, w, name, if *flag == (i == 1) { 2 } else { 0 }) {
                *flag = i == 1
            }
        }
        hit
    })
    .inner
}
impl App {
    fn new(ctx: &Context) -> Self {
        let cfg = Settings::load();
        let preferences = (cfg.grid, cfg.reticle, cfg.mirror, cfg.turn % 4);
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "noto".into(),
            FontData::from_static(include_bytes!("../../../assets/NotoSans-Regular.ttf")).into(),
        );
        fonts.font_data.insert(
            "bold".into(),
            FontData::from_static(include_bytes!("../../../assets/NotoSans-Bold.ttf")).into(),
        );
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "noto".into());
        fonts
            .families
            .insert(FontFamily::Name("bold".into()), vec!["bold".into()]);
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        for family in ["Arial", "Arimo", "Liberation Sans", "Noto Sans"] {
            let query = fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                ..Default::default()
            };
            if let Some(id) = db.query(&query) {
                for (key, id) in [
                    ("noto", id),
                    (
                        "bold",
                        db.query(&fontdb::Query {
                            weight: fontdb::Weight::BOLD,
                            ..query
                        })
                        .unwrap_or(id),
                    ),
                ] {
                    if let Some(font) = db.with_face_data(id, |b, i| {
                        let mut f = FontData::from_owned(b.to_vec());
                        f.index = i;
                        f
                    }) {
                        fonts.font_data.insert(key.into(), font.into());
                    }
                }
                break;
            }
        }
        ctx.set_fonts(fonts);
        let mut img =
            image::load_from_memory(include_bytes!("../../../assets/alpha-workroom-brand.png"))
                .unwrap()
                .to_rgba8();
        for p in img.pixels_mut() {
            p.0[..3].fill(255)
        }
        let brand = ctx.load_texture(
            "brand",
            ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
            TextureOptions::LINEAR,
        );
        let mut a = Self {
            cfg,
            page: 0,
            meter: Default::default(),
            sampled: Instant::now(),
            anchor: Vec2::ZERO,
            delay: 0,
            countdown: None,
            gallery: Default::default(),
            gallery_dirty: true,
            adjustments: Default::default(),
            raw: None,
            measure: measure::Measurements {
                bar: true,
                ..Default::default()
            },
            calibration: None,
            reference: 1.,
            loupe: false,
            devices: vec![],
            device: String::new(),
            stream: None,
            compatibility: false,
            retry: None,
            baseline: None,
            baseline_pixels: None,
            split: 0.5,
            read_colour: false,
            shots: 1,
            remaining: 0,
            next_shot: None,
            mode: Mode(0, 0, 30, "Automatic".into()),
            modes: vec![],
            controls: vec![],
            error: String::new(),
            frozen: false,
            ruler: false,
            line: None,
            grid: preferences.0,
            reticle: preferences.1,
            fps: 0.,
            frames: 0,
            interval: Instant::now(),
            scanned: Instant::now(),
            seen: vec![],
            manual: true,
            scan: None,
            texture: None,
            pixels: None,
            icon: {
                let i = app_icon();
                ctx.load_texture(
                    "microscope",
                    ColorImage::from_rgba_unmultiplied([256, 256], &i.rgba),
                    TextureOptions::LINEAR,
                )
            },
            brand,
            zoom: 1.,
            target: 1.,
            pan: Vec2::ZERO,
            mirror: preferences.2,
            turn: preferences.3,
            full: false,
            inspector_visible: true,
            activity: Instant::now(),
            about: false,
            state: State::Preview,
            writer: None,
            movie: None,
            still: None,
            start: Instant::now(),
            last: Instant::now(),
            sent: 0,
            message: String::new(),
            notice: Instant::now(),
        };
        if !cfg!(test) {
            a.refresh();
        }
        a
    }
    fn tell(&mut self, s: impl Into<String>) {
        self.message = s.into();
        self.notice = Instant::now()
    }
    fn refresh(&mut self) {
        self.manual = true;
        self.scan_devices()
    }
    fn scan_devices(&mut self) {
        if self.scan.is_some() {
            return;
        }
        self.scanned = Instant::now();
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(System.devices());
        });
    }
    fn disconnect(&mut self, reason: String) {
        if self.state == State::Recording {
            self.toggle()
        }
        self.stream = None;
        self.retry = None;
        self.baseline = None;
        self.baseline_pixels = None;
        self.remaining = 0;
        self.next_shot = None;
        self.texture = None;
        self.raw = None;
        self.measure.clear();
        self.pixels = None;
        self.controls.clear();
        self.calibration = None;
        self.countdown = None;
        self.meter = Default::default();
        self.line = None;
        self.ruler = false;
        self.frozen = false;
        self.error = reason;
        self.fps = 0.;
        self.frames = 0;
    }
    fn connect(&mut self, id: String, mode: Option<Mode>) {
        self.disconnect(String::new());
        if self.compatibility {
            self.modes.clear()
        }
        self.compatibility = false;
        if id != self.device || self.modes.is_empty() {
            self.modes = System.modes(&id);
        }
        self.device = id;
        let m = mode
            .or_else(|| {
                if self.modes.first().is_some_and(|v| v.0 == 0) && self.device == self.cfg.camera {
                    Mode::from_label(&self.cfg.mode)
                } else {
                    None
                }
            })
            .or_else(|| {
                self.modes
                    .iter()
                    .find(|m| m.label() == self.cfg.mode)
                    .cloned()
            })
            .or_else(|| self.modes.iter().find(|m| m.2 == 30).cloned())
            .unwrap_or_else(|| self.modes[0].clone());
        self.mode = m;
        self.last = Instant::now();
        self.interval = self.last;
        self.reset();
        match System.start(&self.device, &self.mode) {
            Ok(s) => self.stream = Some(s),
            Err(e) => self.error = e.to_string(),
        }
    }
    fn recover(&mut self, reason: String) {
        let fallback = cfg!(windows)
            && self.device.contains(" [")
            && !self.compatibility
            && !reason.contains("80070005")
            && !reason.contains("80070490");
        self.disconnect(reason);
        if fallback {
            self.compatibility = true;
            self.error.clear();
            self.retry = Some(Instant::now() + Duration::from_millis(600));
            self.last = Instant::now();
        }
    }
    fn start_compatibility(&mut self) {
        self.retry = None;
        let name = self.device.split(" [").next().unwrap_or_default();
        if self
            .devices
            .iter()
            .filter(|s| s.split(" [").next() == Some(name))
            .count()
            > 1
        {
            self.disconnect("Multiple cameras share this name. Disconnect the duplicate before using compatibility mode.".into());
            return;
        }
        let mut m = self.mode.clone();
        if m.0 == 0 || m.1 == 0 || m.2 == 0 || m.0 > 7680 || m.1 > 4320 || m.2 > 240 {
            m = Mode(640, 480, 30, "Driver default".into());
        }
        m.3 = "Driver default".into();
        self.mode = m;
        self.last = Instant::now();
        self.interval = self.last;
        match System.start(name, &self.mode) {
            Ok(stream) => self.stream = Some(stream),
            Err(e) => self.disconnect(format!(
                "Compatibility mode could not start. Check FFmpeg. {e}"
            )),
        }
    }
    fn reset(&mut self) {
        self.target = 1.;
        self.anchor = Vec2::ZERO;
        self.pan = Vec2::ZERO
    }
    fn snap(&mut self) {
        if self.remaining > 0 {
            self.remaining = 0;
            self.next_shot = None;
            self.tell("Burst cancelled");
            return;
        }
        if self.countdown.take().is_some() {
            self.tell("Timer cancelled");
            return;
        }
        if self.pixels.is_none() {
            return;
        }
        if self.still.is_some() {
            self.tell("Saving the previous photo…");
            return;
        }
        if self.delay > 0 && !self.frozen {
            self.countdown = Some(Instant::now() + Duration::from_secs(self.delay.into()));
            return;
        }
        self.begin_shots()
    }
    fn begin_shots(&mut self) {
        self.remaining = if self.frozen {
            0
        } else {
            self.shots.saturating_sub(1)
        };
        self.save_photo()
    }
    fn save_photo(&mut self) {
        if self.still.is_none()
            && let Some(data) = self.pixels.clone()
        {
            let (dir, png, m) = (self.cfg.folder.clone(), self.cfg.png, self.mode.clone());
            self.still = Some(thread::spawn(move || snap(dir, png, m, data)))
        }
    }
    fn toggle(&mut self) {
        match self.state {
            State::Preview if self.pixels.is_some() && !self.frozen => {
                let rec = record(self.cfg.folder.clone(), self.cfg.mp4, self.mode.clone());
                self.movie = Some(rec.result);
                self.writer = Some(rec.tx);
                self.start = Instant::now();
                self.sent = 0;
                self.state = self.state.transition(State::Recording)
            }
            State::Recording => {
                self.writer = None;
                self.state = self.state.transition(State::Finishing)
            }
            _ => {}
        }
    }
    fn present(&mut self, ctx: &Context, data: Pixels) {
        let pixels = self.adjustments.apply(&data);
        self.raw = Some(data);
        let image = ColorImage::from_rgba_premultiplied([self.mode.0, self.mode.1], &pixels);
        if let Some(t) = &mut self.texture {
            t.set(image, TextureOptions::LINEAR)
        } else {
            self.texture = Some(ctx.load_texture("camera", image, TextureOptions::LINEAR))
        }
        self.pixels = Some(pixels)
    }
    fn tick(&mut self, ctx: &Context) {
        if self.retry.is_some_and(|t| Instant::now() >= t) {
            self.start_compatibility()
        }
        if self.scan.is_some() && self.scanned.elapsed().as_secs() >= 8 {
            self.scan = None;
            self.scanned = Instant::now();
            self.error = "Camera scan timed out. Reconnect the camera and retry.".into();
        }
        if !cfg!(test) && self.scanned.elapsed().as_secs() >= 4 && self.state == State::Preview {
            self.scan_devices()
        }
        if let Some(Ok(result)) = self.scan.as_ref().map(|r| r.try_recv()) {
            self.scan = None;
            let manual = std::mem::take(&mut self.manual);
            match result {
                Ok(list) => {
                    let changed = list != self.seen;
                    self.seen = list.clone();
                    self.devices = list;
                    if !self.device.is_empty() && !self.devices.contains(&self.device) {
                        self.disconnect("Camera disconnected".into());
                        self.device.clear();
                        self.modes.clear()
                    }
                    if self.state == State::Preview
                        && (manual || changed && self.stream.is_none() && self.retry.is_none())
                    {
                        let preferred = self
                            .devices
                            .iter()
                            .find(|s| {
                                **s == self.cfg.camera
                                    || s.starts_with(&format!("{} [", self.cfg.camera))
                            })
                            .or_else(|| self.devices.iter().find(|s| family(s).is_some()))
                            .or_else(|| {
                                self.devices
                                    .iter()
                                    .find(|s| s.to_lowercase().contains("usb"))
                            });
                        if let Some(id) = preferred.cloned() {
                            self.connect(id, None)
                        }
                    }
                }
                Err(e) => self.error = format!("Camera scan failed: {e}"),
            }
        }
        let events: Vec<_> = self
            .stream
            .as_ref()
            .map(|s| s.events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                CameraEvent::Ready(mode, modes, controls) => {
                    self.modes = modes;
                    self.mode = mode;
                    self.controls = controls;
                }
                CameraEvent::Update(i, c) => {
                    if let Some(v) = self.controls.get_mut(i) {
                        *v = c
                    }
                }
                CameraEvent::Notice(s) => self.tell(s),
                CameraEvent::Failed(e) => self.recover(e),
            }
        }
        if let Some(data) = self.stream.as_ref().and_then(Stream::latest)
            && frame_fits(&self.mode, data.len())
        {
            self.last = Instant::now();
            if self.pixels.is_none() {
                self.cfg.camera = self.device.clone();
                if !self.compatibility {
                    self.cfg.mode = self.mode.label();
                }
            }
            self.frames += 1;
            if self.interval.elapsed().as_secs_f32() >= 1. {
                self.fps = self.frames as f32 / self.interval.elapsed().as_secs_f32();
                self.frames = 0;
                self.interval = Instant::now()
            }
            if !self.frozen {
                self.present(ctx, data);
                if self.remaining > 0
                    && self.still.is_none()
                    && self.next_shot.is_some_and(|t| Instant::now() >= t)
                {
                    self.remaining -= 1;
                    self.next_shot = None;
                    self.save_photo()
                }
            }
        }
        if self
            .stream
            .as_mut()
            .is_some_and(|s| s.failed() || self.last.elapsed() >= Duration::from_secs(6))
        {
            self.recover("No video received. Close other camera apps, reconnect the microscope or try another mode.".into())
        }
        if let (Some(tx), Some(data)) = (&self.writer, &self.pixels) {
            let due = (self.start.elapsed().as_secs_f64() * self.mode.2 as f64) as u64 + 1;
            while self.sent < due {
                if tx.try_send(data.clone()).is_err() {
                    break;
                }
                self.sent += 1
            }
        }
        if self.countdown.is_some_and(|t| Instant::now() >= t) {
            self.countdown = None;
            self.begin_shots()
        }
        if self.page == 1
            && self.inspector_visible
            && !self.full
            && self.sampled.elapsed().as_millis() >= 175
            && let Some(data) = &self.pixels
        {
            self.meter.update(data, self.mode.0, self.mode.1);
            self.sampled = Instant::now();
        }
        for movie in [true, false] {
            let job = if movie {
                &mut self.movie
            } else {
                &mut self.still
            };
            if job.as_ref().is_some_and(|j| j.is_finished()) {
                let result = job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other("Export failed")));
                if movie {
                    self.writer = None;
                    self.state = State::Preview
                }
                if !movie && self.remaining > 0 {
                    if result.is_ok() {
                        self.next_shot = Some(Instant::now() + Duration::from_millis(350))
                    } else {
                        self.remaining = 0;
                    }
                }
                if result.is_ok() {
                    self.gallery_dirty = true;
                }
                self.tell(match result {
                    Ok(p) => format!("Saved {}", p.file_name().unwrap().to_string_lossy()),
                    Err(e) => format!("Export failed · {e}"),
                })
            }
        }
    }
    fn fullscreen(&mut self, ctx: &Context) {
        self.activity = Instant::now();
        self.full = !self.full;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full))
    }
    fn inspector(&mut self, ui: &mut Ui) {
        let fr = self.cfg.language == "Français";
        let tr = |a: &'static str, b: &'static str| if fr { b } else { a };
        let idle = self.state == State::Preview;
        let palette = Palette::get(self.cfg.dark);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = palette.toolbar;
        ui.spacing_mut().item_spacing.y = 10.;
        if self.page == 0 {
            card(ui, tr("Camera", "Caméra"), |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    ui.small(tr("Camera device", "Périphérique"));
                    let mut id = self.device.clone();
                    ComboBox::from_id_salt("device")
                        .width(ui.available_width())
                        .selected_text(if id.is_empty() { "Select camera" } else { &id })
                        .show_ui(ui, |ui| {
                            for s in &self.devices {
                                ui.selectable_value(&mut id, s.clone(), s);
                            }
                        });
                    if id != self.device {
                        self.cfg.camera = id.clone();
                        self.cfg.mode.clear();
                        self.connect(id, None)
                    }
                    ui.small(if self.compatibility {
                        "Compatibility output"
                    } else {
                        tr("Live resolution", "Résolution")
                    });
                    let mut m = self.mode.clone();
                    ComboBox::from_id_salt("mode")
                        .width(ui.available_width())
                        .selected_text(m.label())
                        .show_ui(ui, |ui| {
                            for s in &self.modes {
                                ui.selectable_value(&mut m, s.clone(), s.label());
                            }
                        });
                    if m != self.mode {
                        self.cfg.mode = m.label();
                        self.cfg.camera = self.device.clone();
                        self.connect(self.device.clone(), Some(m))
                    }
                    if cfg!(windows) && self.device.contains(" [") {
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 6.) / 2.;
                            if button(ui, w, tr("Refresh", "Actualiser"), 0) {
                                self.refresh()
                            }
                            if button(
                                ui,
                                w,
                                if self.compatibility {
                                    "Use native"
                                } else {
                                    "Compatibility"
                                },
                                if self.compatibility { 2 } else { 0 },
                            ) {
                                if self.compatibility {
                                    self.connect(self.device.clone(), None)
                                } else if !self.error.contains("80070005") {
                                    self.recover(String::new())
                                } else {
                                    self.tell("Allow desktop camera access in Windows first.")
                                }
                            }
                        });
                    } else if wide(ui, tr("Refresh", "Actualiser")) {
                        self.refresh()
                    }
                });
            });
            card(ui, "Capture", |ui| {
                ui.add_enabled_ui(self.pixels.is_some(), |ui| {
                    if pair(
                        ui,
                        if self.remaining > 0 || self.countdown.is_some() {
                            "Cancel"
                        } else {
                            tr("Snap", "Photo")
                        },
                        1,
                        ["JPG", "PNG"],
                        &mut self.cfg.png,
                    ) {
                        self.snap()
                    }
                    let mut mp4 = self.cfg.mp4;
                    let label = match self.state {
                        State::Preview => tr("Record", "Enregistrer").to_owned(),
                        State::Recording => format!(
                            "Stop   {:02}:{:02}",
                            self.start.elapsed().as_secs() / 60,
                            self.start.elapsed().as_secs() % 60
                        ),
                        _ => "...".into(),
                    };
                    let hit = ui
                        .add_enabled_ui(!self.frozen, |ui| {
                            pair(ui, &label, 3, ["AVI", "MP4"], &mut mp4)
                        })
                        .inner;
                    if idle {
                        self.cfg.mp4 = mp4
                    }
                    if hit {
                        self.toggle()
                    }
                });
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 6.) / 2.;
                    if button(ui, w, tr("Open folder", "Ouvrir"), 0)
                        && let Err(e) = std::fs::create_dir_all(&self.cfg.folder)
                            .and_then(|_| open::that(&self.cfg.folder))
                    {
                        self.tell(e.to_string())
                    }
                    if button(ui, w, tr("Choose folder", "Choisir"), 0)
                        && let Some(dir) = rfd::FileDialog::new()
                            .set_directory(&self.cfg.folder)
                            .pick_folder()
                    {
                        self.gallery_dirty = true;
                        self.cfg.folder = dir
                    }
                })
                .response
                .on_hover_text(self.cfg.folder.display().to_string());
                ui.separator();
                ui.add_enabled_ui(
                    !self.frozen && self.remaining == 0 && self.countdown.is_none(),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.add_sized([54., 34.], Label::new("Timer"));
                            let w = (ui.available_width() - 18.) / 4.;
                            for (value, label) in [(0, "Off"), (2, "2 s"), (5, "5 s"), (10, "10 s")]
                            {
                                if button(ui, w, label, if self.delay == value { 2 } else { 0 }) {
                                    self.delay = value
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add_sized([54., 34.], Label::new("Shots"));
                            let w = (ui.available_width() - 18.) / 4.;
                            for value in [1, 3, 5, 10] {
                                if button(
                                    ui,
                                    w,
                                    &value.to_string(),
                                    if self.shots == value { 2 } else { 0 },
                                ) {
                                    self.shots = value
                                }
                            }
                        });
                    },
                );
            });
        }
        if self.page == 3 {
            if self.gallery_dirty {
                self.gallery.scan(self.cfg.folder.clone());
                self.gallery_dirty = false;
            }
            self.gallery.show(ui, &self.cfg.folder);
        }
        if self.page == 1 {
            card(ui, "Image adjustments", |ui| {
                if self.adjustments.show(ui)
                    && let Some(data) = self.raw.clone()
                {
                    self.present(ui.ctx(), data)
                }
            });
            card(ui, tr("Camera controls", "Réglages caméra"), |ui| {
                if let Some(f) = family(&self.device) {
                    ui.small(f);
                }

                let sender = self.stream.as_ref().and_then(|s| s.change.as_ref());
                if self.frozen {
                    ui.small("Resume live video to adjust the camera.");
                } else if self.pixels.is_none() {
                    ui.small("Connect a camera to check its controls.");
                } else if self.controls.is_empty() {
                    ui.small(if self.compatibility {
                        "Switch to native mode for hardware controls."
                    } else {
                        "No adjustable controls reported by the driver."
                    });
                } else {
                    ui.small("These controls change the camera output, including saved images.");
                }
                ui.spacing_mut().slider_width = ui.available_width() - 72.;
                for name in [
                    "Hardware zoom",
                    "Focus",
                    "Exposure",
                    "Brightness",
                    "Contrast",
                    "White balance",
                ] {
                    if let Some((i, c)) = self
                        .controls
                        .iter_mut()
                        .enumerate()
                        .find(|(_, v)| v.name == name)
                    {
                        ui.add_enabled_ui(
                            self.pixels.is_some() && !self.frozen && sender.is_some(),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(name);
                                    if let Some(a) = &mut c.automatic
                                        && ui.checkbox(a, "Auto").changed()
                                        && let Some(tx) = sender
                                    {
                                        let _ = tx.send(Change(i, c.value, Some(*a)));
                                    }
                                });
                                if ui
                                    .add_enabled(
                                        c.automatic != Some(true),
                                        Slider::new(&mut c.value, c.min..=c.max).step_by(c.step),
                                    )
                                    .changed()
                                    && let Some(tx) = sender
                                {
                                    if matches!(name, "Hardware zoom" | "Focus") {
                                        self.calibration = None;
                                        self.line = None;
                                        self.measure.clear();
                                        self.meter = Default::default();
                                    }
                                    let _ = tx.send(Change(i, c.value, None));
                                }
                            },
                        );
                    } else if matches!(name, "Hardware zoom" | "Focus") {
                        ui.add_enabled(false, Label::new(format!("{name}   ·   Unavailable")));
                    }
                }
            });
            card(ui, "Exposure & focus", |ui| {
                if self.pixels.is_some() {
                    self.meter.show(ui)
                } else {
                    ui.small("Waiting for video");
                }
            });
        }
        if self.page == 0 {
            card(ui, tr("Digital zoom", "Zoom numérique"), |ui| {
                ui.horizontal(|ui| {
                    if button(ui, 36., "−", 0) {
                        self.target /= 1.2
                    }
                    ui.spacing_mut().slider_width = ui.available_width() - 43.;
                    ui.add(
                        Slider::new(&mut self.target, 1.0..=20.)
                            .logarithmic(true)
                            .show_value(false),
                    );
                    if button(ui, 36., "+", 0) {
                        self.target *= 1.2
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [54., 34.],
                        Label::new(RichText::new(format!("{:.1}×", self.target)).monospace()),
                    );
                    let w = (ui.available_width() - 18.) / 4.;
                    for (v, l) in [(1., "Fit"), (2., "2×"), (5., "5×"), (10., "10×")] {
                        if button(ui, w, l, if (self.target - v).abs() < 0.01 { 2 } else { 0 }) {
                            self.target = v;
                            self.anchor = Vec2::ZERO;
                            if v == 1. {
                                self.reset()
                            }
                        }
                    }
                });
                if self.controls.iter().any(|c| c.name == "Hardware zoom") {
                    if ui.link("Camera zoom available in Adjust").clicked() {
                        self.page = 1
                    }
                } else {
                    ui.small("Changes the preview only.");
                }
            });
        }
        if self.page == 2 {
            card(ui, "Measure", |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 12.) / 3.;
                    for (tool, name) in [
                        (Tool::Length, "Length"),
                        (Tool::Angle, "Angle"),
                        (Tool::Area, "Area"),
                    ] {
                        if button(
                            ui,
                            w,
                            name,
                            if self.ruler && self.measure.tool == tool {
                                2
                            } else {
                                0
                            },
                        ) {
                            self.ruler = true;
                            self.measure.tool = tool;
                            self.measure.clear();
                            self.line = None;
                        }
                    }
                });
                ui.small(if !self.ruler {
                    "Choose a tool. Freeze the preview for a steady image."
                } else {
                    match self.measure.tool {
                        Tool::Length => "Drag between two points.",
                        Tool::Angle => "Click the first point, corner, then last point.",
                        Tool::Area => "Click around the outline in order, then close the shape.",
                    }
                });
                if self.ruler {
                    if let Some(text) = self.measure.result(self.calibration) {
                        ui.strong(text);
                    }
                    if self.measure.tool == Tool::Area
                        && self.measure.points.len() >= 3
                        && !self.measure.closed
                        && wide(ui, "Close shape")
                    {
                        self.measure.closed = true
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Undo").clicked() {
                            if self.measure.closed {
                                self.measure.closed = false
                            } else {
                                self.measure.points.pop();
                                self.line = None
                            }
                        }
                        if ui.button("Clear").clicked() {
                            self.measure.clear();
                            self.line = None
                        }
                        if ui.button("Pan").clicked() {
                            self.ruler = false
                        }
                    });
                }
                ui.checkbox(&mut self.measure.bar, "Scale bar");
            });
            card(ui, "Calibration", |ui| {
                ui.small("Drag a length over a known reference. Recalibrate after moving the lens or changing focus.");
                ui.horizontal(|ui| {
                    ui.label("Reference");
                    ui.add(
                        DragValue::new(&mut self.reference)
                            .range(0.001..=10000.)
                            .speed(0.01)
                            .suffix(" mm"),
                    );
                });
                let length = self.line.map(|[a, b]| (b - a).length()).unwrap_or_default();
                if ui
                    .add_enabled(
                        length >= 1. && self.ruler && self.measure.tool == Tool::Length,
                        Button::new("Calibrate from length"),
                    )
                    .clicked()
                {
                    self.calibration = Some(self.reference / length);
                    self.measure.bar = true
                }
                if let Some(mm) = self.calibration {
                    ui.label(format!("{mm:.6} mm / pixel"));
                    if ui.button("Clear calibration").clicked() {
                        self.calibration = None
                    }
                }
            });
            card(ui, "Overlays", |ui| {
                ui.checkbox(&mut self.loupe, "Magnifier");
                ui.checkbox(&mut self.read_colour, "Pixel colour");
                ui.checkbox(&mut self.grid, "Grid");
                ui.checkbox(&mut self.reticle, "Crosshair");
            });
            card(ui, "Compare", |ui| {
                if ui
                    .add_enabled(self.pixels.is_some(), Button::new("Pin current frame"))
                    .clicked()
                    && let Some(data) = &self.pixels
                {
                    self.baseline_pixels = Some(data.clone());
                    self.baseline = Some(ui.ctx().load_texture(
                        "reference",
                        ColorImage::from_rgba_premultiplied([self.mode.0, self.mode.1], data),
                        TextureOptions::LINEAR,
                    ));
                    self.split = 0.5;
                }
                if self.baseline.is_some() {
                    ui.label("Reference left · Preview right");
                    ui.add(Slider::new(&mut self.split, 0.0..=1.).show_value(false));
                    if wide(ui, "Remove reference") {
                        self.baseline = None;
                        self.baseline_pixels = None;
                    }
                }
            });
            card(ui, tr("View", "Affichage"), |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Horizontal mirror", "Miroir horizontal"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut self.mirror, "");
                    });
                });
                ui.label("Rotation");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    let w = (ui.available_width() - 6.) / 4.;
                    for i in 0..4 {
                        if button(
                            ui,
                            w,
                            &format!("{}°", 90 * i),
                            if self.turn == i { 2 } else { 0 },
                        ) {
                            self.turn = i;
                            self.pan = Vec2::ZERO
                        }
                    }
                });
            });
        }
    }
    fn canvas(&mut self, ui: &mut Ui) {
        let r = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(r, Sense::click_and_drag());
        let p = ui.painter_at(r);
        let palette = Palette::get(self.cfg.dark);
        p.rect_stroke(r, 20, Stroke::new(1., palette.border), StrokeKind::Outside);
        p.rect_filled(
            r,
            20,
            if self.texture.is_some() {
                Color32::from_rgb(18, 20, 24)
            } else {
                palette.paper
            },
        );
        if self.texture.is_none() {
            let connecting = self.stream.is_some() || self.retry.is_some();
            let title = if connecting && self.compatibility {
                "Trying compatibility mode…"
            } else if connecting {
                "Connecting to camera…"
            } else if !self.error.is_empty() {
                "Camera unavailable"
            } else if self.scan.is_some() {
                "Looking for cameras…"
            } else if self.devices.is_empty() {
                "Connect a USB microscope"
            } else {
                "Choose a camera"
            };
            p.text(
                r.center() - vec2(0., 44.),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(23.),
                palette.text,
            );
            let detail = format!(
                "{}   ·   {} s remaining",
                self.device.split(" [").next().unwrap_or_default(),
                6u64.saturating_sub(self.last.elapsed().as_secs())
            );
            let text = if connecting {
                &detail
            } else if self.error.contains("80070005") {
                "Windows denied camera access. Check desktop camera permissions, then retry."
            } else if self.error.is_empty() {
                "Select a device in Camera or refresh after connecting."
            } else {
                &self.error
            };
            let galley = p.layout(
                text.into(),
                FontId::proportional(14.),
                palette.muted,
                r.width() - 60.,
            );
            p.galley(r.center() - galley.size() / 2., galley, palette.muted);
            if connecting {
                let progress = (self.last.elapsed().as_secs_f32() / 6.).min(1.);
                let bar = Rect::from_center_size(r.center() + vec2(0., 28.), vec2(200., 4.));
                p.rect_filled(bar, 2, palette.toolbar);
                p.rect_filled(
                    Rect::from_min_size(bar.min, vec2(progress * 200., 4.)),
                    2,
                    palette.accent,
                );
                if ui
                    .put(
                        Rect::from_center_size(r.center() + vec2(0., 66.), vec2(130., 34.)),
                        Button::new("Cancel"),
                    )
                    .clicked()
                {
                    self.disconnect("Connection cancelled".into())
                }
            } else {
                if ui
                    .put(
                        Rect::from_center_size(r.center() + vec2(0., 54.), vec2(124., 32.)),
                        Button::new(if self.device.is_empty() {
                            "Refresh"
                        } else {
                            "Retry"
                        }),
                    )
                    .clicked()
                {
                    if self.device.is_empty() {
                        self.refresh()
                    } else {
                        self.connect(self.device.clone(), None)
                    }
                }
                if cfg!(windows)
                    && self.error.contains("80070005")
                    && ui
                        .put(
                            Rect::from_center_size(r.center() + vec2(0., 96.), vec2(190., 32.)),
                            Button::new("Camera privacy settings"),
                        )
                        .clicked()
                {
                    let _ = open::that("ms-settings:privacy-webcam");
                }
            }
            return;
        }
        if !self.ruler && response.double_clicked() {
            self.fullscreen(ui.ctx())
        }
        if response.hovered() {
            let factor = ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp() * i.zoom_delta());
            if factor != 1. {
                self.anchor = response.hover_pos().unwrap_or(r.center()) - r.center();
                self.target *= factor;
            }
        }
        let previous = self.zoom;
        self.target = self.target.clamp(1., 20.);
        self.zoom += (self.target - self.zoom) * 0.22;
        if (self.zoom - self.target).abs() < 0.001 {
            self.zoom = self.target
        }
        self.pan = self.anchor + (self.pan - self.anchor) * (self.zoom / previous);
        if self.target == self.zoom {
            self.anchor = Vec2::ZERO
        }
        if !self.ruler {
            self.pan += response.drag_delta();
        }
        if let Some(t) = &self.texture {
            let src = t.size_vec2();
            let dim = if self.turn % 2 == 1 {
                vec2(src.y, src.x)
            } else {
                src
            };
            let scale = (r.width() / dim.x).min(r.height() / dim.y) * self.zoom;
            let max = ((dim * scale - r.size()) / 2.).max(Vec2::ZERO);
            self.pan = self.pan.clamp(-max, max);
            let mut mesh = Mesh::with_texture(t.id());
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let [x, y] = transform(
                    [(u - 0.5) * src.x, (v - 0.5) * src.y],
                    self.mirror,
                    self.turn,
                );
                mesh.vertices.push(epaint::Vertex {
                    pos: r.center() + self.pan + vec2(x, y) * scale,
                    uv: pos2(u, v),
                    color: Color32::WHITE,
                })
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            let view = measure::View {
                rect: r,
                centre: r.center() + self.pan,
                src,
                scale,
                turn: self.turn,
                mirror: self.mirror,
            };
            let reference = self.baseline.as_ref().map(|tex| {
                let mut m = mesh.clone();
                m.texture_id = tex.id();
                m
            });
            p.add(mesh);
            if let Some(m) = reference {
                let x = r.left() + r.width() * self.split;
                p.with_clip_rect(Rect::from_min_max(r.min, pos2(x, r.bottom())))
                    .add(m);
                p.vline(x, r.y_range(), Stroke::new(2., palette.accent));
                p.text(
                    pos2(x - 10., r.bottom() - 20.),
                    Align2::RIGHT_CENTER,
                    "Reference",
                    FontId::proportional(13.),
                    Color32::WHITE,
                );
            }
            self.measure
                .draw(&p, &view, &response, self.calibration, self.ruler);
            let on_reference = self.baseline.is_some()
                && response
                    .hover_pos()
                    .is_some_and(|pt| pt.x < r.left() + r.width() * self.split);
            let examined = if on_reference {
                self.baseline_pixels.as_ref()
            } else {
                self.pixels.as_ref()
            };
            if self.read_colour
                && let Some(cursor) = response.hover_pos()
                && let Some(data) = examined
            {
                let pt = view.source(cursor);
                if view.inside(pt) {
                    let pixel = pt + src * 0.5;
                    let i = 4
                        * ((pixel.y as usize).min(self.mode.1 - 1) * self.mode.0
                            + (pixel.x as usize).min(self.mode.0 - 1));
                    if let Some(rgb) = data.get(i..i + 3) {
                        let badge =
                            Rect::from_min_size(r.right_top() + vec2(-136., 57.), vec2(120., 32.));
                        p.rect_filled(badge, 12, Color32::from_black_alpha(220));
                        p.circle_filled(
                            badge.left_center() + vec2(17., 0.),
                            9.,
                            Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                        );
                        p.text(
                            badge.center() + vec2(12., 0.),
                            Align2::CENTER_CENTER,
                            format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
                            FontId::monospace(14.),
                            Color32::WHITE,
                        );
                    }
                }
            }
            if self.loupe
                && response.hovered()
                && !response.dragged()
                && let Some(cursor) = response.hover_pos()
            {
                let centre = r.center() + self.pan;
                let image = Rect::from_center_size(centre, dim * scale);
                if image.contains(cursor) {
                    let size = 150_f32.min(r.width() / 2.).min(r.height() / 2.);
                    let offset = if cursor.x > r.center().x { -1. } else { 1. };
                    let glass = Rect::from_center_size(
                        (cursor + vec2(offset * (size * 0.5 + 20.), 0.)).clamp(
                            r.min + Vec2::splat(size / 2.),
                            r.max - Vec2::splat(size / 2.),
                        ),
                        Vec2::splat(size),
                    );
                    let mut detail = Mesh::with_texture(if on_reference {
                        self.baseline.as_ref().map_or(t.id(), |b| b.id())
                    } else {
                        t.id()
                    });
                    for pos in [
                        glass.left_top(),
                        glass.right_top(),
                        glass.right_bottom(),
                        glass.left_bottom(),
                    ] {
                        let delta = (cursor - centre + (pos - glass.center()) / 3.) / scale;
                        let [x, y] = transform([delta.x, delta.y], false, 4 - self.turn);
                        let uv = pos2(
                            0.5 + (if self.mirror { -x } else { x }) / src.x,
                            0.5 + y / src.y,
                        );
                        detail.vertices.push(epaint::Vertex {
                            pos,
                            uv,
                            color: Color32::WHITE,
                        });
                    }
                    detail.indices = vec![0, 1, 2, 0, 2, 3];
                    p.add(detail);
                    p.rect_stroke(
                        glass,
                        0,
                        Stroke::new(2., palette.accent),
                        StrokeKind::Inside,
                    );
                    p.circle_stroke(glass.center(), 4., Stroke::new(1., Color32::WHITE));
                }
            }
            if self.ruler && self.measure.tool == Tool::Length {
                let centre = r.center() + self.pan;
                let point = |pos: Pos2| {
                    let d = (pos - centre) / scale;
                    let [x, y] = transform([d.x, d.y], false, 4 - self.turn);
                    vec2(if self.mirror { -x } else { x }, y).clamp(-src / 2., src / 2.)
                };
                if response.dragged()
                    && let Some(end) = response.interact_pointer_pos()
                    && let Some(start) = ui.input(|i| i.pointer.press_origin())
                    && view.inside(view.source(start))
                {
                    self.line = Some([point(start), point(end)]);
                }
                if let Some(line) = self.line {
                    let [a, b] = line.map(|v| {
                        let [x, y] = transform([v.x, v.y], self.mirror, self.turn);
                        centre + vec2(x, y) * scale
                    });
                    p.line_segment([a, b], Stroke::new(4., Color32::BLACK));
                    p.line_segment([a, b], Stroke::new(2., Color32::WHITE));
                    for v in [a, b] {
                        p.circle_filled(v, 4., palette.accent);
                    }
                    let g = p.layout_no_wrap(
                        if let Some(mm) = self.calibration {
                            format!("{:.3} mm", (line[1] - line[0]).length() * mm)
                        } else {
                            format!("{:.1} px", (line[1] - line[0]).length())
                        },
                        FontId::monospace(13.),
                        Color32::WHITE,
                    );
                    let pos = a.lerp(b, 0.5) - g.size() / 2. - vec2(0., 18.);
                    p.rect_filled(
                        Rect::from_min_size(pos, g.size()).expand(5.),
                        6,
                        Color32::from_black_alpha(210),
                    );
                    p.galley(pos, g, Color32::WHITE);
                }
            }
        }
        if self.grid {
            for n in [1., 2.] {
                let x = r.left() + r.width() * n / 3.;
                let y = r.top() + r.height() * n / 3.;
                let line = Stroke::new(1., Color32::from_white_alpha(100));
                p.vline(x, r.y_range(), line);
                p.hline(r.x_range(), y, line);
            }
        }
        if self.reticle {
            let c = r.center();
            for axis in [Vec2::X, Vec2::Y] {
                for sign in [-1., 1.] {
                    let line = [c + axis * sign * 4., c + axis * sign * 22.];
                    p.line_segment(line, Stroke::new(3., Color32::BLACK));
                    p.line_segment(line, Stroke::new(1., Color32::WHITE));
                }
            }
        }
        if !self.controls_visible() && !self.frozen {
            return;
        }
        let title = format!(
            "{} × {}   ·   {}",
            self.mode.0,
            self.mode.1,
            if self.frozen {
                "Frozen".into()
            } else {
                format!("{:.1} fps", self.fps)
            }
        );
        let g = p.layout_no_wrap(
            format!("{title}, {:.1}×", self.zoom),
            FontId::proportional(13.),
            Color32::WHITE,
        );
        let pos = r.min + vec2(16., 16.);
        p.rect_filled(
            Rect::from_min_size(pos, g.size() + vec2(22., 10.)),
            14,
            Color32::from_black_alpha(190),
        );
        p.galley(pos + vec2(11., 5.), g, Color32::WHITE);
    }
    fn controls_visible(&self) -> bool {
        !self.full || self.activity.elapsed() < Duration::from_millis(2500)
    }
    fn capture_tools(&mut self, ui: &mut Ui) {
        let fr = self.cfg.language == "Français";
        ui.add_enabled_ui(self.pixels.is_some(), |ui| {
            if button(ui, 80., if fr { "Photo" } else { "Snap" }, 1) {
                self.snap()
            }
            let label = match self.state {
                State::Recording => "Stop",
                State::Finishing => "Saving…",
                State::Preview if fr => "Filmer",
                _ => "Record",
            };
            if ui
                .add_enabled_ui(!self.frozen && self.state != State::Finishing, |ui| {
                    button(ui, 96., label, 3)
                })
                .inner
            {
                self.toggle()
            }
        });
    }
    fn dock(&mut self, ctx: &Context, palette: Palette) {
        let fr = self.cfg.language == "Français";
        Area::new("preview-dock".into())
            .order(Order::Foreground)
            .movable(false)
            .anchor(Align2::CENTER_BOTTOM, vec2(0., -22.))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(palette.chrome)
                    .stroke(Stroke::new(1., palette.border))
                    .inner_margin(10)
                    .corner_radius(26)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            self.capture_tools(ui);
                            ui.separator();
                            ui.add_enabled_ui(self.pixels.is_some(), |ui| {
                                if ui
                                    .add_enabled(
                                        self.state == State::Preview,
                                        Button::new(if self.frozen { "Resume" } else { "Freeze" })
                                            .selected(self.frozen),
                                    )
                                    .clicked()
                                {
                                    self.countdown = None;
                                    self.remaining = 0;
                                    self.next_shot = None;
                                    self.frozen = !self.frozen
                                }
                                if ui.button("−").clicked() {
                                    self.target /= 1.2
                                }
                                if ui
                                    .button(format!("{:.1}×", self.zoom))
                                    .on_hover_text("Fit to window")
                                    .clicked()
                                {
                                    self.reset()
                                }
                                if ui.button("+").clicked() {
                                    self.target *= 1.2
                                }
                            });
                            ui.separator();
                            if ui
                                .button(if fr {
                                    "Quitter  ·  Esc"
                                } else {
                                    "Exit fullscreen  ·  Esc"
                                })
                                .clicked()
                            {
                                self.fullscreen(ctx)
                            }
                        });
                    });
            });
    }
    fn about(&mut self, ctx: &Context) {
        let a = accent(self.cfg.dark);
        Window::new("AlphaScope")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(vec2(520., 560.))
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(24)
                    .corner_radius(22),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(Image::new(&self.icon).fit_to_exact_size(vec2(48., 48.)));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("AlphaScope").size(27.).color(a));
                        ui.label("AlphaScope by Alpha Workroom");
                    });
                });
                ui.small(concat!("Version ", env!("CARGO_PKG_VERSION")));
                ui.vertical_centered(|ui| {
                    ui.add(Image::new(&self.brand).max_size(vec2(255., 119.)).tint(a));
                });
                ui.label("Copyright (c) 2026 Alpha Workroom");
                ui.colored_label(
                    a,
                    "AlphaScope Free Use & Non-Monetisation Licence · Version 1.1",
                );
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 350.).clamp(80., 310.))
                    .show(ui, |ui| {
                        ui.label(include_str!("../../../LICENSE"));
                        ui.separator();
                        ui.label(include_str!("../../../assets/FONT-LICENSE.txt"));
                    });
                if button(
                    ui,
                    80.,
                    if self.cfg.language == "English" {
                        "Done"
                    } else {
                        "Fermer"
                    },
                    1,
                ) {
                    self.about = false
                }
            });
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui)
    }
}
impl App {
    fn preview_tools(&mut self, ui: &mut Ui) {
        if ui
            .add_enabled(
                self.state == State::Preview,
                Button::new(if self.frozen { "Resume" } else { "Freeze" }).selected(self.frozen),
            )
            .clicked()
        {
            self.countdown = None;
            self.remaining = 0;
            self.next_shot = None;
            self.frozen = !self.frozen
        }
        if ui
            .toggle_value(&mut self.ruler, "Ruler")
            .on_hover_text("Drag to measure source pixels")
            .changed()
        {
            self.line = None;
            if self.ruler {
                self.measure.tool = Tool::Length;
                self.measure.clear();
                self.page = 2;
                self.inspector_visible = true
            }
        }
        ui.toggle_value(&mut self.grid, "Grid");
        ui.toggle_value(&mut self.reticle, "Crosshair");
        if ui.button("Fit").clicked() {
            self.reset()
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        ctx.request_repaint_after(Duration::from_millis(16));
        let d = self.cfg.dark;
        let palette = theme::apply(&ctx, if d { Theme::Dark } else { Theme::Light });
        let bg = palette.bg;
        let d = palette.dark;
        if self.full
            && ctx.input(|i| {
                i.pointer.delta() != Vec2::ZERO
                    || i.pointer.any_down()
                    || i.smooth_scroll_delta != Vec2::ZERO
                    || i.pointer
                        .hover_pos()
                        .is_some_and(|p| p.y > i.content_rect().bottom() - 85.)
            })
        {
            self.activity = Instant::now()
        }
        if !self.about {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
                self.fullscreen(&ctx)
            }
            if !self.full
                && !ctx.egui_wants_keyboard_input()
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab))
            {
                self.inspector_visible = !self.inspector_visible
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if self.remaining > 0 {
                self.remaining = 0;
                self.next_shot = None;
                self.tell("Burst cancelled")
            } else if self.countdown.take().is_some() {
                self.tell("Timer cancelled")
            } else if self.about {
                self.about = false
            } else if self.full {
                self.fullscreen(&ctx)
            }
        }
        if !self.about && !ctx.egui_wants_keyboard_input() {
            let keys = self
                .cfg
                .shortcuts
                .each_ref()
                .map(|k| Key::from_name(k).is_some_and(|key| ui.input(|i| i.key_pressed(key))));
            if keys[0] {
                self.snap()
            }
            if keys[1] {
                self.toggle()
            }
            if keys[2] || ui.input(|i| i.key_pressed(Key::Equals)) {
                self.target *= 1.2
            }
            if keys[3] {
                self.target /= 1.2
            }
            if keys[4] {
                self.reset()
            }
        }
        if !self.full {
            Panel::bottom("bar")
                .exact_size(34.)
                .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(16, 4)))
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        let status =
                            if self.notice.elapsed().as_secs() < 5 && !self.message.is_empty() {
                                self.message.as_str()
                            } else if self.frozen {
                                "Frozen"
                            } else if self.remaining>0{"Burst in progress"}
                            else if self.compatibility&&(self.stream.is_some()||self.retry.is_some()){"Compatibility mode"}
                            else if self.stream.is_none() {
                                "No live camera"
                            } else if self.pixels.is_some() {
                                "Live · Camera connected"
                            } else {
                                "Connecting…"
                            };
                        let label = ui.add(
                            Label::new(RichText::new(format!("●  {status}")).size(12.).color(
                                if self.pixels.is_none() || self.frozen || (!self.message.is_empty() && self.notice.elapsed().as_secs()<5) {
                                      palette.muted
                                  }else if d {
                                    Color32::from_rgb(121, 215, 156)
                                } else {
                                    Color32::DARK_GREEN
                                },
                            ))
                            .sense(Sense::drag()),
                        );
                        if label.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.small(concat!("v", env!("CARGO_PKG_VERSION")));
                            if ui.available_width() > 530. {
                                let [s, r, p, m, z] = &self.cfg.shortcuts;
                                ui.small(format!(
                                    "{s}: snap    {r}: record    {}/{}: zoom    {}: fit    F11: fullscreen",
                                    p.replace("Plus", "+"),
                                    m.replace("Minus", "−"),
                                    z.replace("Num", "")
                                ));
                            }
                            let drag = ui.allocate_response(ui.available_size(), Sense::drag());
                            if drag.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                            }
                        });
                    });
                });
            Panel::top("tools")
                .exact_size(54.)
                .frame(
                    Frame::new()
                        .fill(palette.chrome)
                        .inner_margin(Margin::symmetric(18, 8)),
                )
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.add(Image::new(&self.icon).fit_to_exact_size(vec2(28., 28.)));
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("AlphaScope").size(21.).color(palette.text),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.about = true;
                        }
                        ui.menu_button(
                            if self.cfg.language == "Français" {
                                "Réglages"
                            } else {
                                "Settings"
                            },
                            |ui| {
                                ui.set_min_width(224.);
                                ui.checkbox(&mut self.cfg.dark, "Dark theme");
                                ui.horizontal(|ui| {
                                    ui.label("Language");
                                    for l in ["English", "Français"] {
                                        ui.selectable_value(&mut self.cfg.language, l.into(), l);
                                    }
                                });
                                ui.separator();
                                if ui.button("Open capture folder").clicked() {
                                    if let Err(e) = std::fs::create_dir_all(&self.cfg.folder)
                                        .and_then(|_| open::that(&self.cfg.folder))
                                    {
                                        self.tell(e.to_string())
                                    }
                                    ui.close();
                                }
                                ui.separator();
                                ui.small("F11    Fullscreen");
                                ui.small("Tab    Show or hide inspector");
                                ui.small("Esc    Cancel timer or exit fullscreen");
                                if ui.button("About AlphaScope").clicked() {
                                    self.about = true;
                                    ui.close()
                                }
                            },
                        );
                        let compact = ui.available_width() < 805.;
                        ui.separator();
                        if !compact {
                            ui.add_enabled_ui(self.pixels.is_some(), |ui| self.preview_tools(ui));
                        } else {
                            ui.menu_button("View", |ui| {
                                ui.add_enabled_ui(self.pixels.is_some(), |ui| {
                                    ui.vertical(|ui| self.preview_tools(ui));
                                });
                            });
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                            if ui.button("×").on_hover_text("Close").clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Close)
                            }
                            let maximise = ui
                                .add_sized([32., 30.], Button::new(""))
                                .on_hover_text(if max { "Restore" } else { "Maximise" });
                            let icon =
                                Rect::from_center_size(maximise.rect.center(), Vec2::splat(11.));
                            let stroke = Stroke::new(1.2, palette.text);
                            if max {
                                ui.painter().rect_stroke(
                                    icon.shrink(1.).translate(vec2(1., -1.)),
                                    1,
                                    stroke,
                                    StrokeKind::Inside,
                                );
                                ui.painter().rect(
                                    icon.shrink(1.).translate(vec2(-1., 1.)),
                                    1,
                                    palette.chrome,
                                    stroke,
                                    StrokeKind::Inside,
                                );
                            } else {
                                ui.painter()
                                    .rect_stroke(icon, 1, stroke, StrokeKind::Inside);
                            }
                            if maximise.clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
                            }
                            if ui.button("−").on_hover_text("Minimise").clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
                            }
                            ui.separator();
                            let fr = self.cfg.language == "Français";
                            if ui
                                .button(if fr { "Plein écran" } else { "Fullscreen" })
                                .on_hover_text("F11")
                                .clicked()
                            {
                                self.fullscreen(&ctx)
                            }
                            ui.toggle_value(
                                &mut self.inspector_visible,
                                if fr { "Réglages" } else { "Inspector" },
                            )
                            .on_hover_text("Show or hide controls  ·  Tab");
                            let drag =
                                ui.allocate_response(ui.available_size(), Sense::click_and_drag());
                            if drag.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                            }
                            if drag.double_clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
                            }
                        });
                    });
                });
            if self.inspector_visible {
                Panel::right("rail")
                    .exact_size(344.)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(Frame::new().fill(bg).inner_margin(Margin {
                        left: 0,
                        right: 14,
                        top: 10,
                        bottom: 8,
                    }))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let width = (ui.available_width() - 18.) / 4.;
                            for (n, label) in ["Capture", "Adjust", "Inspect", "Gallery"]
                                .iter()
                                .enumerate()
                            {
                                if button(ui, width, label, if self.page == n { 2 } else { 0 }) {
                                    self.page = n
                                }
                            }
                        });
                        ui.add_space(4.);
                        ScrollArea::vertical()
                            .id_salt(("rail-scroll", self.page))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.inspector(ui);
                            });
                    });
            }
        }
        CentralPanel::default()
            .frame(Frame::new().fill(bg).inner_margin(if self.full {
                Margin::ZERO
            } else {
                Margin {
                    left: 14,
                    right: 12,
                    top: 10,
                    bottom: 8,
                }
            }))
            .show(ui, |ui| self.canvas(ui));
        if let Some(deadline) = self.countdown {
            Area::new("snap-countdown".into())
                .anchor(Align2::CENTER_TOP, vec2(0., 90.))
                .movable(false)
                .show(&ctx, |ui| {
                    let seconds = deadline
                        .saturating_duration_since(Instant::now())
                        .as_secs_f32()
                        .ceil() as u32;
                    if ui
                        .add(
                            Button::new(format!("Photo in {seconds} s   ·   Cancel"))
                                .fill(palette.chrome),
                        )
                        .clicked()
                    {
                        self.countdown = None
                    }
                });
        }
        if self.full || !self.inspector_visible {
            if self.full {
                if self.controls_visible() {
                    self.dock(&ctx, palette)
                } else {
                    ctx.set_cursor_icon(CursorIcon::None)
                }
            } else {
                Area::new("mini-capture".into())
                    .anchor(Align2::CENTER_BOTTOM, vec2(0., -48.))
                    .movable(false)
                    .show(&ctx, |ui| {
                        Frame::new()
                            .corner_radius(24)
                            .inner_margin(8)
                            .fill(palette.chrome)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| self.capture_tools(ui));
                            });
                    });
            }
        }
        if self.state == State::Recording {
            let elapsed = self.start.elapsed().as_secs();
            Area::new("recording-clock".into())
                .movable(false)
                .anchor(
                    Align2::RIGHT_TOP,
                    vec2(
                        if self.inspector_visible && !self.full {
                            -368.
                        } else {
                            -18.
                        },
                        if self.full { 18. } else { 72. },
                    ),
                )
                .show(&ctx, |ui| {
                    Frame::new()
                        .corner_radius(16)
                        .inner_margin(Margin::symmetric(18, 8))
                        .fill(Color32::from_rgb(153, 29, 37))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "REC  {:02}:{:02}",
                                    elapsed / 60,
                                    elapsed % 60
                                ))
                                .monospace()
                                .color(Color32::WHITE),
                            );
                        });
                });
        }
        if self.full && !self.message.is_empty() && self.notice.elapsed().as_secs() < 4 {
            Area::new("capture-feedback".into())
                .anchor(Align2::CENTER_TOP, vec2(0., 54.))
                .movable(false)
                .show(&ctx, |ui| {
                    Frame::new()
                        .corner_radius(16)
                        .inner_margin(10)
                        .fill(palette.chrome)
                        .show(ui, |ui| {
                            ui.label(&self.message);
                        });
                });
        }
        if self.about {
            self.about(&ctx)
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.writer = None;
        for j in [self.movie.take(), self.still.take()].into_iter().flatten() {
            let _ = j.join();
        }
        #[cfg(not(test))]
        {
            self.cfg.grid = self.grid;
            self.cfg.reticle = self.reticle;
            self.cfg.mirror = self.mirror;
            self.cfg.turn = self.turn;
            let _ = self.cfg.save();
        }
    }
}
#[test]
fn draw_shell() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    assert!(app.stream.is_none() && app.pixels.is_none());
    app.toggle();
    app.snap();
    assert!(app.movie.is_none() && app.still.is_none());
    app.error = "Access denied (0x80070005)".into();
    for (dark, about, full) in [
        (true, false, false),
        (false, true, false),
        (true, false, true),
    ] {
        if full {
            app.texture = Some(ctx.load_texture(
                "test",
                ColorImage::filled([64, 48], Color32::BLACK),
                TextureOptions::LINEAR,
            ));
            app.ruler = true;
            app.line = Some([Vec2::ZERO, vec2(3., 4.)]);
            app.grid = true;
            app.reticle = true;
        }
        app.page = if full {
            2
        } else if dark {
            0
        } else {
            1
        };
        app.cfg.dark = dark;
        app.about = about;
        app.full = full;
        for _ in 0..2 {
            let mut result = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1300., 820.))),
                    ..Default::default()
                },
                |ui| app.draw(ui),
            );
            result.textures_delta.clear();
            assert!(!result.shapes.is_empty());
        }
    }
}

#[test]
fn disconnect_clears_preview() {
    let mut app = App::new(&Context::default());
    app.pixels = Some(std::sync::Arc::new(vec![0; 4]));
    app.frozen = true;
    app.controls.push(Control {
        name: "Focus",
        min: 1.,
        max: 10.,
        step: 1.,
        value: 3.,
        automatic: None,
    });
    app.disconnect("Disconnected".into());
    assert!(!app.frozen && app.controls.is_empty() && app.pixels.is_none());
    app.snap();
    assert!(app.still.is_none());
}

#[test]
fn compact_view_shortcuts() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    for (key, full, rail) in [
        (Key::Tab, false, false),
        (Key::F11, true, false),
        (Key::Escape, false, false),
        (Key::Tab, false, true),
    ] {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 500.))),
            ..Default::default()
        };
        for pressed in [true, false] {
            input.events.push(eframe::egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        output.textures_delta.clear();
        assert_eq!((app.full, app.inspector_visible), (full, rail));
        if full {
            app.activity = Instant::now() - Duration::from_secs(3);
            assert!(!app.controls_visible());
        }
    }
}

#[test]
fn capture_timer_and_capability_panel() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.device = "USB 2.0 Camera [05e3:f12b]".into();
    app.mode = Mode(64, 48, 30, "RGB".into());
    app.pixels = Some(std::sync::Arc::new(vec![255; 64 * 48 * 4]));
    app.delay = 5;
    app.snap();
    assert!(app.countdown.is_some() && app.still.is_none());
    app.snap();
    assert!(app.countdown.is_none());
    app.controls = vec![Control {
        name: "Hardware zoom",
        min: 1.,
        max: 4.,
        step: 0.1,
        value: 1.,
        automatic: None,
    }];
    for page in 0..4 {
        app.page = page;
        let mut output = ctx.run_ui(RawInput::default(), |ui| app.draw(ui));
        output.textures_delta.clear();
    }
    app.snap();
    app.disconnect(String::new());
    assert!(app.countdown.is_none() && app.controls.is_empty());
}

#[test]
fn retry_is_bounded_and_privacy_is_respected() {
    let mut app = App::new(&Context::default());
    app.device = "USB 2.0 Camera [05e3:f12b]".into();
    app.recover("Access is denied. (0x80070005)".into());
    assert!(app.retry.is_none());
    app.recover("No frames".into());
    assert_eq!(app.retry.is_some(), cfg!(windows));
    app.recover("No frames".into());
    assert!(app.retry.is_none());
}
#[test]
fn responsive_inspector() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.device = "USB 2.0 Camera [05e3:f12b]".into();
    app.mode = Mode(640, 480, 30, "YUY2".into());
    app.gallery_dirty = false;
    app.cfg.language = "English".into();
    for (w, h) in [(760., 500.), (1342., 832.), (1920., 1080.)] {
        for page in 0..4 {
            app.page = page;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ui| app.draw(ui),
            );
            output.textures_delta.clear();
            let mut centres: Vec<Pos2> = vec![];
            for shape in &output.shapes {
                if let epaint::Shape::Text(t) = &shape.shape {
                    let name = t.galley.text();
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    if ["Capture", "Adjust", "Inspect", "Gallery"].contains(&name)
                        && rect.top() < 110.
                        && rect.left() > w - 360.
                    {
                        centres.push(rect.center());
                    }
                    if rect.intersects(shape.clip_rect) && rect.left() > w - 350. {
                        assert!(rect.right() <= w + 1., "{name}: {rect:?} @ {w}");
                    }
                }
            }
            assert_eq!(centres.len(), 4, "{centres:?} at {w} page {page}");
            for pair in centres.windows(2) {
                assert!(
                    (pair[1].y - pair[0].y).abs() < 1.5 && (pair[1].x - pair[0].x - 84.).abs() < 6.,
                    "{centres:?}"
                );
            }
            assert!(!output.shapes.is_empty());
        }
    }
}

#[test]
fn stale_and_truncated_frames_cannot_keep_camera_alive() {
    let m = Mode(640, 480, 30, "YUY2".into());
    assert!(!frame_fits(&m, 640 * 480 * 2));
    assert!(!frame_fits(&m, 0));
    assert!(frame_fits(&m, 640 * 480 * 4));
    assert!(!frame_fits(&Mode(0, 0, 30, "Automatic".into()), 0));
}
