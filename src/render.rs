//! Draws the locks. It reads the lock and never changes it.
//!
//! The wheels and the dial share one picture, because inside they are the same
//! machine: notched discs, with pegs on a crossbar that the shackle lifts.
use crate::config::*;
use crate::feedback::{binding_drag, zone, Zone};
use crate::locks::common::Notches;
use crate::locks::dial::DialLock;
use crate::locks::pin::{Pin, PinLock, PinState, Trick};
use crate::locks::safe::SafeLock;
use crate::locks::slide::{Kind, SlideLock};
use crate::locks::{Bench, Lock};
use crate::session::Session;
use crate::ui::*;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// How far the drawn shackle rises for one seated part. Real steps are
/// hundredths of a millimetre; here they are big enough to see.
const STEP: f32 = 6.0;

/// Disc detainers have more and smaller discs, so their steps are smaller too.
fn step_size(bench: Bench) -> f32 {
    if bench == Bench::Disc { 2.6 } else { STEP }
}
/// The gap you see between pegs and discs when nobody pulls.
const REST: f32 = -8.0;

/// Smoothed values, so that load visibly moves instead of jumping.
pub struct View {
    lift: f32,
    force: Vec<f32>,
    /// Seconds since each part clicked, for the ring around it.
    ring: Vec<f32>,
    zoom_lift: f32,
}

impl View {
    pub fn new(s: &Session) -> View {
        let n = s.lock.order().len();
        View { lift: REST, force: vec![0.0; n], ring: vec![9.0; n], zoom_lift: -14.0 }
    }

    pub fn clicked(&mut self, inner_part: usize) {
        self.ring[inner_part] = 0.0;
    }

    pub fn update(&mut self, s: &Session, dt: f32) {
        let ease = |v: &mut f32, to: f32, rate: f32| *v += (to - *v) * (1.0 - (-rate * dt).exp());
        let pulled = s.lock.pull() >= PULL_MIN;
        let lift = if s.lock.is_open() {
            if s.bench() == Bench::Disc { 24.0 } else { 38.0 }
        } else if pulled {
            s.lock.feedback().rise * step_size(s.bench())
        } else {
            // Even a light pull closes the gap a little.
            REST * (1.0 - 0.6 * s.lock.pull() / PULL_MIN)
        };
        ease(&mut self.lift, lift, 14.0);
        let binding = s.lock.binding();
        for (i, f) in self.force.iter_mut().enumerate() {
            let to = if binding == Some(i) { binding_drag(s.lock.pull()) } else { 0.0 };
            ease(f, to, 10.0);
        }
        for r in &mut self.ring {
            *r += dt;
        }
        let short_by = match (binding, sizes(&s.lock)) {
            (Some(b), z) => z[b] * ZOOM,
            (None, z) if pulled => z.iter().cloned().fold(0.0, f32::max) * ZOOM + 30.0,
            _ => -14.0,
        };
        ease(&mut self.zoom_lift, short_by, 10.0);
    }
}

/// Pixels per millimetre in the tolerance zoom.
const ZOOM: f32 = 620.0;

fn sizes(lock: &Lock) -> Vec<f32> {
    match lock {
        Lock::Wheel(l) => l.wheels.iter().map(|w| w.size).collect(),
        Lock::Dial(_) => vec![0.0, 0.03, 0.06],
        Lock::Pin(l) => l.pins.iter().map(|p| p.size).collect(),
        Lock::Slide(l) => l.sizes.clone(),
        Lock::Safe(_) => vec![0.0, 0.03, 0.06],
    }
}

fn inner_name(lock: &Lock, i: usize) -> String {
    match lock {
        Lock::Wheel(_) => format!("Wheel {}", i + 1),
        Lock::Dial(_) => format!("Disc {}", ["A", "B", "C"][i]),
        Lock::Pin(_) => format!("Pin {}", i + 1),
        Lock::Slide(l) => format!("{} {}", l.kind.name(), i + 1),
        Lock::Safe(_) => format!("Wheel {}", ["A", "B", "C"][i]),
    }
}

pub fn order_names(lock: &Lock) -> Vec<String> {
    lock.order().iter().map(|&i| inner_name(lock, i)).collect()
}

// ---------------------------------------------------------------- layout ---
// The mouse code uses these too, so what you see is what you can grab.

pub fn lock_area(ui: &Ui) -> Rect {
    Rect::new(24.0, 58.0, ui.w - 24.0 - 214.0, ui.h - 58.0 - 118.0)
}
pub fn gauge_bar(ui: &Ui) -> Rect {
    Rect::new(ui.w - 176.0, 92.0, 46.0, ui.h - 92.0 - 200.0)
}
/// Where you can grab the shackle.
pub fn shackle_grip(area: Rect, bench: Bench) -> Rect {
    match bench {
        Bench::Safe => Rect::new(0.0, 0.0, 0.0, 0.0), // nothing to grab but the gauge
        b if b.has_wrench() => Rect::new(area.x, area.y, 90.0, area.h),
        _ => Rect::new(area.x, area.y - 6.0, area.w, 84.0),
    }
}

fn disc_spots(area: Rect, n: usize) -> (f32, Vec<Vec2>) {
    let gap = area.w / n as f32;
    let r = (gap / 2.35).min((area.h - 236.0) / 2.0);
    // Share the spare height above and below.
    let spare = (area.h - 236.0 - 2.0 * r).max(0.0);
    let y = area.y + 84.0 + 56.0 + r + spare * 0.5;
    (r, (0..n).map(|i| vec2(area.x + gap * (i as f32 + 0.5), y)).collect())
}
fn wheel_spots(area: Rect, n: usize) -> (f32, Vec<Vec2>) {
    let inside = Rect::new(area.x + 34.0, area.y, area.w - 68.0, area.h);
    disc_spots(inside, n)
}
/// Which wheel is under the mouse?
pub fn wheel_at(area: Rect, n: usize, p: Vec2) -> Option<usize> {
    let (r, spots) = wheel_spots(area, n);
    spots.iter().position(|c| (p.x - c.x).abs() < r * 1.05 && p.y > area.y + 86.0 && p.y < area.y + area.h)
}
pub fn dial_spot(area: Rect, bench: Bench, see: bool) -> (Vec2, f32) {
    if bench == Bench::Safe {
        let r = (area.w * 0.215).min((area.h - 90.0) / 2.0);
        return (vec2(area.x + 26.0 + r, area.y + area.h / 2.0), r);
    }
    let r = (area.w * 0.19).min((area.h - 172.0) / 2.0);
    let x = if see { area.x + 40.0 + r } else { area.x + area.w / 2.0 };
    (vec2(x, area.y + 84.0 + (area.h - 84.0) / 2.0 - 4.0), r)
}

/// Length of an upper pin, in steps of lift.
const UPPER: f32 = 11.0;

