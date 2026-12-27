//! Small drawing helpers and buttons.
//!
//! Everything is laid out on a sheet at least 960 x 600 units big. `s` is how
//! many real pixels one unit takes, so the whole game scales with the window.
use macroquad::prelude::*;

pub const PAPER: Color = Color::new(0.05, 0.15, 0.31, 1.0);
pub const PAPER_DARK: Color = Color::new(0.035, 0.11, 0.24, 1.0);
pub const PAPER_LIGHT: Color = Color::new(0.09, 0.23, 0.43, 1.0);
pub const INK: Color = Color::new(0.90, 0.95, 1.0, 1.0);
pub const DIM: Color = Color::new(0.58, 0.72, 0.90, 1.0);
pub const FAINT: Color = Color::new(0.20, 0.36, 0.58, 1.0);
pub const LOAD: Color = Color::new(1.0, 0.72, 0.25, 1.0);
pub const SEATED: Color = Color::new(0.50, 0.95, 0.72, 1.0);
pub const WARN: Color = Color::new(1.0, 0.52, 0.46, 1.0);

pub const MIN_W: f32 = 960.0;
pub const MIN_H: f32 = 600.0;

pub struct Ui {
    pub s: f32,
    /// Size of the sheet, in units.
    pub w: f32,
    pub h: f32,
    pub mouse: Vec2,
    pub pressed: bool,
    pub down: bool,
    pub scroll: f32,
    /// Seconds since the game started, for things that wobble.
    pub t: f32,
}

impl Ui {
    pub fn new() -> Ui {
        let s = (screen_width() / MIN_W).min(screen_height() / MIN_H).max(0.1);
        let (mx, my) = mouse_position();
        Ui {
            s,
            w: screen_width() / s,
            h: screen_height() / s,
            mouse: vec2(mx / s, my / s),
            pressed: is_mouse_button_pressed(MouseButton::Left),
            down: is_mouse_button_down(MouseButton::Left),
            // Drivers disagree on how big one notch is, so only use its sign.
            scroll: if mouse_wheel().1 == 0.0 { 0.0 } else { mouse_wheel().1.signum() },
            t: get_time() as f32,
        }
    }

    pub fn line(&self, a: Vec2, b: Vec2, thick: f32, c: Color) {
        let s = self.s;
        draw_line(a.x * s, a.y * s, b.x * s, b.y * s, thick * s, c);
    }
    /// Joined lines with round corners.
    pub fn path(&self, pts: &[Vec2], thick: f32, c: Color) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], thick, c);
        }
        if thick > 2.5 {
            for p in pts {
                self.disc(*p, thick / 2.0, c);
            }
        }
    }
    pub fn dashed(&self, a: Vec2, b: Vec2, c: Color) {
        let len = a.distance(b);
        let dir = (b - a) / len.max(0.001);
        let mut d = 0.0;
        while d < len {
            self.line(a + dir * d, a + dir * (d + 6.0).min(len), 1.2, c);
            d += 11.0;
        }
    }
    pub fn fill(&self, r: Rect, c: Color) {
        let s = self.s;
        draw_rectangle(r.x * s, r.y * s, r.w * s, r.h * s, c);
    }
    pub fn frame(&self, r: Rect, thick: f32, c: Color) {
        let s = self.s;
        // macroquad draws half of the line outside the rectangle's edge.
        draw_rectangle_lines(r.x * s, r.y * s, r.w * s, r.h * s, thick * 2.0 * s, c);
    }
    pub fn disc(&self, p: Vec2, r: f32, c: Color) {
        draw_circle(p.x * self.s, p.y * self.s, r * self.s, c);
    }
    pub fn ring(&self, p: Vec2, r: f32, thick: f32, c: Color) {
        let pts: Vec<Vec2> = (0..=64).map(|i| p + Vec2::from_angle(i as f32 / 64.0 * std::f32::consts::TAU) * r).collect();
        for w in pts.windows(2) {
            self.line(w[0], w[1], thick, c);
        }
    }
    pub fn tri(&self, a: Vec2, b: Vec2, c: Vec2, col: Color) {
        draw_triangle(a * self.s, b * self.s, c * self.s, col);
    }
    /// An arrow from `a` to `b`. Very short ones are left out.
    pub fn arrow(&self, a: Vec2, b: Vec2, thick: f32, c: Color) {
        let d = b - a;
        if d.length() < 3.0 {
            return;
        }
        let dir = d.normalize();
        let head = (thick * 2.6).min(d.length());
        let neck = b - dir * head;
        self.line(a, neck, thick, c);
        self.tri(b, neck + dir.perp() * head * 0.6, neck - dir.perp() * head * 0.6, c);
    }

    pub fn width(&self, t: &str, size: f32) -> f32 {
        measure_text(t, None, (size * self.s).round().max(1.0) as u16, 1.0).width / self.s
    }
    /// `y` is the line the letters stand on.
    pub fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        draw_text(t, (x * self.s).round(), (y * self.s).round(), (size * self.s).round(), c);
    }
    pub fn center(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(t, x - self.width(t, size) / 2.0, y, size, c);
    }
    /// Text broken into lines that fit. Returns the y below the last line.
    pub fn wrap(&self, t: &str, x: f32, mut y: f32, max_w: f32, size: f32, c: Color) -> f32 {
        let mut line = String::new();
        for word in t.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if self.width(&longer, size) > max_w && !line.is_empty() {
                self.text(&line, x, y, size, c);
                y += size * 1.15;
                line = word.to_string();
            } else {
                line = longer;
            }
        }
        self.text(&line, x, y, size, c);
        y + size * 1.15
    }

    /// Returns true when clicked. A chosen button gets a filled face AND a
    /// solid square, so colour is never the only sign.
    pub fn button(&self, r: Rect, label: &str, chosen: bool) -> bool {
        let over = r.contains(self.mouse);
        self.fill(r, if chosen { FAINT } else if over { PAPER_LIGHT } else { PAPER_DARK });
        self.frame(r, if over || chosen { 1.6 } else { 0.8 }, if over || chosen { INK } else { DIM });
        let size = (r.h * 0.58).min(20.0);
        // Shrink long labels rather than letting them spill out.
        let size = size * ((r.w - 14.0) / self.width(label, size)).min(1.0);
        self.center(label, r.x + r.w / 2.0, r.y + r.h / 2.0 + size * 0.3, size, INK);
        if chosen {
            self.fill(Rect::new(r.x + 4.0, r.y + 4.0, 6.0, 6.0), INK);
        }
        over && self.pressed
    }

    pub fn paper(&self) {
        clear_background(PAPER);
        let mut i = 0;
        while (i as f32) * 20.0 < self.w.max(self.h) {
            let d = i as f32 * 20.0;
            let c = Color::new(0.3, 0.5, 0.8, if i % 5 == 0 { 0.16 } else { 0.07 });
            self.line(vec2(d, 0.0), vec2(d, self.h), 1.0, c);
            self.line(vec2(0.0, d), vec2(self.w, d), 1.0, c);
            i += 1;
        }
    }
}

pub fn fade(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub fn blend(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * t.clamp(0.0, 1.0);
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}
