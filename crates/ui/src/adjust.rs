use eframe::egui::*;
use scope_capture::Pixels;
use std::sync::Arc;
#[derive(Default, Clone, PartialEq)]
pub struct Adjust {
    brightness: f32,
    contrast: f32,
    exposure: f32,
    warmth: f32,
    tint: f32,
}
impl Adjust {
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        let before = self.clone();
        ui.spacing_mut().slider_width = ui.available_width() - 66.;
        for (label, v, range) in [
            ("Brightness", &mut self.brightness, -100.0..=100.),
            ("Contrast", &mut self.contrast, -100.0..=100.),
            ("Exposure (EV)", &mut self.exposure, -3.0..=3.),
            ("White balance · warmth", &mut self.warmth, -100.0..=100.),
            ("White balance · tint", &mut self.tint, -100.0..=100.),
        ] {
            ui.label(label);
            let response = ui.add(Slider::new(v, range).step_by(
                if label.starts_with("Exposure") {
                    0.1
                } else {
                    1.
                },
            ));
            if response.double_clicked() {
                *v = 0.
            }
        }
        if ui
            .add_sized(
                [ui.available_width(), 32.],
                Button::new("Reset adjustments"),
            )
            .clicked()
        {
            *self = Self::default()
        }
        ui.small("Applies to the preview and new captures. Camera settings are separate.");
        *self != before
    }
    pub fn apply(&self, raw: &Pixels) -> Pixels {
        if self == &Self::default() {
            return raw.clone();
        }
        let mut table = [[0u8; 256]; 3];
        let gain = self.exposure.exp2();
        let contrast = 1. + self.contrast / 100.;
        for (row, balance) in table
            .iter_mut()
            .zip([self.warmth, -self.tint, -self.warmth])
        {
            let k = gain * (balance / 160.).exp2();
            for (n, value) in row.iter_mut().enumerate() {
                *value = ((n as f32 * k - 127.5) * contrast + 127.5 + self.brightness * 1.5).round()
                    as u8;
            }
        }
        let mut pixels = (**raw).clone();
        for [r, g, b, _] in pixels.as_chunks_mut::<4>().0 {
            *r = table[0][*r as usize];
            *g = table[1][*g as usize];
            *b = table[2][*b as usize];
        }
        Arc::new(pixels)
    }
}
#[test]
fn adjustments() {
    let raw = Arc::new(vec![40, 60, 200, 255]);
    let mut a = Adjust::default();
    assert!(Arc::ptr_eq(&raw, &a.apply(&raw)));
    a.exposure = 1.;
    assert_eq!(*a.apply(&raw), [80, 120, 255, 255]);
    a.warmth = 80.;
    assert!(a.apply(&raw)[0] > 80);
    assert_eq!(raw[0], 40);
}
