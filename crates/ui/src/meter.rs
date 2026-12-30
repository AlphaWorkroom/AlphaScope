use crate::Palette;
use eframe::egui::*;

#[derive(Clone, Default)]
pub struct Meter {
    bins: [usize; 32],
    pub sharpness: f32,
    peak: f32,
    shadows: f32,
    highlights: f32,
}

impl Meter {
    pub fn update(&mut self, data: &[u8], w: usize, h: usize) {
        if w < 3 || h < 3 || data.len() != w * h * 4 {
            return;
        }
        let mut bins = [0; 32];
        let mut total = 0;
        let mut dark = 0;
        let mut bright = 0;
        let mut edges = 0.;
        let mut count = 0;
        let luma = |i: usize| {
            (54 * data[i] as i32 + 183 * data[i + 1] as i32 + 19 * data[i + 2] as i32) >> 8
        };
        // Use the centre half for focus, and the whole image for exposure.
        for y in (1..h - 1).step_by((h / 100).max(1)) {
            for x in (1..w - 1).step_by((w / 150).max(1)) {
                let i = (y * w + x) * 4;
                let v = luma(i);
                bins[v as usize / 8] += 1;
                total += 1;
                dark += usize::from(v <= 2);
                bright += usize::from(v >= 253);
                if x >= w / 4 && x < 3 * w / 4 && y >= h / 4 && y < 3 * h / 4 {
                    let lap = 4 * v - luma(i - 4) - luma(i + 4) - luma(i - w * 4) - luma(i + w * 4);
                    edges += (lap * lap) as f32;
                    count += 1;
                }
            }
        }
        self.bins = bins;
        self.shadows = 100. * dark as f32 / total as f32;
        self.highlights = 100. * bright as f32 / total as f32;
        self.sharpness = (edges / count.max(1) as f32).sqrt();
        self.peak = self.peak.max(self.sharpness);
    }
    pub fn show(&mut self, ui: &mut Ui) {
        let p = Palette::get(ui.visuals().dark_mode);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 74.), Sense::hover());
        ui.painter().rect_filled(rect, 10, p.toolbar);
        let inner = rect.shrink(7.);
        let step = inner.width() / 32.;
        let peak = (*self.bins.iter().max().unwrap()).max(1) as f32;
        for (i, &v) in self.bins.iter().enumerate() {
            let h = inner.height() * (v as f32 / peak).sqrt();
            let r = Rect::from_min_size(
                pos2(inner.left() + i as f32 * step, inner.bottom() - h),
                vec2(step - 1., h),
            );
            ui.painter().rect_filled(r, 1, p.accent);
        }
        ui.small(format!(
            "Shadows  {:.1}%      Highlights  {:.1}%",
            self.shadows, self.highlights
        ))
        .on_hover_text("Approximate share of near-black and near-white pixels");
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Centre focus");
            ui.monospace(format!("{:.1}", self.sharpness));
            if ui.small_button("Reset peak").clicked() {
                self.peak = self.sharpness
            }
        });
        ui.add(
            ProgressBar::new(self.sharpness / self.peak.max(0.01))
                .desired_height(6.)
                .fill(p.accent),
        );
        ui.small(
            "Turn the focus wheel slowly. Compare the score on the same detail in steady light.",
        );
    }
}
#[test]
fn sharpness_and_clipping() {
    let mut m = Meter::default();
    let mut data = vec![255; 32 * 32 * 4];
    m.update(&data, 32, 32);
    assert_eq!(m.highlights, 100.);
    assert_eq!(m.sharpness, 0.);
    for i in (0..data.len()).step_by(8) {
        data[i..i + 3].fill(0)
    }
    m.update(&data, 32, 32);
    assert!(m.sharpness > 0.);
    assert_eq!(m.shadows, 50.);
}