struct PinSpots {
    /// Pixels per step of height.
    u: f32,
    x: Vec<f32>,
    shear: f32,
    /// Bottom of a pin that isn't lifted.
    floor: f32,
    half: f32,
}
fn pin_spots(area: Rect, n: usize) -> PinSpots {
    let u = area.h / 46.0;
    let left = area.x + 112.0;
    let gap = ((area.w - 112.0 - 206.0) / n as f32).min(110.0);
    PinSpots {
        u,
        x: (0..n).map(|i| left + gap * (i as f32 + 0.5)).collect(),
        shear: area.y + 24.0 * u,
        floor: area.y + 39.0 * u,
        half: (gap * 0.27).min(20.0),
    }
}
pub fn pin_at(area: Rect, n: usize, p: Vec2) -> Option<usize> {
    let s = pin_spots(area, n);
    let gap = s.x[1] - s.x[0];
    s.x.iter().position(|x| (p.x - x).abs() < gap / 2.0 && area.contains(p))
}
/// Pixels per step for whatever the pick is lifting.
pub fn pin_unit(area: Rect, bench: Bench) -> f32 {
    area.h / if bench == Bench::Pin || bench == Bench::Tube { 46.0 } else { 37.0 }
}

// ------------------------------------------------------------- the locks ---

/// `notes` is false in Blind mode, where even the safe's graph is up to you.
pub fn draw_lock(ui: &Ui, s: &Session, v: &View, see: bool, zoom: bool, notes: bool) {
    let area = lock_area(ui);
    if zoom {
        draw_zoom(ui, s, v, area);
        return;
    }
    match &s.lock {
        Lock::Wheel(_) | Lock::Slide(SlideLock { kind: Kind::Disc, .. }) => {
            let (notches, marks, shows) = match &s.lock {
                // A disc's whole travel is about a third of a turn.
                Lock::Slide(l) => (&l.notches, 36, None),
                Lock::Wheel(l) => (&l.notches, DIGITS, Some(DIGITS)),
                _ => return,
            };
            draw_shackle(ui, s, v, area, see);
            let (r, spots) = wheel_spots(area, notches.len());
            if see {
                let discs: Vec<Disc> = notches.iter().enumerate().map(|(i, n)| Disc { at: s.shown[i], notches: n, marks }).collect();
                draw_discs(ui, s, v, &discs, r, &spots);
            }
            for (i, c) in spots.iter().enumerate() {
                if see {
                    let w = Rect::new(c.x - 21.0, c.y - r - 48.0, 42.0, 34.0);
                    draw_digits(ui, w, s.shown[i], 28.0, false, shows);
                    draw_hand(ui, s, i, vec2(w.x + w.w + 5.0, w.y + w.h / 2.0), 14.0);
                } else {
                    let h = (area.h - 84.0 - 90.0).min(210.0);
                    let w = Rect::new(c.x - r * 0.55, area.y + 84.0 + (area.h - 84.0 - h) / 2.0, r * 1.1, h);
                    draw_digits(ui, w, s.shown[i], 60.0f32.min(r * 0.9), true, shows);
                    draw_hand(ui, s, i, vec2(w.x + w.w + 8.0, w.y + w.h / 2.0), 24.0);
                }
                if i == s.selected {
                    let y = if see { c.y - r - 51.0 } else { area.y + 104.0 };
                    ui.tri(vec2(c.x - 8.0, y - 8.0), vec2(c.x + 8.0, y - 8.0), vec2(c.x, y), INK);
                }
            }
        }
        Lock::Dial(l) => {
            draw_shackle(ui, s, v, area, see);
            if see {
                draw_dial_inside(ui, s, l, v, area);
            }
            draw_dial(ui, s, l, area, see); // in front of the crossbar
        }
        Lock::Pin(l) if see => draw_pins(ui, s, l, v, area),
        Lock::Slide(l) if see => draw_slides(ui, s, l, v, area),
        Lock::Pin(_) => draw_pins_outside(ui, s, (0, PIN_TOP), area),
        Lock::Slide(l) => draw_pins_outside(ui, s, l.kind.travel(), area),
        Lock::Safe(l) => draw_safe(ui, s, l, area, see, notes),
    }
}

/// Where the crossbar is: always 34 below the peg tips.
fn crossbar_y(discs_y: f32, r: f32, lift: f32) -> f32 {
    discs_y + r + 34.0 - lift
}

fn legs(area: Rect) -> (f32, f32) {
    (area.x + 16.0, area.x + area.w - 16.0)
}

fn draw_shackle(ui: &Ui, s: &Session, v: &View, area: Rect, see: bool) {
    let pull = s.lock.pull();
    // A heavy pull makes the shackle tremble: the only pull cue in Blind mode
    // besides the creak.
    let shake = ((pull - 45.0) / 55.0).max(0.0) * 1.8 * (ui.t * 70.0).sin();
    let (l, r) = legs(area);
    let (l, r) = (l + shake, r + shake);
    let top = area.y + 44.0 - v.lift;
    let body = area.y + 84.0;
    let spots = match s.bench() {
        Bench::Wheel | Bench::Disc => wheel_spots(area, s.lock.parts()),
        _ => dial_disc_spots(area),
    };
    let bar = crossbar_y(spots.1[0].y, spots.0, v.lift);
    // An open shackle swings free on one side.
    let open = s.lock.is_open() && v.lift > 20.0;
    let bottom = |x: f32| if open && x > area.x + area.w / 2.0 { body - 14.0 } else if see { bar } else { body };
    let body_rect = Rect::new(area.x, body, area.w, area.h - 84.0);
    ui.fill(body_rect, if see { fade(PAPER_DARK, 0.55) } else { PAPER_DARK });
    if !see {
        ui.frame(body_rect, 1.6, INK);
    }
    let pts = [vec2(l, bottom(l)), vec2(l, top + 16.0), vec2(l + 5.0, top + 5.0), vec2(l + 16.0, top), vec2(r - 16.0, top), vec2(r - 5.0, top + 5.0), vec2(r, top + 16.0), vec2(r, bottom(r))];
    ui.path(&pts, 13.0, INK);
    ui.path(&pts, 9.5, PAPER_LIGHT);
    if see {
        for e in [[vec2(area.x, body), vec2(area.x + area.w, body)], [vec2(area.x, area.y + area.h), vec2(area.x + area.w, area.y + area.h)], [vec2(area.x, body), vec2(area.x, area.y + area.h)], [vec2(area.x + area.w, body), vec2(area.x + area.w, area.y + area.h)]] {
            ui.dashed(e[0], e[1], DIM);
        }
    }
    if see {
        ui.text("Size differences are drawn far larger than life.", area.x + area.w - 330.0, area.y + area.h - 8.0, 14.0, DIM);
    }
    // Marks beside the shackle, so its rise can be read in any mode.
    for k in 0..=5 {
        let y = area.y + 44.0 - k as f32 * step_size(s.bench());
        ui.line(vec2(area.x + 40.0, y), vec2(area.x + if k == 0 { 58.0 } else { 50.0 }, y), 1.0, DIM);
    }
    let y = top + 6.5;
    ui.tri(vec2(area.x + 62.0, y - 6.5), vec2(area.x + 70.0, y - 11.0), vec2(area.x + 70.0, y - 2.0), INK);
    // The pull itself.
    let x = area.x + area.w / 2.0;
    if pull > 0.5 && see && !s.lock.is_open() {
        let len = 8.0 + pull * 0.36;
        ui.arrow(vec2(x, top + 58.0), vec2(x, top + 58.0 - len), 5.0, LOAD);
        ui.text(&format!("pull {pull:.0}"), x + 12.0, top + 36.0, 16.0, LOAD);
    }
}

