//! A scripted tour that saves screenshots, to check the game on a computer
//! without a screen:
//!
//!   LOCKSMITH_AUTOSHOT=/tmp/shot xvfb-run -a target/release/locksmith-paradoxia
//!
//! `LOCKSMITH_SIZE=960x600` sets the window size. Normal play never comes here.
use crate::app::{App, Mode, Screen};
use crate::feedback::Event;
use crate::locks::common::Level;
use crate::locks::{Bench, Lock};
use macroquad::prelude::*;

pub fn window_size() -> Option<(i32, i32)> {
    let v = std::env::var("LOCKSMITH_SIZE").ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

async fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        app.frame(1.0 / 60.0);
        next_frame().await;
    }
}

async fn shot(app: &mut App, prefix: &str, name: &str) {
    app.frame(1.0 / 60.0);
    // Read the picture before next_frame shows it and starts a new one.
    get_screen_data().export_png(&format!("{prefix}_{name}.png"));
    next_frame().await;
}

/// Turns the binding part until something clicks. Returns false when open.
async fn seat_one(app: &mut App) -> bool {
    for _ in 0..60 {
        let Some(p) = app.session.lock.binding() else { break };
        if !app.session.bench().is_dial() {
            app.session.select(p);
        }
        let before = app.session.stats.seats + app.session.stats.false_clicks;
        // Wafers may need to go down, so this looks up which way.
        let down = matches!(&app.session.lock, Lock::Slide(l) if l.notches[p].true_gate < l.at[p]);
        let relocks = app.session.stats.relocks;
        app.session.tap(if down { -1 } else { 1 });
        frames(app, 14).await;
        if app.session.stats.relocks > relocks {
            break;
        }
        if app.session.stats.seats + app.session.stats.false_clicks > before {
            break;
        }
    }
    !app.session.lock.is_open()
}

/// Returns true if this was a demo run.
pub async fn run(app: &mut App) -> bool {
    let Ok(prefix) = std::env::var("LOCKSMITH_AUTOSHOT") else { return false };
    let p = prefix.as_str();
    // Some drivers need a moment before the first picture is right.
    frames(app, 10).await;
    shot(app, p, "menu").await;

    app.start(Bench::Wheel, Mode::Practice, Level::Medium, 7);
    frames(app, 20).await;
    shot(app, p, "wheel_rest").await;
    app.session.set_pull(40.0);
    frames(app, 40).await;
    seat_one(app).await;
    frames(app, 5).await;
    shot(app, p, "wheel_seat").await;
    frames(app, 60).await;
    app.zoom = true;
    shot(app, p, "wheel_zoom").await;
    app.zoom = false;
    let part = app.session.lock.binding().unwrap_or(0);
    app.session.select(part);
    app.session.push(2.0);
    frames(app, 3).await;
    shot(app, p, "wheel_drag").await;
    while seat_one(app).await {}
    frames(app, 25).await;
    shot(app, p, "wheel_open").await;
    frames(app, 120).await;
    shot(app, p, "wheel_result").await;

    app.start(Bench::Wheel, Mode::Blind, Level::Hard, 7);
    app.session.set_pull(30.0);
    seat_one(app).await;
    app.session.push(-2.0);
    frames(app, 3).await;
    shot(app, p, "wheel_blind").await;

    app.start(Bench::Dial, Mode::Practice, Level::Easy, 3);
    frames(app, 20).await;
    shot(app, p, "dial_rest").await;
    let numbers = match &app.session.lock {
        Lock::Dial(l) => [0, 1, 2].map(|d| l.notches[d].true_gate),
        _ => [0; 3],
    };
    // Right, left, right, through the same hand the player uses.
    for (k, (dir, extra)) in [(-1, 80), (1, 40), (-1, 0)].into_iter().enumerate() {
        let at = app.session.lock.position(0);
        let n = ((numbers[k] - at) * dir).rem_euclid(40) + extra;
        for _ in 0..n {
            app.session.tap(dir);
            frames(app, 2).await;
        }
        frames(app, 20).await;
        if k == 1 {
            app.session.set_pull(30.0);
            frames(app, 30).await;
            shot(app, p, "dial_two").await;
        }
    }
    frames(app, 150).await;
    shot(app, p, "dial_result").await;
    app.start(Bench::Dial, Mode::Blind, Level::Medium, 3);
    frames(app, 10).await;
    shot(app, p, "dial_blind").await;

    app.start(Bench::Pin, Mode::Practice, Level::Hard, 11);
    frames(app, 20).await;
    shot(app, p, "pin_rest").await;
    app.session.set_pull(28.0);
    frames(app, 20).await;
    let mut shown_false = false;
    while seat_one(app).await {
        if app.session.stats.false_clicks > 0 && !shown_false {
            shown_false = true;
            frames(app, 40).await;
            shot(app, p, "pin_false").await;
        }
    }
    frames(app, 160).await;
    shot(app, p, "pin_result").await;
    app.start(Bench::Pin, Mode::Practice, Level::Easy, 11);
    app.session.set_pull(28.0);
    let part = app.session.lock.binding().unwrap_or(0);
    app.session.select(part);
    while app.session.stats.oversets == 0 {
        app.session.tap(1);
        frames(app, 12).await;
    }
    shot(app, p, "pin_overset").await;
    app.start(Bench::Pin, Mode::Challenge, Level::Easy, 11);
    app.session.set_pull(28.0);
    frames(app, 10).await;
    shot(app, p, "pin_outside").await;

    for (bench, name) in [(Bench::Wafer, "wafer"), (Bench::Lever, "lever"), (Bench::Disc, "disc"), (Bench::Tube, "tube")] {
        app.start(bench, Mode::Practice, Level::Hard, 5);
        app.session.set_pull(28.0);
        frames(app, 20).await;
        seat_one(app).await;
        seat_one(app).await;
        frames(app, 40).await;
        shot(app, p, name).await;
        let mut left = 80;
        while left > 0 && seat_one(app).await {
            left -= 1;
        }
        frames(app, 160).await;
        shot(app, p, &format!("{name}_result")).await;
        app.start(bench, Mode::Challenge, Level::Easy, 5);
        frames(app, 5).await;
        shot(app, p, &format!("{name}_outside")).await;
    }
    for (mode, name) in [(Mode::Practice, "safe"), (Mode::Blind, "safe_blind")] {
        app.start(Bench::Safe, mode, Level::Hard, 5);
        for k in 0..520 {
            if k == 250 {
                app.session.set_pull(25.0);
            }
            app.session.tap(if k < 400 { -1 } else { 1 });
            if k % 4 == 0 || k > 380 {
                frames(app, 1).await;
            } else {
                app.session.update(0.05);
            }
        }
        frames(app, 20).await;
        shot(app, p, name).await;
    }
    app.screen = Screen::Doors;
    for k in 0..crate::doors::DOORS.len() {
        app.doors.door = k;
        app.doors.picked = Some(1);
        shot(app, p, &format!("door_{k}")).await;
    }

    for bench in Bench::ALL {
        app.start(bench, Mode::Learn, Level::Easy, 1);
        frames(app, 10).await;
        shot(app, p, &format!("learn_{}", bench as usize)).await;
    }
    app.session.events.push(Event::Jam);
    frames(app, 3).await;
    app.help = true;
    shot(app, p, "help").await;
    app.help = false;
    app.screen = Screen::RealLocks;
    shot(app, p, "real_locks").await;
    app.screen = Screen::Summary;
    shot(app, p, "summary").await;
    true
}
