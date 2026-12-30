use crate::model::{day, Calendar};
use chrono::NaiveDate as Date;

// Compact display list. Coordinates are in a 390-unit-wide portrait viewport.
// Each record is decoded by the Android Canvas adapter in Painter.java.
pub type Color = u32;
pub const INK: Color = 0xff300d37;
pub const MUTED: Color = 0xff614e68;
pub const PALE: Color = 0xffebe0f5;
pub const BG: Color = 0xfffffaf6;
pub const WHITE: Color = 0xffffffff;
pub const PURPLE: Color = 0xff6732d5;
pub const LEFT: u8 = 0;
pub const CENTER: u8 = 1;

pub fn alpha(c: Color, a: f32) -> Color {
    (c & 0x00ffffff) | (((a.clamp(0., 1.) * 255.) as u32) << 24)
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let channel = |shift: u32| {
        let v = ((a >> shift) & 255) as f32;
        let w = ((b >> shift) & 255) as f32;
        (v + (w - v) * t.clamp(0., 1.)).round() as u32
    };
    channel(24) << 24 | channel(16) << 16 | channel(8) << 8 | channel(0)
}
pub fn contrast(c: Color) -> Color {
    let f = |v: u32| ((v as f32 / 255. + 0.055) / 1.055).powf(2.4);
    let light = 0.2126 * f((c >> 16) & 255) + 0.7152 * f((c >> 8) & 255) + 0.0722 * f(c & 255);
    if light > 0.21 {
        0xff290e31
    } else {
        WHITE
    }
}
pub fn hsv(h: f32, s: f32, v: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h * 6.) % 6.;
        ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u32
    };
    0xff000000 | f(5.) << 16 | f(3.) << 8 | f(1.)
}
pub fn to_hsv(c: Color) -> [f32; 3] {
    let r = ((c >> 16) & 255) as f32 / 255.;
    let g = ((c >> 8) & 255) as f32 / 255.;
    let b = (c & 255) as f32 / 255.;
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    if delta < 0.0001 {
        return [0., 0., max];
    }
    let hue = if r == max {
        (g - b) / delta
    } else if g == max {
        2. + (b - r) / delta
    } else {
        4. + (r - g) / delta
    };
    [hue.rem_euclid(6.) / 6., delta / max, max]
}

#[derive(Copy, Clone, Default, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn has(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn mid(self) -> f32 {
        self.y + self.h / 2.
    }
    pub fn cx(self) -> f32 {
        self.x + self.w / 2.
    }
    pub fn grow(self, a: f32) -> Rect {
        rect(self.x - a, self.y - a, self.w + 2. * a, self.h + 2. * a)
    }
}