/// A window with the digits rolling past.
///
/// `wrap` is how many digits there are before it starts again. None means the
/// part has ends, so nothing is shown beyond them.
fn draw_digits(ui: &Ui, r: Rect, at: f32, size: f32, neighbours: bool, wrap: Option<i32>) {
    ui.fill(r, PAPER_LIGHT);
    let c = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let gap = if neighbours { r.h * 0.36 } else { r.h };
    let base = at.round();
    for k in -2..=2 {
        let n = base + k as f32;
        let label = match wrap {
            Some(w) => (n as i32).rem_euclid(w),
            None if (0.0..=DISC_TRAVEL as f32).contains(&n) => n as i32,
            None => continue,
        };
        if !neighbours && k != 0 {
            continue; // a small window: only the nearest digit, nudged
        }
        let off = (n - at) * if neighbours { gap } else { 8.0 };
        let room = r.h / 2.0 - size * 0.32;
        if off.abs() <= room {
            let a = if neighbours { 1.0 - off.abs() / r.h * 1.7 } else { 1.0 };
            ui.center(&label.to_string(), c.x, c.y + off + size * 0.31, size, fade(INK, a));
        }
    }
    if neighbours {
        ui.line(vec2(r.x, c.y - gap * 0.52), vec2(r.x + r.w, c.y - gap * 0.52), 1.0, DIM);
        ui.line(vec2(r.x, c.y + gap * 0.52), vec2(r.x + r.w, c.y + gap * 0.52), 1.0, DIM);
    }
    ui.frame(r, 1.4, INK);
}

/// Your hand, tied to the part with a rubber band. The further the part lags
/// behind, the longer the band: that is drag you can see, even in Blind mode.
fn draw_hand(ui: &Ui, s: &Session, part: usize, at: Vec2, unit: f32) {
    if part != s.selected {
        return;
    }
    let lag = (s.hand[part] - s.shown[part]) * unit;
    ui.disc(at, 2.5, DIM);
    if lag.abs() > 1.5 {
        let hand = at + vec2(0.0, -lag);
        ui.line(at, hand, 3.0, LOAD);
        ui.ring(hand, 4.0, 1.5, LOAD);
    }
}

struct Disc<'a> {
    at: f32,
    notches: &'a Notches,
    marks: i32,
}

/// Distance from the middle to the rim at `turn` (in turns, 0 = at the peg).
fn rim(d: &Disc, r: f32, turn: f32) -> f32 {
    let away = |mark: i32| {
        let f = (turn - (mark as f32 - d.at) / d.marks as f32).rem_euclid(1.0);
        f.min(1.0 - f)
    };
    // The true gate is a deep square slot, a false gate a shallow V.
    let half = if d.marks == 36 { 0.012 } else { 0.022 };
    if away(d.notches.true_gate) < half {
        return r - 40.0f32.min(r * 0.5);
    }
    for (g, _) in &d.notches.false_gates {
        let a = away(*g);
        let wide = half * 1.18;
        if a < wide {
            return r - 11.0 * (1.0 - a / wide);
        }
    }
    r
}

fn draw_rim(ui: &Ui, d: &Disc, c: Vec2, r: f32) {
    const N: usize = 300;
    let pts: Vec<Vec2> = (0..=N)
        .map(|k| {
            let turn = k as f32 / N as f32;
            c + Vec2::from_angle(FRAC_PI_2 + turn * TAU) * rim(d, r, turn)
        })
        .collect();
    for w in pts.windows(2) {
        ui.tri(c, w[0], w[1], PAPER_LIGHT);
    }
    for w in pts.windows(2) {
        ui.line(w[0], w[1], 1.8, INK);
    }
}

fn draw_discs(ui: &Ui, s: &Session, v: &View, discs: &[Disc], r: f32, spots: &[Vec2]) {
    let order = s.lock.order();
    let load = s.lock.load();
    let open = s.lock.is_open();
    let bar = crossbar_y(spots[0].y, r, v.lift);
    let area = lock_area(ui);
    let (left, right) = legs(area);
    ui.path(&[vec2(left, bar), vec2(right, bar)], 9.0, INK);
    ui.path(&[vec2(left, bar), vec2(right, bar)], 6.0, PAPER_LIGHT);

    for (i, d) in discs.iter().enumerate() {
        let c = spots[i];
        let rank = order.iter().position(|&o| o == i).unwrap_or(0);
        // Smaller discs sit further from their pegs, so they touch later.
        let ri = r - rank as f32 * step_size(s.bench());
        draw_rim(ui, d, c, ri);
        // Numbers on the disc; the one that counts is at the bottom, by the peg.
        let every = d.marks / 10;
        for k in 0..10 {
            let mark = k * every;
            if d.marks == 36 || (d.marks == DIAL_MARKS && k % 2 == 1) {
                continue;
            }
            let a = FRAC_PI_2 + (mark as f32 - d.at) / d.marks as f32 * TAU;
            let p = c + Vec2::from_angle(a) * (r - 24.0) * 0.72;
            ui.center(&mark.to_string(), p.x, p.y + 5.0, 17.0, DIM);
        }
        ui.ring(c, 7.0, 1.4, INK);

        // The peg.
        let force = v.force[i];
        let col = blend(DIM, LOAD, force * 2.5);
        let tip = bar - 34.0;
        let seated = rank < load.seated;
        let bend = force * 7.0 * (1.0 + 0.12 * (ui.t * 30.0).sin());
        let pts: Vec<Vec2> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                vec2(c.x + (t * std::f32::consts::PI).sin() * bend, bar + (tip - bar) * t)
            })
            .collect();
        ui.path(&pts, 7.0, if seated { SEATED } else { col });
        if force > 0.03 {
            // Little sparks of contact, and an arrow as long as the force.
            for a in [-0.7f32, 0.7] {
                let d = vec2(a.sin(), 0.35);
                let p = vec2(c.x, tip);
                ui.line(p + d * 9.0, p + d * (10.0 + force * 9.0), 2.0, LOAD);
            }
            let x = c.x + 26.0;
            ui.arrow(vec2(x, bar - 4.0), vec2(x, bar - 4.0 - force * 32.0), 4.0, LOAD);
        }
        if v.ring[i] < 0.6 {
            let t = v.ring[i] / 0.6;
            ui.ring(vec2(c.x, tip), 6.0 + t * 26.0, 3.0 * (1.0 - t), fade(INK, 1.0 - t));
        }

        let (label, col) = if open || seated {
            ("SEATED", SEATED)
        } else if matches!(load.in_false, Some((p, _)) if p == i) {
            ("FALSE GATE", LOAD)
        } else if s.lock.binding() == Some(i) {
            ("BINDING", LOAD)
        } else {
            ("gap", DIM)
        };
        ui.center(&inner_name(&s.lock, i), c.x, bar + 22.0, 17.0, INK);
        ui.center(label, c.x, bar + 38.0, 16.0, col);
    }

    // Dots running from the shackle, along the crossbar, up the loaded peg.
    if let (Some(b), false) = (s.lock.binding(), open) {
        let x = spots[b].x;
        for from in [left, right] {
            let path = [vec2(from, area.y + 60.0 - v.lift), vec2(from, bar), vec2(x, bar), vec2(x, bar - 34.0)];
            flow(ui, &path, s.lock.pull());
        }
    }
}

fn flow(ui: &Ui, path: &[Vec2], pull: f32) {
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let gap = 34.0;
    let mut d = (ui.t * (25.0 + pull * 1.1)) % gap;
    while d < total {
        let mut left = d;
        for w in path.windows(2) {
            let len = w[0].distance(w[1]);
            if left <= len {
                ui.disc(w[0] + (w[1] - w[0]) * (left / len.max(0.001)), 1.6 + pull * 0.022, LOAD);
                break;
            }
            left -= len;
        }
        d += gap;
    }
}

