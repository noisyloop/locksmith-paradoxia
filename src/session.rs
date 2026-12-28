//! One lock in your hands: smooth movement, counters and undo.
//!
//! The lock itself only knows whole steps. This file turns a moving hand into
//! those steps. `hand` is where you are trying to put a part and `shown` is
//! where it really is; a dragging part follows slowly, and that lag is how you
//! feel the load through a mouse. Still no graphics here, so it is testable.
use crate::config::*;
use crate::feedback::{zone, Event, Zone};
use crate::locks::common::Difficulty;
use crate::locks::{Bench, Lock};

/// What you did, for the score and the tip.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub moves: u32,
    pub hints: u32,
    /// Jams and overset pins: both mean "too much force".
    pub jams: u32,
    pub false_clicks: u32,
    pub light_moves: u32,
    pub heavy_moves: u32,
    pub seconds: f32,
    // The rest is for the lessons.
    pub seats: u32,
    pub oversets: u32,
    pub relocks: u32,
    pub sweet_seconds: f32,
    /// One bit for each part you have put your hand on.
    pub touched: u32,
    /// Moves made on the binding part while in the sweet spot.
    pub binding_moves: u32,
}

pub struct Session {
    pub lock: Lock,
    pub seed: u64,
    pub difficulty: Difficulty,
    pub selected: usize,
    pub hand: Vec<f32>,
    pub shown: Vec<f32>,
    /// Hand movement still to be swallowed after a click (the part "falls in").
    catch: f32,
    pub stats: Stats,
    /// New events for the sound and the captions. Whoever shows them clears it.
    pub events: Vec<Event>,
    history: Vec<Lock>,
}

impl Session {
    pub fn new(bench: Bench, seed: u64, difficulty: Difficulty) -> Session {
        Session::with_lock(Lock::new(bench, seed, difficulty), seed, difficulty)
    }

    pub fn with_lock(lock: Lock, seed: u64, difficulty: Difficulty) -> Session {
        let mut s = Session {
            lock,
            seed,
            difficulty,
            selected: 0,
            hand: Vec::new(),
            shown: Vec::new(),
            catch: 0.0,
            stats: Stats { touched: 1, ..Stats::default() },
            events: Vec::new(),
            history: Vec::new(),
        };
        s.sync();
        s
    }

    pub fn bench(&self) -> Bench {
        self.lock.bench()
    }

    /// Put hand and picture exactly where the lock is.
    fn sync(&mut self) {
        self.hand = (0..self.lock.parts()).map(|p| self.lock.position(p) as f32).collect();
        self.shown = self.hand.clone();
    }

    pub fn select(&mut self, part: usize) {
        let part = part.min(self.lock.parts() - 1);
        if part != self.selected {
            // Let go of the old part where it is, not where your hand wanted it.
            let old = self.selected;
            self.hand[old] = self.lock.position(old) as f32;
            self.selected = part;
            self.catch = 0.0;
            self.lock.select(part);
        }
        self.stats.touched |= 1 << part;
    }

    /// Move your hand by some steps (fractions are fine: a mouse does that).
    pub fn push(&mut self, mut steps: f32) {
        if self.lock.is_open() {
            return;
        }
        if self.catch > 0.0 {
            let eaten = steps.abs().min(self.catch);
            self.catch -= eaten;
            steps -= eaten * steps.signum();
        }
        let p = self.selected;
        let lag = MAX_LAG[self.bench() as usize];
        self.hand[p] = (self.hand[p] + steps).clamp(self.shown[p] - lag, self.shown[p] + lag);
    }

    /// One tap of a key: exactly one step, and it always counts. A tap is a
    /// decision, so it isn't swallowed by a click the way a mouse drag is.
    pub fn tap(&mut self, dir: i32) {
        if self.lock.is_open() {
            return;
        }
        self.catch = 0.0;
        let p = self.selected;
        let lag = MAX_LAG[self.bench() as usize];
        self.hand[p] = (self.hand[p].round() + dir as f32).clamp(self.shown[p] - lag, self.shown[p] + lag);
    }

    /// Your hand has stopped: settle on the nearest whole step.
    pub fn rest(&mut self) {
        let p = self.selected;
        self.hand[p] = self.hand[p].round();
    }

    pub fn set_pull(&mut self, pull: f32) {
        let ev = self.lock.set_pull(pull);
        self.note(ev);
    }

    pub fn undo(&mut self) {
        if let Some(lock) = self.history.pop() {
            self.lock = lock;
            self.lock.select(self.selected);
            self.sync();
        }
    }

    pub fn update(&mut self, dt: f32) {
        if !self.lock.is_open() {
            self.stats.seconds += dt;
            if zone(self.lock.pull(), self.lock.sweet_end()) == Zone::Sweet {
                self.stats.sweet_seconds += dt;
            }
        }
        let drag = self.lock.feedback().drag;
        for p in 0..self.lock.parts() {
            let speed = FOLLOW_SPEED[self.bench() as usize] / (1.0 + drag[p] * DRAG_SLOWDOWN);
            if p != self.selected {
                // Nobody is holding it. It goes where the lock puts it (a pin
                // may have sprung back down).
                self.hand[p] = self.lock.position(p) as f32;
                self.shown[p] = toward(self.shown[p], self.hand[p], FOLLOW_SPEED[self.bench() as usize] * dt * 2.0);
                continue;
            }
            self.shown[p] = toward(self.shown[p], self.hand[p], speed * dt);
            // Past the halfway point the detent tips over to the next step.
            while (self.shown[p] - self.lock.position(p) as f32).abs() > 0.5 {
                let dir = if self.shown[p] > self.lock.position(p) as f32 { 1 } else { -1 };
                if !self.step(p, dir) {
                    break;
                }
            }
        }
    }

