use eframe::egui::*;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};
type Entry = (PathBuf, Option<ColorImage>);
#[derive(Default)]
pub struct Gallery {
    receiver: Option<mpsc::Receiver<Entry>>,
    items: Vec<(PathBuf, Option<TextureHandle>)>,
    selected: Option<usize>,
    error: String,
}
fn supported(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("AlphaScope-"))
        && matches!(
            p.extension().and_then(|e| e.to_str()),
            Some("jpg" | "png" | "avi" | "mp4")
        )
}
impl Gallery {
    pub fn scan(&mut self, dir: PathBuf) {
        let (tx, rx) = mpsc::sync_channel(3);
        self.receiver = Some(rx);
        self.selected = None;
        self.error.clear();
        thread::spawn(move || {
            let mut paths: Vec<_> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
                .map(|f| f.path())
                .filter(|p| supported(p))
                .collect();
            paths.sort_unstable_by(|a, b| b.cmp(a));
            for path in paths.into_iter().take(24) {
                let image = scope_capture::thumbnail(&path).map(|img| {
                    ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img)
                });
                if tx.send((path, image)).is_err() {
                    return;
                }
            }
        });
        self.items.clear()
    }
    pub fn show(&mut self, ui: &mut Ui, dir: &Path) {
        if let Some(rx) = &self.receiver {
            match rx.try_recv() {
                Ok((path, img)) => {
                    let texture = img.map(|i| {
                        ui.ctx()
                            .load_texture(path.to_string_lossy(), i, TextureOptions::LINEAR)
                    });
                    self.items.push((path, texture))
                }
                Err(mpsc::TryRecvError::Disconnected) => self.receiver = None,
                _ => {}
            }
        }
        ui.horizontal(|ui| {
            ui.strong("Recent captures");
            if ui.button("Refresh").clicked() {
                self.scan(dir.into())
            }
        });
        if self.items.is_empty() {
            ui.small(if self.receiver.is_some() {
                "Loading previews…"
            } else {
                "New photos and recordings will appear here."
            });
        }
        let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
        for (row, items) in self.items.chunks(2).enumerate() {
            ui.horizontal(|ui| {
                for (col, (path, t)) in items.iter().enumerate() {
                    let index = row * 2 + col;
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(width, width * 0.77), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, 9, Color32::from_gray(20));
                    if let Some(tex) = t {
                        let size = tex.size_vec2();
                        let factor = (r.width() / size.x).min(r.height() / size.y);
                        p.image(
                            tex.id(),
                            Rect::from_center_size(r.center(), size * factor),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    let ext = path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_uppercase();
                    let badge =
                        Rect::from_min_size(r.left_bottom() + vec2(5., -24.), vec2(40., 19.));
                    p.rect_filled(badge, 6, Color32::from_black_alpha(195));
                    p.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        ext,
                        FontId::proportional(11.),
                        Color32::WHITE,
                    );
                    if resp.hovered() {
                        p.rect_stroke(
                            r,
                            9,
                            Stroke::new(2., ui.visuals().selection.stroke.color),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.on_hover_text(path.display().to_string()).clicked() {
                        self.selected = Some(index)
                    }
                }
            });
        }
        if let Some(i) = self.selected
            && let Some((path, tex)) = self.items.get(i)
        {
            let mut show = true;
            Window::new("Capture preview")
                .open(&mut show)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    if let Some(t) = tex {
                        ui.add(Image::new(t).max_size(ui.ctx().content_rect().size() * 0.68));
                    }
                    ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                    if ui.button("Open original").clicked()
                        && let Err(e) = open::that(path)
                    {
                        self.error = e.to_string()
                    }
                    if !self.error.is_empty() {
                        ui.label(&self.error);
                    }
                });
            if !show || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.selected = None
            }
        }
    }
}