// ------------------------------------------------------------------ dial ---

fn dial_disc_spots(area: Rect) -> (f32, Vec<Vec2>) {
    let (c, r) = dial_spot(area, Bench::Dial, true);
    let x = c.x + r + 26.0;
    disc_spots(Rect::new(x, area.y, area.x + area.w - 30.0 - x, area.h), 3)
}

fn draw_dial(ui: &Ui, s: &Session, l: &DialLock, area: Rect, see: bool) {
    let (c, r) = dial_spot(area, Bench::Dial, see);
    draw_dial_face(ui, s, c, r, DIAL_MARKS);
    let numbers = numbers(&l.known, &l.notches);
    ui.center(&format!("Numbers: {numbers}"), c.x, area.y + area.h - 12.0, 22.0, INK);
}

fn numbers(known: &[bool; 3], notches: &[Notches]) -> String {
    let n: Vec<String> = (0..3).map(|d| if known[d] { notches[d].true_gate.to_string() } else { "?".into() }).collect();
    n.join(" - ")
}

fn draw_dial_face(ui: &Ui, s: &Session, c: Vec2, r: f32, marks: i32) {
    let at = s.shown[0];
    let every = if marks == DIAL_MARKS { 5 } else { 10 };
    ui.disc(c, r, PAPER_DARK);
    ui.ring(c, r, 2.0, INK);
    ui.ring(c, r * 0.52, 1.4, INK);
    for m in 0..marks {
        let a = -FRAC_PI_2 + (m as f32 - at) / marks as f32 * TAU;
        let d = Vec2::from_angle(a);
        let long = m % every == 0;
        ui.line(c + d * r * 0.98, c + d * r * if long { 0.86 } else { 0.92 }, if long { 2.2 } else { 1.1 }, INK);
        if long {
            let p = c + d * r * 0.72;
            ui.center(&m.to_string(), p.x, p.y + 6.0, 20.0, INK);
        }
    }
    // Grip ridges, so the knob visibly turns with the dial.
    for k in 0..12 {
        let d = Vec2::from_angle(-at / marks as f32 * TAU + k as f32 / 12.0 * TAU);
        ui.line(c + d * r * 0.42, c + d * r * 0.5, 2.0, DIM);
    }
    ui.tri(c + vec2(-9.0, -r - 15.0), c + vec2(9.0, -r - 15.0), c + vec2(0.0, -r - 1.0), LOAD);
    ui.center(&(at.round() as i32).rem_euclid(marks).to_string(), c.x, c.y + 13.0, 42.0, INK);
    // Your hand, ahead of a stiff dial.
    let lag = s.hand[0] - s.shown[0];
    if lag.abs() > 0.3 {
        let (a0, a1) = (-FRAC_PI_2, -FRAC_PI_2 - lag / marks as f32 * TAU);
        let pts: Vec<Vec2> = (0..=10).map(|k| c + Vec2::from_angle(a0 + (a1 - a0) * k as f32 / 10.0) * (r + 7.0)).collect();
        ui.path(&pts, 3.0, LOAD);
        ui.ring(pts[10], 4.5, 1.5, LOAD);
    }
    ui.text("RIGHT", c.x + r * 0.62, c.y - r * 0.98, 15.0, DIM);
    let left_w = ui.width("LEFT", 15.0);
    ui.text("LEFT", c.x - r * 0.62 - left_w, c.y - r * 0.98, 15.0, DIM);
}

fn draw_dial_inside(ui: &Ui, s: &Session, l: &DialLock, v: &View, area: Rect) {
    let (r, spots) = dial_disc_spots(area);
    // The lock moves in whole marks, but the picture moves smoothly, so apply
    // the same pick-up rule to the smooth dial position.
    let turn = DIAL_MARKS as f32;
    let c = s.shown[0];
    let b = (l.discs_at[1] as f32).clamp(c - turn, c);
    let a = (l.discs_at[0] as f32).clamp(b - turn, b);
    let at = [a, b, c];
    let discs: Vec<Disc> = (0..3).map(|i| Disc { at: at[i], notches: &l.notches[i], marks: DIAL_MARKS }).collect();
    draw_discs(ui, s, v, &discs, r, &spots);
    for i in 0..3 {
        let y = spots[i].y - r - 30.0;
        ui.center(&(at[i].round() as i32).rem_euclid(DIAL_MARKS).to_string(), spots[i].x, y + 8.0, 28.0, INK);
    }
    // C pushes B, B pushes A. Show the link as a solid arrow or a broken line.
    let pushing = l.pushing();
    for (k, name) in [(0, "pushes B"), (1, "pushes A")] {
        let (from, to) = (spots[2 - k], spots[1 - k]);
        let y = spots[0].y - r - 44.0;
        let (p, q) = (vec2(from.x - 24.0, y + 14.0), vec2(to.x + 24.0, y + 14.0));
        let mid = (p.x + q.x) / 2.0;
        if pushing[k] == 0 {
            ui.dashed(p, q, DIM);
            ui.center("slack", mid, y + 4.0, 15.0, DIM);
        } else {
            ui.arrow(p, q, 3.0, SEATED);
            ui.center(name, mid, y + 4.0, 15.0, SEATED);
        }
    }
}

// ------------------------------------------------------------------ pins ---

fn draw_wrench(ui: &Ui, x: f32, y: f32, long: f32, s: &Session, v_turn: f32) {
    let pull = s.lock.pull();
    let shake = ((pull - 45.0) / 55.0).max(0.0) * 1.5 * (ui.t * 70.0).sin();
    // The short foot of the L sits in the keyway, the long arm hangs down.
    let end = vec2(x - 10.0 - pull * 0.28 + shake - v_turn, y + long);
    let pts = [vec2(x + 36.0, y), vec2(x, y), end];
    ui.path(&pts, 9.0, INK);
    ui.path(&pts, 6.0, PAPER_LIGHT);
    ui.text("wrench", (end.x - 12.0).max(4.0), end.y + 18.0, 16.0, DIM);
}

