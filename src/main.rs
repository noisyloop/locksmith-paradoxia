//! Locksmith Paradoxia: a workshop trainer that shows how locks work.
//!
//! Where to look:
//!   config.rs    every number you can tweak
//!   locks/       the locks themselves, with no graphics or sound
//!   feedback.rs  what a hand can feel
//!   session.rs   turns a moving hand into steps
//!   app.rs       screens, modes and controls
//!   render.rs    draws the locks
mod app;
mod audio;
mod config;
mod demo;
mod desktop;
mod doors;
mod feedback;
mod icon;
mod locks;
mod render;
mod rng;
mod save;
mod score;
mod session;
#[cfg(test)]
mod solver;
mod tutorial;
mod ui;

use macroquad::prelude::*;

fn window() -> Conf {
    let (w, h) = demo::window_size().unwrap_or((1200, 750));
    Conf {
        window_title: "Locksmith Paradoxia".into(),
        window_width: w,
        window_height: h,
        sample_count: 4, // smooth edges
        icon: Some(icon::window_icon()),
        platform: miniquad::conf::Platform { linux_wm_class: desktop::APP_ID, ..Default::default() },
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    desktop::register();
    let mut app = app::App::new(audio::Audio::new().await);
    if demo::run(&mut app).await {
        return;
    }
    // Esc is ours: it opens the menu instead of closing the window.
    while !app.quit {
        // After a pause (a dragged window, a sleeping laptop) don't jump ahead.
        app.frame(get_frame_time().min(0.05));
        next_frame().await;
    }
}