#[derive(Copy, Clone, Default, Debug)]
pub struct Board {
    pub area: Rect,
    pub cols: usize,
    pub step: f32,
    pub len: usize,
}
impl Board {
    pub fn magnified(mut self, zoom: Zoom) -> Self {
        self.area.x += zoom.dx;
        self.area.y += zoom.dy;
        self.area.w *= zoom.factor;
        self.area.h *= zoom.factor;
        self.step *= zoom.factor;
        self
    }
    pub fn new(area: Rect, n: usize) -> Self {
        let approx = (n as f32 * area.w / area.h).sqrt().floor() as usize;
        let mut best = Self::default();
        for cols in approx.max(1)..=approx + 2 {
            let rows = n.div_ceil(cols);
            let step = (area.w / cols as f32).min(area.h / rows as f32);
            if step > best.step {
                let w = step * cols as f32;
                let h = step * rows as f32;
                best = Self {
                    area: rect(area.cx() - w / 2., area.mid() - h / 2., w, h),
                    cols,
                    step,
                    len: n,
                };
            }
        }
        best
    }
    pub fn center(self, i: usize) -> (f32, f32) {
        (
            self.area.x + ((i % self.cols) as f32 + 0.5) * self.step,
            self.area.y + ((i / self.cols) as f32 + 0.5) * self.step,
        )
    }
    pub fn index(self, x: f32, y: f32) -> Option<usize> {
        if !self.area.has(x, y) {
            return None;
        }
        let col = ((x - self.area.x) / self.step) as usize;
        let row = ((y - self.area.y) / self.step) as usize;
        let i = row * self.cols + col;
        (col < self.cols && i < self.len).then_some(i)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Zoom {
    pub factor: f32,
    pub dx: f32,
    pub dy: f32,
}
impl Default for Zoom {
    fn default() -> Self {
        Self {
            factor: 1.,
            dx: 0.,
            dy: 0.,
        }
    }
}
impl Zoom {
    pub fn pan(&mut self, bounds: Rect, dx: f32, dy: f32) {
        self.dx = (self.dx + dx).clamp(bounds.w * (1. - self.factor), 0.);
        self.dy = (self.dy + dy).clamp(bounds.h * (1. - self.factor), 0.);
    }
    // The calendar point under the old pinch center follows both fingers.
    pub fn pinch(&mut self, bounds: Rect, old: (f32, f32, f32), new: (f32, f32, f32)) {
        let next = (self.factor * new.2 / old.2).clamp(1., 16.);
        let ratio = next / self.factor;
        self.dx = new.0 - bounds.x - (old.0 - bounds.x - self.dx) * ratio;
        self.dy = new.1 - bounds.y - (old.1 - bounds.y - self.dy) * ratio;
        self.factor = next;
        self.pan(bounds, 0., 0.);
    }
}

#[derive(Default)]
pub struct Draw {
    pub bytes: Vec<u8>,
}
impl Draw {
    fn num(&mut self, n: u32) {
        self.bytes.extend(n.to_le_bytes())
    }
    fn f(&mut self, n: f32) {
        self.num(n.to_bits())
    }
    fn area(&mut self, a: Rect) {
        self.f(a.x);
        self.f(a.y);
        self.f(a.w);
        self.f(a.h);
    }
    pub fn fill(&mut self, a: Rect, r: f32, c: Color) {
        self.bytes.push(1);
        self.area(a);
        self.f(r);
        self.num(c);
    }
    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.fill(rect(x - r, y - r, 2. * r, 2. * r), r, c)
    }
    pub fn stroke(&mut self, a: Rect, r: f32, w: f32, c: Color) {
        self.bytes.push(2);
        self.area(a);
        self.f(r);
        self.f(w);
        self.num(c);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: u8,
        c: Color,
        align: u8,
        max: f32,
        s: &str,
    ) {
        self.bytes.push(4);
        self.f(x);
        self.f(y);
        self.f(size);
        self.f(max);
        self.num(c);
        self.bytes.push(weight);
        self.bytes.push(align);
        self.bytes.extend((s.len() as u16).to_le_bytes());
        self.bytes.extend(s.as_bytes())
    }
    pub fn line(&mut self, points: &[(f32, f32)], w: f32, c: Color) {
        self.bytes.push(5);
        self.f(w);
        self.num(c);
        self.bytes.push(points.len() as u8);
        for &(x, y) in points {
            self.f(x);
            self.f(y);
        }
    }
    pub fn clip(&mut self, a: Rect) {
        self.bytes.push(6);
        self.area(a)
    }
    pub fn restore(&mut self) {
        self.bytes.push(7);
    }
    // The large bitmap stays in the View. Send a fresh color buffer only after a data change.
    pub fn board(&mut self, b: Board, cal: &Calendar, today: Date, dirty: bool, zoom: f32) {
        self.bytes.push(8);
        self.area(b.area);
        self.f(b.step);
        self.f(zoom);
        self.num(b.cols as u32);
        self.num(if dirty { b.len as u32 } else { 0 });
        if dirty {
            for i in 0..b.len {
                self.num(cal.color(day(cal.birthday, i as i64), today));
            }
        }
    }
    pub fn layer(&mut self, x: f32, y: f32, opacity: f32) {
        self.bytes.push(10);
        self.f(x);
        self.f(y);
        self.f(opacity);
    }
    pub fn check(&mut self, x: f32, y: f32, c: Color) {
        self.line(&[(x - 6., y), (x - 1.8, y + 4.), (x + 6.5, y - 5.)], 2.7, c)
    }
    pub fn arrow(&mut self, x: f32, y: f32, right: bool, c: Color) {
        let s = if right { 3.5 } else { -3.5 };
        self.line(&[(x - s, y - 7.), (x + s, y), (x - s, y + 7.)], 2.6, c);
    }
    pub fn palette(&mut self, x: f32, y: f32) {
        let mut pts = vec![];
        for i in 0..=27 {
            let a = 1.64 + i as f32 * 0.184;
            pts.push((x + 11. * a.cos(), y + 11. * a.sin()));
        }
        pts.extend([
            (x + 9., y + 4.8),
            (x + 7., y + 5.7),
            (x + 3., y + 5.1),
            (x + 1.5, y + 6.8),
            (x + 2., y + 9.),
            (x + 1., y + 10.6),
            (x - 0.8, y + 11.),
        ]);
        self.line(&pts, 2., 0xff501878);
        for (dx, dy) in [(-6.5, 0.), (-4., -5.), (1.4, -6.), (6., -2.)] {
            self.circle(x + dx, y + dy, 1.65, 0xff501878);
        }
    }
}