fn draw_pins(ui: &Ui, s: &Session, l: &PinLock, v: &View, area: Rect) {
    let g = pin_spots(area, l.pins.len());
    let u = g.u;
    let (x0, x1) = (area.x + 104.0, area.x + area.w - 140.0);
    let slide = v.lift.max(0.0) * 0.28;
    let load = l.load();

    let housing = Rect::new(x0, area.y + 2.0 * u, x1 - x0, 22.0 * u);
    let core = Rect::new(x0, g.shear, x1 - x0, 16.0 * u);
    ui.fill(housing, PAPER_DARK);
    ui.fill(core, PAPER_LIGHT);
    ui.frame(housing, 1.2, DIM);
    ui.frame(core, 1.2, INK);
    ui.text("housing", x1 - 62.0, housing.y + 16.0, 16.0, DIM);
    ui.text("core", x1 - 40.0, core.y + core.h - 8.0, 16.0, DIM);

    for (i, p) in l.pins.iter().enumerate() {
        let (x, w) = (g.x[i], g.half);
        let h = s.shown[i].clamp(0.0, PIN_TOP as f32);
        let set = l.state[i] == PinState::Set;
        let force = v.force[i];
        // The two halves of the hole. The core half slides as the core turns.
        let cx = x + slide;
        ui.fill(Rect::new(x - w - 2.0, area.y + 3.0 * u, w * 2.0 + 4.0, 21.0 * u), PAPER);
        ui.fill(Rect::new(cx - w - 2.0, g.shear, w * 2.0 + 4.0, 15.0 * u + 4.0), PAPER);

        let cut = g.shear + (p.set_at as f32 - h) * u; // where the two pins meet
        let bottom = g.floor - h * u;
        // Lower pin: numbers on it would be the key's cuts, so lengths differ.
        let key = [vec2(cx - w, cut), vec2(cx + w, cut), vec2(cx + w, bottom - 7.0), vec2(cx, bottom), vec2(cx - w, bottom - 7.0), vec2(cx - w, cut)];
        ui.fill(Rect::new(cx - w, cut, w * 2.0, bottom - 7.0 - cut), PAPER_LIGHT);
        ui.tri(key[2], key[3], key[4], PAPER_LIGHT);
        ui.path(&key, 1.6, INK);

        // Upper pin. Once set it rests on the ledge, whatever the lower one does.
        let foot = if set { g.shear.min(cut) } else { cut };
        // Longer than any pin has to be lifted, so it always blocks the shear
        // line until its foot gets there.
        let head = foot - UPPER * u;
        let col = if set { SEATED } else { blend(INK, LOAD, force * 2.5) };
        let lean = force * 3.0;
        // The outline as (height above the foot, half width), bottom to top.
        let side: Vec<(f32, f32)> = outline(p).into_iter().map(|(up, wide)| (up * u, wide * w)).collect();
        let edge = |k: f32| -> Vec<Vec2> { side.iter().map(|&(up, half)| vec2(x + lean * up / (UPPER * u) + k * half, foot - up)).collect() };
        let (a, b) = (edge(-1.0), edge(1.0));
        for k in 0..a.len() - 1 {
            ui.tri(a[k], b[k], a[k + 1], PAPER_LIGHT);
            ui.tri(b[k], b[k + 1], a[k + 1], PAPER_LIGHT);
        }
        ui.path(&a, 1.8, col);
        ui.path(&b, 1.8, col);
        ui.line(a[0], b[0], 1.8, col);
        ui.line(a[a.len() - 1], b[b.len() - 1], 1.8, col);
        // The spring.
        let roof = area.y + 3.0 * u;
        let coils: Vec<Vec2> = (0..=10).map(|k| vec2(x + if k % 2 == 0 { -w * 0.7 } else { w * 0.7 }, head + (roof - head) * k as f32 / 10.0)).collect();
        ui.path(&coils, 1.3, DIM);

        if force > 0.03 {
            // The core pushes sideways, right at the shear line.
            let y = g.shear + 7.0;
            ui.arrow(vec2(cx - w - 6.0 - force * 26.0, y), vec2(cx - w - 1.0, y), 4.5, LOAD);
        }
        if v.ring[i] < 0.6 {
            let t = v.ring[i] / 0.6;
            ui.ring(vec2(x, g.shear), 8.0 + t * 30.0, 3.0 * (1.0 - t), fade(INK, 1.0 - t));
        }
        let (label, col) = if l.state[i] == PinState::Overset {
            ("OVERSET", WARN)
        } else if set {
            ("SET", SEATED)
        } else if matches!(load.in_false, Some((f, _)) if f == i) {
            ("FALSE SET", LOAD)
        } else if s.lock.binding() == Some(i) {
            ("BINDING", LOAD)
        } else {
            ("springy", DIM)
        };
        ui.center(label, x, area.y + u * 1.4, 16.0, col);
        ui.center(&format!("{}", i + 1), x, core.y + core.h + 16.0, 18.0, if i == s.selected { INK } else { DIM });
    }
    // Shear line on top of everything: it is what you aim at.
    ui.dashed(vec2(x0 - 10.0, g.shear), vec2(x1 + 6.0, g.shear), SEATED);
    ui.text("shear line", x1 + 10.0, g.shear + 5.0, 17.0, SEATED);

    // The pick. Its tip is under the chosen pin.
    let px = g.x[s.selected] + slide;
    let tip = g.floor - s.shown[s.selected].max(0.0) * u + 3.0;
    let shaft = g.floor + 12.0;
    let pts = [vec2(area.x + 30.0, shaft + 10.0), vec2(px - 26.0, shaft), vec2(px - 6.0, shaft - 2.0), vec2(px, tip)];
    ui.path(&pts, 4.5, INK);
    ui.text("pick", area.x + 30.0, shaft + 28.0, 16.0, DIM);
    let lag = (s.hand[s.selected] - s.shown[s.selected]) * u;
    if lag.abs() > 1.5 {
        ui.line(vec2(px + 10.0, tip), vec2(px + 10.0, tip - lag), 3.0, LOAD);
        ui.ring(vec2(px + 10.0, tip - lag), 4.0, 1.5, LOAD);
    }

    if l.rounds > 1 {
        ui.center("The ring of pins, unrolled", (x0 + x1) / 2.0, area.y + area.h - 8.0, 15.0, DIM);
    }
    draw_wrench(ui, area.x + 74.0, g.shear + 4.0 * u, 7.0 * u, s, slide);
    if s.lock.pull() > 0.5 {
        let y = g.shear + 11.0 * u;
        let len = 8.0 + s.lock.pull() * 0.3;
        ui.arrow(vec2(area.x + 26.0, y), vec2(area.x + 26.0 - len, y), 5.0, LOAD);
    }
    // The same lock from the front, to show how far the core has turned.
    draw_core(ui, s, v.lift, vec2(area.x + area.w - 58.0, area.y + area.h * 0.24), 50.0);
}

/// The shape of an upper pin, from its foot up. Heights are in steps, widths
/// are a share of the full width.
fn outline(p: &Pin) -> Vec<(f32, f32)> {
    // The flange under a waist is as tall as the catch is early.
    let f = p.catches.first().map_or(0.0, |c| (p.set_at - c.0) as f32);
    match p.trick {
        Trick::Plain => vec![(0.0, 1.0), (UPPER, 1.0)],
        Trick::Spool => vec![(0.0, 1.0), (f * 0.6, 1.0), (f, 0.5), (UPPER - f, 0.5), (UPPER - f * 0.6, 1.0), (UPPER, 1.0)],
        Trick::Mushroom => vec![(0.0, 1.0), (f * 0.6, 1.0), (f, 0.45), (UPPER - 1.5, 1.0), (UPPER, 1.0)],
        Trick::Serrated => {
            let mut v = vec![(0.0, 1.0)];
            for k in 1..=3 {
                v.extend([(k as f32 - 0.3, 1.0), (k as f32, 0.78), (k as f32 + 0.3, 1.0)]);
            }
            v.push((UPPER, 1.0));
            v
        }
    }
}