    /// Returns false if the part stopped moving here.
    fn step(&mut self, p: usize, dir: i32) -> bool {
        let before = self.lock.clone();
        let binding = self.lock.binding();
        let step = self.lock.step(p, dir);
        if !step.moved {
            // Pressed against something solid: it can lean, but not pass.
            let at = self.lock.position(p) as f32;
            self.shown[p] = at + dir as f32 * 0.45;
            self.hand[p] = at;
            return false;
        }
        self.history.push(before);
        if self.history.len() > 400 {
            self.history.remove(0);
        }
        self.stats.moves += 1;
        match zone(self.lock.pull(), self.lock.sweet_end()) {
            Zone::Light => self.stats.light_moves += 1,
            Zone::Sweet if binding == Some(p) => self.stats.binding_moves += 1,
            Zone::Heavy => self.stats.heavy_moves += 1,
            _ => {}
        }
        let stop = step.events.iter().any(|e| matches!(e, Event::Click { .. } | Event::Open | Event::Relock | Event::Overset { .. }));
        self.note(step.events);
        if (self.shown[p] - self.lock.position(p) as f32).abs() > 1.5 {
            // The lock itself threw the part back (a tubular lock relocking).
            self.shown[p] = self.lock.position(p) as f32;
        }
        if stop {
            self.hand[p] = self.lock.position(p) as f32;
            self.catch = CATCH_STEPS[self.bench() as usize];
        }
        !stop
    }

    fn note(&mut self, events: Vec<Event>) {
        for e in &events {
            match e {
                Event::Click { .. } if self.lock.load().in_false.is_some() => self.stats.false_clicks += 1,
                Event::Click { .. } => self.stats.seats += 1,
                Event::Relock => self.stats.relocks += 1,
                Event::Jam => self.stats.jams += 1,
                Event::Overset { .. } => {
                    self.stats.jams += 1;
                    self.stats.oversets += 1;
                }
                _ => {}
            }
        }
        self.events.extend(events);
    }
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locks::common::Level;

    fn run(s: &mut Session, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            s.update(1.0 / 60.0);
        }
    }

    #[test]
    fn a_tap_moves_exactly_one_step() {
        for bench in Bench::ALL {
            let mut s = Session::new(bench, 5, Difficulty::of(Level::Easy));
            let start = s.lock.position(0);
            for n in 1..=3 {
                s.tap(1);
                run(&mut s, 0.5);
                assert_eq!(s.lock.position(0), start + n);
            }
            assert_eq!(s.stats.moves, 3);
        }
    }

    #[test]
    fn a_binding_wheel_follows_more_slowly_than_a_free_one() {
        let mut s = Session::new(Bench::Wheel, 5, Difficulty::of(Level::Easy));
        s.set_pull(40.0);
        let (stiff, free) = (s.lock.order()[0], s.lock.order()[2]);
        let mut time = |w: usize| {
            s.select(w);
            let start = s.shown[w];
            s.hand[w] += 0.4; // less than half a step, so no detent is involved
            (0..600).take_while(|_| {
                s.update(1.0 / 600.0);
                (s.shown[w] - start - 0.4).abs() > 1e-3
            }).count()
        };
        assert!(time(stiff) > 3 * time(free));
    }

    #[test]
    fn undo_goes_back_one_step() {
        let mut s = Session::new(Bench::Wheel, 5, Difficulty::of(Level::Easy));
        let start = s.lock.position(0);
        s.tap(1);
        run(&mut s, 0.5);
        s.undo();
        run(&mut s, 0.5);
        assert_eq!(s.lock.position(0), start);
    }

    /// Plays whole locks through the hand, as the real game does.
    #[test]
    fn every_bench_can_be_opened_through_the_hand() {
        for level in Level::ALL {
            for seed in 0..60 {
                for bench in [Bench::Wheel, Bench::Pin, Bench::Tube] {
                    let mut s = Session::new(bench, seed, Difficulty::of(level));
                    s.set_pull(25.0);
                    for _ in 0..400 {
                        let Some(p) = s.lock.binding() else { break };
                        s.select(p);
                        s.tap(1);
                        run(&mut s, 0.6);
                    }
                    assert!(s.lock.is_open(), "{bench:?} {level:?} {seed}");
                }
            }
        }
    }

    #[test]
    fn a_jammed_part_does_not_move() {
        let mut s = Session::new(Bench::Wheel, 5, Difficulty::of(Level::Easy));
        s.set_pull(90.0);
        let start = s.lock.position(0);
        s.tap(1);
        run(&mut s, 1.0);
        assert_eq!(s.lock.position(0), start);
        assert_eq!((s.stats.moves, s.stats.jams), (0, 1));
    }
}
