//! The icon: a padlock on blueprint paper, drawn in code. The window gets it as
//! pixels and the app menu gets it as an SVG (a text file), so there is no
//! picture file to ship.
use macroquad::miniquad::conf::Icon;

/// Is (x, y) inside the shape? Coordinates run from 0 to 1.
fn color(x: f32, y: f32) -> [u8; 4] {
    let (dx, dy) = ((x - 0.5).abs(), (y - 0.5).abs());
    let corner = (dx - 0.32).max(0.0).hypot((dy - 0.32).max(0.0));
    if corner > 0.16 {
        return [0, 0, 0, 0];
    }
    let r = dx.hypot(y - 0.40);
    let shackle = (0.13..=0.20).contains(&r) && y <= 0.40 || (0.13..=0.20).contains(&dx) && (0.40..0.50).contains(&y);
    let body = dx < 0.27 && (0.48..0.82).contains(&y);
    let window = body && (0.57..0.73).contains(&y) && [0.32, 0.44, 0.56, 0.68].iter().any(|c: &f32| (x - c).abs() < 0.045);
    match () {
        _ if window => [255, 184, 64, 255],
        _ if shackle || body => [230, 242, 255, 255],
        _ => [13, 38, 79, 255],
    }
}

fn pixels<const BYTES: usize>(size: usize) -> [u8; BYTES] {
    let mut out = [0; BYTES];
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // Average 16 points per pixel for smooth edges.
        let mut sum = [0u32; 4];
        for k in 0..16 {
            let x = ((i % size) as f32 + (k % 4) as f32 / 4.0 + 0.125) / size as f32;
            let y = ((i / size) as f32 + (k / 4) as f32 / 4.0 + 0.125) / size as f32;
            for (s, c) in sum.iter_mut().zip(color(x, y)) {
                *s += c as u32;
            }
        }
        for (p, s) in px.iter_mut().zip(sum) {
            *p = (s / 16) as u8;
        }
    }
    out
}

pub fn window_icon() -> Icon {
    Icon { small: pixels(16), medium: pixels(32), big: pixels(64) }
}

pub const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
<rect x="2" y="2" width="96" height="96" rx="16" fill="#0d264f"/>
<path d="M33.5 50V40a16.5 16.5 0 0 1 33 0v10" fill="none" stroke="#e6f2ff" stroke-width="7"/>
<rect x="23" y="48" width="54" height="34" rx="3" fill="#e6f2ff"/>
<g fill="#ffb840"><rect x="27.5" y="57" width="9" height="16"/><rect x="39.5" y="57" width="9" height="16"/><rect x="51.5" y="57" width="9" height="16"/><rect x="63.5" y="57" width="9" height="16"/></g>
</svg>
"##;