/// The front of the lock: a round core with a keyway, or a ring of pins.
fn draw_core(ui: &Ui, s: &Session, lift: f32, c: Vec2, r: f32) {
    if let Lock::Pin(l) = &s.lock {
        if l.rounds > 1 {
            let n = l.pins.len();
            let turn = l.round as f32 / n as f32 * TAU + lift.max(0.0) / STEP * 0.02;
            ui.disc(c, r, PAPER_DARK);
            ui.ring(c, r, 1.6, DIM);
            ui.disc(c, r * 0.42, PAPER_LIGHT);
            ui.ring(c, r * 0.42, 1.8, INK);
            for k in 0..n {
                // The holes stay put. The core turns past them.
                let p = c + Vec2::from_angle(-FRAC_PI_2 + k as f32 / n as f32 * TAU) * r * 0.7;
                ui.disc(p, r * 0.13, if k == s.selected { INK } else { PAPER_LIGHT });
                ui.ring(p, r * 0.13, 1.4, INK);
            }
            let m = Vec2::from_angle(-FRAC_PI_2 + turn);
            ui.line(c + m * r * 0.12, c + m * r * 0.4, 3.0, LOAD);
            ui.center(&format!("step {} of {}", l.round.min(l.rounds), l.rounds), c.x, c.y + r + 20.0, 16.0, DIM);
            return;
        }
    }
    let angle = if s.lock.is_open() { lift.max(0.0) / 38.0 * FRAC_PI_2 } else { lift.max(0.0) / STEP * 0.055 };
    ui.disc(c, r, PAPER_DARK);
    ui.ring(c, r, 1.6, DIM);
    ui.disc(c, r * 0.72, PAPER_LIGHT);
    ui.ring(c, r * 0.72, 1.8, INK);
    let d = Vec2::from_angle(FRAC_PI_2 + angle);
    ui.line(c - d * r * 0.4, c + d * r * 0.5, r * 0.16, INK);
    ui.line(c - d * r * 0.36, c + d * r * 0.46, r * 0.1, PAPER);
    // Marks to read the turn from.
    for k in 0..=5 {
        let m = Vec2::from_angle(-FRAC_PI_2 + k as f32 * 0.055);
        ui.line(c + m * r * 0.76, c + m * r * if k == 0 { 0.96 } else { 0.86 }, 1.0, DIM);
    }
    let m = Vec2::from_angle(-FRAC_PI_2 + angle);
    ui.line(c + m * r * 0.5, c + m * r * 0.72, 3.0, INK);
}

fn draw_pins_outside(ui: &Ui, s: &Session, (low, high): (i32, i32), area: Rect) {
    let r = (area.h * 0.36).min(area.w * 0.2);
    let c = vec2(area.x + 130.0 + r, area.y + area.h * 0.46);
    // No smoothing by hidden knowledge here: only the turn you could see.
    let lift = if s.lock.is_open() { 38.0 } else { s.lock.feedback().rise * STEP };
    draw_core(ui, s, lift, c, r);
    draw_wrench(ui, c.x - 36.0, c.y + r * 0.3, r * 0.95, s, 0.0);

    // How deep your pick is. A hand can feel that, so it isn't cheating.
    let x0 = c.x + r + 60.0;
    let n = s.lock.parts();
    let gap = ((area.x + area.w - x0) / n as f32).min(80.0);
    let (top, bottom) = (area.y + 60.0, area.y + area.h - 60.0);
    ui.text("pick height", x0, top - 24.0, 18.0, DIM);
    for i in 0..n {
        let x = x0 + gap * (i as f32 + 0.5);
        ui.dashed(vec2(x, top), vec2(x, bottom), FAINT);
        ui.center(&format!("{}", i + 1), x, bottom + 24.0, 20.0, if i == s.selected { INK } else { DIM });
        if i == s.selected {
            let y = |h: f32| bottom - (h - low as f32) / (high - low) as f32 * (bottom - top);
            for k in low..=high {
                ui.line(vec2(x - 5.0, y(k as f32)), vec2(x + 5.0, y(k as f32)), 1.0, DIM);
            }
            let (at, hand) = (y(s.shown[i]), y(s.hand[i]));
            ui.fill(Rect::new(x - 14.0, at - 4.0, 28.0, 8.0), INK);
            if (at - hand).abs() > 1.5 {
                ui.line(vec2(x + 20.0, at), vec2(x + 20.0, hand), 3.0, LOAD);
                ui.ring(vec2(x + 20.0, hand), 4.0, 1.5, LOAD);
            }
        }
    }
}

// ---------------------------------------------------- wafers and levers ---

