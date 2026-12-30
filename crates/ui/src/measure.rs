use eframe::egui::*;
use scope_core::transform;
#[derive(Default, PartialEq, Copy, Clone, Debug)]
pub enum Tool {
    #[default]
    Length,
    Angle,
    Area,
}
#[derive(Default)]
pub struct Measurements {
    pub tool: Tool,
    pub points: Vec<Vec2>,
    pub closed: bool,
    pub bar: bool,
}
fn area(points: &[Vec2]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.x as f64 * b.y as f64 - a.y as f64 * b.x as f64)
        .sum::<f64>()
        .abs()
        / 2.
}
fn angle(p: &[Vec2]) -> Option<f32> {
    if p.len() != 3 {
        return None;
    }
    let a = p[0] - p[1];
    let b = p[2] - p[1];
    (a.length() > 0. && b.length() > 0.)
        .then(|| (a.x * b.y - a.y * b.x).abs().atan2(a.dot(b)).to_degrees())
}
fn nice_length(limit: f32) -> f32 {
    let base = 10f32.powf(limit.log10().floor());
    base * if limit >= 5. * base {
        5.
    } else if limit >= 2. * base {
        2.
    } else {
        1.
    }
}
pub struct View {
    pub rect: Rect,
    pub centre: Pos2,
    pub scale: f32,
    pub src: Vec2,
    pub turn: usize,
    pub mirror: bool,
}
impl View {
    pub fn project(&self, v: Vec2) -> Pos2 {
        let [x, y] = transform([v.x, v.y], self.mirror, self.turn);
        self.centre + vec2(x, y) * self.scale
    }
    pub fn source(&self, pos: Pos2) -> Vec2 {
        let d = (pos - self.centre) / self.scale;
        let [x, y] = transform([d.x, d.y], false, 4 - self.turn);
        vec2(if self.mirror { -x } else { x }, y)
    }
    pub fn inside(&self, v: Vec2) -> bool {
        v.x.abs() <= self.src.x / 2. && v.y.abs() <= self.src.y / 2.
    }
}
impl Measurements {
    pub fn clear(&mut self) {
        self.points.clear();
        self.closed = false
    }
    pub fn result(&self, mm: Option<f32>) -> Option<String> {
        match self.tool {
            Tool::Length => None,
            Tool::Angle => angle(&self.points).map(|a| format!("{a:.2}°")),
            Tool::Area if self.closed => {
                let a = area(&self.points);
                Some(if let Some(k) = mm {
                    format!("{:.4} mm²", a * (k as f64).powi(2))
                } else {
                    format!("{a:.1} px²")
                })
            }
            _ => None,
        }
    }
    pub fn draw(
        &mut self,
        p: &Painter,
        v: &View,
        response: &Response,
        mm: Option<f32>,
        active: bool,
    ) {
        let white = Color32::WHITE;
        let line = |a, b| {
            p.line_segment([a, b], Stroke::new(4., Color32::BLACK));
            p.line_segment([a, b], Stroke::new(2., white));
        };
        let label = |pos: Pos2, s: String| {
            let g = p.layout_no_wrap(s, FontId::monospace(13.), white);
            let pos = pos.clamp(
                v.rect.min + vec2(8., 8.),
                v.rect.max - g.size() - vec2(8., 8.),
            );
            p.rect_filled(
                Rect::from_min_size(pos, g.size()).expand(5.),
                6,
                Color32::from_black_alpha(210),
            );
            p.galley(pos, g, white);
        };
        if self.bar {
            let units = mm.unwrap_or(1.);
            let n = nice_length((v.rect.width() * 0.24).min(160.) * units / v.scale);
            let a = v.rect.left_bottom() + vec2(24., -38.);
            let b = a + vec2(n * v.scale / units, 0.);
            line(a, b);
            for end in [a, b] {
                line(end - vec2(0., 5.), end + vec2(0., 5.))
            }
            let text = match mm {
                Some(_) if n < 1. => format!("{:.2} µm", n * 1000.),
                Some(_) => format!("{n:.3} mm"),
                None => format!("{n:.1} px"),
            };
            label(a - vec2(0., 31.), text);
        }
        if !active || self.tool == Tool::Length {
            return;
        }
        if response.secondary_clicked() {
            if self.closed {
                self.closed = false
            } else {
                self.points.pop();
            }
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let pt = v.source(pos);
            if v.inside(pt) {
                if self.closed || self.tool == Tool::Angle && self.points.len() == 3 {
                    self.clear()
                }
                if self.tool == Tool::Area
                    && self.points.len() >= 3
                    && v.project(self.points[0]).distance(pos) < 9.
                {
                    self.closed = true
                } else if self
                    .points
                    .last()
                    .is_none_or(|last| (*last - pt).length() > 0.01)
                {
                    self.points.push(pt)
                }
            }
        }
        for pair in self.points.windows(2) {
            line(v.project(pair[0]), v.project(pair[1]))
        }
        if self.closed && self.points.len() >= 3 {
            line(
                v.project(self.points[0]),
                v.project(*self.points.last().unwrap()),
            )
        }
        for pt in &self.points {
            let c = v.project(*pt);
            p.circle_filled(c, 5., Color32::BLACK);
            p.circle_filled(c, 3.5, Color32::from_rgb(164, 213, 255));
        }
        if let Some(s) = self.result(mm)
            && let Some(end) = self.points.last()
        {
            label(v.project(*end) + vec2(10., -22.), s)
        }
    }
}
#[test]
fn measurement_math() {
    let p = [vec2(3., 0.), Vec2::ZERO, vec2(0., 4.)];
    assert_eq!(angle(&p), Some(90.));
    assert_eq!(area(&p), 6.);
    let m = Measurements {
        tool: Tool::Area,
        closed: true,
        points: p.to_vec(),
        bar: true,
    };
    assert_eq!(m.result(Some(0.5)).unwrap(), "1.5000 mm²");
    for turn in 0..4 {
        for mirror in [true, false] {
            let v = View {
                rect: Rect::EVERYTHING,
                src: vec2(640., 480.),
                scale: 2.5,
                turn,
                mirror,
                centre: pos2(120., 75.),
            };
            assert_eq!(v.source(v.project(p[0])), p[0]);
        }
    }
    assert_eq!(nice_length(3.1), 2.);
}