fn draw_slides(ui: &Ui, s: &Session, l: &SlideLock, v: &View, area: Rect) {
    let g = pin_spots(area, l.at.len());
    let u = pin_unit(area, s.bench());
    let wafer = l.kind == Kind::Wafer;
    let load = l.load();
    let (x0, x1) = (area.x + 104.0, area.x + area.w - 140.0);
    let w = g.half + 4.0;
    // Wafers: the middle of the core. Levers: the height of the bolt.
    let line = if wafer { area.y + area.h * 0.47 } else { area.y + 14.5 * u };
    let half = 5.5 * u; // half the height of the core, and of every wafer
    ui.fill(Rect::new(x0, area.y + 2.0 * u, x1 - x0, area.h - 4.5 * u), PAPER_DARK);
    ui.frame(Rect::new(x0, area.y + 2.0 * u, x1 - x0, area.h - 4.5 * u), 1.2, DIM);
    if wafer {
        ui.fill(Rect::new(x0, line - half, x1 - x0, half * 2.0), fade(FAINT, 0.5));
        ui.text("core", x1 - 40.0, line + half - 8.0, 16.0, DIM);
    }
    ui.text("housing", x1 - 62.0, area.y + 2.0 * u + 16.0, 16.0, DIM);

    for (i, n) in l.notches.iter().enumerate() {
        let x = g.x[i];
        let h = s.shown[i];
        let rank = l.order.iter().position(|&o| o == i).unwrap_or(0);
        let seated = l.open || rank < load.seated;
        let force = v.force[i];
        let col = if seated { SEATED } else { blend(INK, LOAD, force * 2.5) };
        let lean = force * 3.0;
        if wafer {
            // Flush means its ends are level with the edges of the core.
            let mid = line - (h - n.true_gate as f32) * u;
            let plate = Rect::new(x - w + lean, mid - half, w * 2.0, half * 2.0);
            ui.fill(plate, PAPER_LIGHT);
            ui.frame(plate, 1.8, col);
            // The hole the key goes through.
            let hole = Rect::new(plate.x + w * 0.45, mid - 2.4 * u, w * 1.1, 4.8 * u);
            ui.fill(hole, PAPER_DARK);
            ui.frame(hole, 1.2, DIM);
            for (at, _) in &n.false_gates {
                // A nick that meets the edge of the core at the false height.
                let off = (at - n.true_gate) as f32 * u;
                let y = if off > 0.0 { mid - half + off } else { mid + half + off };
                ui.line(vec2(plate.x, y), vec2(plate.x + 7.0, y), 4.0, PAPER_DARK);
                ui.line(vec2(plate.x + 7.0, y - 3.0), vec2(plate.x + 7.0, y + 3.0), 1.4, INK);
            }
            if force > 0.03 {
                // It rubs on whichever side sticks out.
                let y = if h > n.true_gate as f32 { line - half } else { line + half };
                ui.arrow(vec2(plate.x - 6.0 - force * 24.0, y), vec2(plate.x - 1.0, y), 4.5, LOAD);
            }
        } else {
            let top = line - (h + 2.0) * u;
            let left = x - w;
            let plate = Rect::new(left, top, w * 2.0 + 6.0, 14.0 * u);
            ui.fill(plate, PAPER_LIGHT);
            ui.frame(plate, 1.8, col);
            let slot = |at: i32, deep: f32| {
                let y = top + (at as f32 + 2.0) * u;
                let r = Rect::new(left - 1.0, y - u * 0.42, deep, u * 0.84);
                ui.fill(r, PAPER_DARK);
                ui.path(&[vec2(r.x, r.y), vec2(r.x + deep, r.y), vec2(r.x + deep, r.y + r.h), vec2(r.x, r.y + r.h)], 1.4, INK);
            };
            for (at, _) in &n.false_gates {
                slot(*at, 6.0);
            }
            slot(n.true_gate, w * 1.5);
            // The bolt's stump, pushed from the left.
            let tip = (left - 3.0 - rank as f32 * STEP + v.lift).min(left + w * 1.3);
            let stump = Rect::new(tip - 12.0, line - u * 0.3, 12.0, u * 0.6);
            ui.fill(stump, if seated { SEATED } else { blend(DIM, LOAD, force * 2.5) });
            let roof = area.y + 2.0 * u;
            let coils: Vec<Vec2> = (0..=6).map(|k| vec2(x + if k % 2 == 0 { -6.0 } else { 6.0 }, top + (roof - top) * k as f32 / 6.0)).collect();
            ui.path(&coils, 1.2, DIM);
            if force > 0.03 {
                let y = line + u * 1.3;
                ui.arrow(vec2(left - 5.0 - force * 24.0, y), vec2(left - 1.0, y), 4.5, LOAD);
            }
        }
        if v.ring[i] < 0.6 {
            let t = v.ring[i] / 0.6;
            ui.ring(vec2(x, line), 8.0 + t * 30.0, 3.0 * (1.0 - t), fade(INK, 1.0 - t));
        }
        let (label, col) = if seated {
            ("SEATED", SEATED)
        } else if matches!(load.in_false, Some((f, _)) if f == i) {
            ("FALSE GATE", LOAD)
        } else if s.lock.binding() == Some(i) {
            ("BINDING", LOAD)
        } else {
            ("springy", DIM)
        };
        ui.center(label, x, area.y + u * 1.4, 16.0, col);
        ui.center(&format!("{}", i + 1), x, area.y + area.h - 1.2 * u, 18.0, if i == s.selected { INK } else { DIM });
    }
    if wafer {
        for y in [line - half, line + half] {
            ui.dashed(vec2(x0 - 10.0, y), vec2(x1 + 6.0, y), SEATED);
        }
        ui.text("flush", x1 + 10.0, line - half + 5.0, 17.0, SEATED);
        ui.text("flush", x1 + 10.0, line + half + 5.0, 17.0, SEATED);
    } else {
        ui.dashed(vec2(x0 - 10.0, line), vec2(x1 + 6.0, line), SEATED);
        ui.text("bolt", x1 + 10.0, line + 5.0, 17.0, SEATED);
    }

    // The pick, pushing on the chosen plate.
    let i = s.selected;
    let (px, h) = (g.x[i], s.shown[i]);
    let tip = if wafer { line - (h - l.notches[i].true_gate as f32) * u } else { line - (h + 2.0) * u + 14.0 * u + 2.0 };
    let shaft = if wafer { line } else { line + 13.5 * u };
    ui.path(&[vec2(area.x + 20.0, shaft + 8.0), vec2(px - 30.0, shaft), vec2(px - 6.0, tip + 3.0), vec2(px, tip)], 4.5, INK);
    ui.text("pick", area.x + 20.0, shaft + 28.0, 16.0, DIM);
    let lag = (s.hand[i] - h) * u;
    if lag.abs() > 1.5 {
        ui.line(vec2(px + 10.0, tip), vec2(px + 10.0, tip - lag), 3.0, LOAD);
        ui.ring(vec2(px + 10.0, tip - lag), 4.0, 1.5, LOAD);
    }
    draw_wrench(ui, area.x + 74.0, area.y + 5.0 * u, 6.0 * u, s, 0.0);
    draw_core(ui, s, v.lift, vec2(area.x + area.w - 58.0, area.y + area.h * 0.17), 46.0);
}

// ------------------------------------------------------------------ safe ---

fn draw_safe(ui: &Ui, s: &Session, l: &SafeLock, area: Rect, see: bool, notes: bool) {
    let (c, r) = dial_spot(area, Bench::Safe, see);
    ui.fill(area, fade(PAPER_DARK, 0.55));
    ui.frame(area, 1.6, INK);
    draw_dial_face(ui, s, c, r, SAFE_MARKS);
    ui.center(&format!("Numbers: {}", numbers(&l.known, &l.notches)), c.x, area.y + area.h - 12.0, 22.0, INK);

    let x = c.x + r + 34.0;
    let right = Rect::new(x, area.y + 14.0, area.x + area.w - 16.0 - x, area.h - 28.0);
    // The reading, as a needle. It is all your fingers get, so it always shows.
    let reading = l.reading();
    ui.text("lever reading", right.x, right.y + 14.0, 17.0, INK);
    let bar = Rect::new(right.x + 118.0, right.y + 2.0, right.w - 118.0, 14.0);
    ui.fill(bar, PAPER_DARK);
    ui.fill(Rect::new(bar.x, bar.y, bar.w * (reading / 1.4).min(1.0), bar.h), LOAD);
    ui.frame(bar, 1.0, INK);

    if see {
        let gap = right.w / 3.0;
        // Leave room below for the lever and the graph's caption.
        let dr = (gap / 2.3).min((right.h * 0.58 - 124.0) / 2.0);
        let y = right.y + 78.0 + dr;
        let turn = SAFE_MARKS as f32;
        let cc = s.shown[0];
        let b = (l.discs_at[1] as f32).clamp(cc - turn, cc);
        let a = (l.discs_at[0] as f32).clamp(b - turn, b);
        let at = [a, b, cc];
        let spot = |i: usize| vec2(right.x + gap * (i as f32 + 0.5), y);
        let fence = y + dr + if l.open { -10.0 } else if l.pull < PULL_MIN { 8.0 } else { 2.0 - reading * 3.0 };
        for i in 0..3 {
            draw_rim(ui, &Disc { at: at[i], notches: &l.notches[i], marks: SAFE_MARKS }, spot(i), dr);
            ui.ring(spot(i), 5.0, 1.3, INK);
            ui.center(&format!("{}: {}", ["A", "B", "C"][i], (at[i].round() as i32).rem_euclid(SAFE_MARKS)), spot(i).x, right.y + 66.0, 19.0, INK);
            ui.line(vec2(spot(i).x, fence), vec2(spot(i).x, fence + 14.0), 6.0, DIM);
        }
        ui.path(&[vec2(right.x, fence + 14.0), vec2(right.x + right.w, fence + 14.0)], 5.0, INK);
        for (k, p) in l.pushing().into_iter().enumerate() {
            let (from, to) = (spot(2 - k).x - 26.0, spot(1 - k).x + 26.0);
            let y = right.y + 46.0;
            if p == 0 {
                ui.dashed(vec2(from, y), vec2(to, y), DIM);
            } else {
                ui.arrow(vec2(from, y), vec2(to, y), 3.0, SEATED);
            }
        }
    }
    let h = (right.h * 0.42).min(220.0);
    let graph = Rect::new(right.x, right.y + right.h - h, right.w, h - 16.0);
    if !notes {
        ui.wrap("No graph in Blind mode. Get some paper and note the numbers where the reading jumps.", right.x, graph.y + 20.0, right.w, 18.0, DIM);
        return;
    }
    ui.fill(graph, PAPER_DARK);
    ui.frame(graph, 1.0, DIM);
    let px = |m: f32| graph.x + m / SAFE_MARKS as f32 * graph.w;
    let py = |v: f32| graph.y + graph.h * (1.0 - (v / 1.4).clamp(0.0, 1.0));
    for m in (0..SAFE_MARKS).step_by(10) {
        ui.line(vec2(px(m as f32), graph.y + graph.h - 5.0), vec2(px(m as f32), graph.y + graph.h), 1.0, DIM);
        ui.center(&m.to_string(), px(m as f32) + 2.0, graph.y + graph.h + 13.0, 14.0, DIM);
    }
    // All wheels together: pale bars. Fewer wheels: a bright line on top.
    for (m, v) in l.graph.together.iter().enumerate() {
        if let Some(v) = v {
            ui.line(vec2(px(m as f32), graph.y + graph.h), vec2(px(m as f32), py(*v)), graph.w / 130.0, fade(DIM, 0.6));
        }
    }
    for (m, w) in l.graph.apart.windows(2).enumerate() {
        if let [Some(a), Some(b)] = w {
            ui.line(vec2(px(m as f32), py(*a)), vec2(px(m as f32 + 1.0), py(*b)), 2.4, LOAD);
        }
    }
    let now = px(s.shown[0].rem_euclid(SAFE_MARKS as f32));
    ui.line(vec2(now, graph.y), vec2(now, graph.y + graph.h), 1.2, INK);
    ui.text("bars: all three wheels   line: this direction", graph.x, graph.y - 7.0, 15.0, DIM);
}

// ------------------------------------------------------------------ zoom ---

/// The edges of all parts side by side, hugely magnified.
fn draw_zoom(ui: &Ui, s: &Session, v: &View, area: Rect) {
    ui.fill(area, fade(PAPER_DARK, 0.7));
    ui.frame(area, 1.2, DIM);
    let pins = matches!(s.lock, Lock::Pin(_));
    ui.text("TOLERANCE ZOOM: the size differences, magnified", area.x + 16.0, area.y + 26.0, 20.0, INK);
    let why = if pins {
        "The holes are drilled slightly out of line, so the turning core reaches one pin first."
    } else {
        "All pegs rise together, but the parts aren't the same size. The biggest is touched first."
    };
    ui.wrap(why, area.x + 16.0, area.y + 48.0, area.w - 32.0, 17.0, DIM);
    let sizes = sizes(&s.lock);
    let n = sizes.len();
    let gap = (area.w - 40.0) / n as f32;
    let y0 = area.y + area.h - 90.0; // the edge of the biggest part
    let tip = y0 - v.zoom_lift;
    let seated = s.lock.load().seated;
    for i in 0..n {
        let x = area.x + 20.0 + gap * (i as f32 + 0.5);
        let w = gap * 0.34;
        let edge = y0 - sizes[i] * ZOOM;
        let rank = s.lock.order().iter().position(|&o| o == i).unwrap_or(0);
        let top = area.y + 84.0;
        ui.fill(Rect::new(x - w, top, w * 2.0, edge - top), PAPER_LIGHT);
        ui.frame(Rect::new(x - w, top, w * 2.0, edge - top), 1.4, INK);
        ui.center(&inner_name(&s.lock, i), x, top + 20.0, 18.0, INK);
        if rank < seated {
            // Its gate has come round, so the peg can go straight in.
            ui.fill(Rect::new(x - 13.0, top + 50.0, 26.0, edge - top - 48.0), PAPER_DARK);
            ui.frame(Rect::new(x - 13.0, top + 50.0, 26.0, edge - top - 50.0), 1.2, INK);
        }
        let force = v.force[i];
        let col = if rank < seated { SEATED } else { blend(DIM, LOAD, force * 2.5) };
        ui.fill(Rect::new(x - 8.0, tip, 16.0, area.y + area.h - 40.0 - tip), col);
        ui.dashed(vec2(x - w - 8.0, y0), vec2(x + w + 8.0, y0), DIM);
        let mm = ((tip - edge) / ZOOM).max(0.0);
        let (label, c) = if rank < seated {
            ("in its gate".to_string(), SEATED)
        } else if s.lock.binding() == Some(i) {
            ("TOUCHING".to_string(), LOAD)
        } else {
            (format!("gap {mm:.3} mm"), INK)
        };
        ui.center(&label, x, area.y + area.h - 14.0, 17.0, c);
    }
    let bar = area.y + area.h - 40.0;
    ui.path(&[vec2(area.x + 20.0, bar), vec2(area.x + area.w - 20.0, bar)], 6.0, INK);
}

// ----------------------------------------------------------------- gauge ---

pub fn draw_gauge(ui: &Ui, s: &Session, hidden: bool) {
    let r = gauge_bar(ui);
    let name = match s.bench() {
        Bench::Safe => "LEVER",
        b if b.has_wrench() => "WRENCH",
        _ => "PULL",
    };
    ui.text(name, r.x, r.y - 12.0, 22.0, INK);
    if hidden {
        let how = if s.bench() == Bench::Safe { "Gauge hidden. Listen to the creak." } else { "Gauge hidden. Listen to the creak and watch for trembling." };
        ui.wrap(how, r.x, r.y + 16.0, 158.0, 18.0, DIM);
        return;
    }
    let sweet = s.lock.sweet_end();
    let y = |p: f32| r.y + r.h * (1.0 - p / 100.0);
    let now = zone(s.lock.pull(), sweet);
    for (from, to, z) in [(0.0, PULL_MIN, Zone::Light), (PULL_MIN, sweet, Zone::Sweet), (sweet, PULL_JAM, Zone::Heavy), (PULL_JAM, 100.0, Zone::Jammed)] {
        let b = Rect::new(r.x, y(to), r.w, y(from) - y(to));
        ui.fill(b, PAPER_DARK);
        // A different pattern for each zone, so colour isn't needed.
        let (gap, c) = match z {
            Zone::Light => (0.0, DIM),
            Zone::Sweet => (0.0, SEATED),
            Zone::Heavy => (12.0, LOAD),
            Zone::Jammed => (5.0, WARN),
        };
        if z == Zone::Sweet {
            ui.fill(b, fade(SEATED, 0.28));
        }
        if gap > 0.0 {
            let mut d = b.y + gap;
            while d < b.y + b.h {
                ui.line(vec2(b.x, d), vec2(b.x + b.w, d), 1.5, fade(c, 0.7));
                d += gap;
            }
        }
        ui.frame(b, 1.0, INK);
        let on = z == now;
        let words = match z {
            Zone::Light => "too light",
            Zone::Sweet => "sweet spot",
            Zone::Heavy => "heavy",
            Zone::Jammed => "jammed",
        };
        ui.text(words, r.x + r.w + 26.0, b.y + b.h / 2.0 + 5.0, if on { 20.0 } else { 16.0 }, if on { INK } else { DIM });
    }
    let p = y(s.lock.pull());
    ui.line(vec2(r.x - 4.0, p), vec2(r.x + r.w + 4.0, p), 3.0, INK);
    ui.tri(vec2(r.x + r.w + 4.0, p), vec2(r.x + r.w + 16.0, p - 7.0), vec2(r.x + r.w + 16.0, p + 7.0), INK);
    ui.text(&format!("{:.0}  {}", s.lock.pull(), now.name()), r.x, r.y + r.h + 24.0, 20.0, INK);
}
