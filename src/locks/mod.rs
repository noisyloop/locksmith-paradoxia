//! The locks. No graphics or sound in this folder, so it can be read and
//! tested alone.
//!
//! `Lock` is a plain enum: to add a lock, write its file, add a variant and
//! let the compiler list every `match` that needs a new line.
pub mod common;
pub mod dial;
pub mod pin;
pub mod wheel;

use crate::feedback::{Event, Feedback};
use common::Difficulty;
use dial::DialLock;
use pin::PinLock;
use wheel::WheelLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bench {
    Wheel,
    Dial,
    Pin,
}

impl Bench {
    pub const ALL: [Bench; 3] = [Bench::Wheel, Bench::Dial, Bench::Pin];

    pub fn name(self) -> &'static str {
        match self {
            Bench::Wheel => "Four Wheel",
            Bench::Dial => "Round Dial",
            Bench::Pin => "Pin Tumbler",
        }
    }

    /// What you move on this bench.
    pub fn part_name(self) -> &'static str {
        match self {
            Bench::Wheel => "Wheel",
            Bench::Dial => "Dial",
            Bench::Pin => "Pin",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Lock {
    Wheel(WheelLock),
    Dial(DialLock),
    Pin(PinLock),
}

/// What came of trying to move a part by one step.
#[derive(Debug, Default)]
pub struct Step {
    /// False if the part refused: jammed, stuck, or at the end of its travel.
    pub moved: bool,
    pub events: Vec<Event>,
}

impl Lock {
    pub fn new(bench: Bench, seed: u64, difficulty: Difficulty) -> Lock {
        match bench {
            Bench::Wheel => Lock::Wheel(WheelLock::new(seed, difficulty)),
            Bench::Dial => Lock::Dial(DialLock::new(seed, difficulty)),
            Bench::Pin => Lock::Pin(PinLock::new(seed, difficulty)),
        }
    }

    pub fn bench(&self) -> Bench {
        match self {
            Lock::Wheel(_) => Bench::Wheel,
            Lock::Dial(_) => Bench::Dial,
            Lock::Pin(_) => Bench::Pin,
        }
    }

    /// How many things you can move.
    pub fn parts(&self) -> usize {
        match self {
            Lock::Wheel(l) => l.wheels.len(),
            Lock::Dial(_) => 1,
            Lock::Pin(l) => l.pins.len(),
        }
    }

    /// Where a part is, in steps. Wheels and dials keep counting past a full
    /// turn, so the drawing never has to spin backwards from 9 to 0.
    pub fn position(&self, part: usize) -> i32 {
        match self {
            Lock::Wheel(l) => l.wheels[part].turned,
            Lock::Dial(l) => l.discs_at[2],
            Lock::Pin(l) => l.height[part],
        }
    }

    pub fn step(&mut self, part: usize, dir: i32) -> Step {
        match self {
            Lock::Wheel(l) => l.step(part, dir),
            Lock::Dial(l) => l.step(dir),
            Lock::Pin(l) => l.step(part, dir),
        }
    }

    pub fn pull(&self) -> f32 {
        match self {
            Lock::Wheel(l) => l.pull,
            Lock::Dial(l) => l.pull,
            Lock::Pin(l) => l.pull,
        }
    }

    pub fn set_pull(&mut self, pull: f32) -> Vec<Event> {
        let pull = pull.clamp(0.0, 100.0);
        match self {
            Lock::Wheel(l) => l.set_pull(pull),
            Lock::Dial(l) => l.set_pull(pull),
            Lock::Pin(l) => l.set_pull(pull),
        }
    }

    /// Put your hand (or pick) on a part.
    pub fn select(&mut self, part: usize) {
        if let Lock::Pin(l) = self {
            l.select(part);
        }
    }

    pub fn feedback(&self) -> Feedback {
        match self {
            Lock::Wheel(l) => l.feedback(),
            Lock::Dial(l) => l.feedback(),
            Lock::Pin(l) => l.feedback(),
        }
    }

    pub fn sweet_end(&self) -> f32 {
        match self {
            Lock::Wheel(l) => l.sweet_end,
            Lock::Dial(l) => l.sweet_end,
            Lock::Pin(l) => l.sweet_end,
        }
    }

    pub fn is_open(&self) -> bool {
        match self {
            Lock::Wheel(l) => l.open,
            Lock::Dial(l) => l.open,
            Lock::Pin(l) => l.open,
        }
    }

    // ---- The rest looks inside. Only the see-through view, hints and the
    // ---- replay may use it, never the solvers, sound or Blind mode.

    /// The order in which the inner parts bind.
    pub fn order(&self) -> &[usize] {
        match self {
            Lock::Wheel(l) => &l.order,
            Lock::Dial(_) => &dial::ORDER,
            Lock::Pin(l) => &l.order,
        }
    }

    /// How many inner parts have truly seated, and any part in a false gate.
    pub fn load(&self) -> common::Load {
        match self {
            Lock::Wheel(l) => l.load(),
            Lock::Dial(l) => l.load(),
            Lock::Pin(l) => l.load(),
        }
    }

    /// The inner part carrying the load, if any does.
    pub fn binding(&self) -> Option<usize> {
        if self.pull() < crate::config::PULL_MIN {
            return None;
        }
        self.order().get(self.load().seated).copied()
    }

    pub fn hint(&self) -> String {
        if self.is_open() {
            return "It's open.".into();
        }
        if self.pull() >= crate::config::PULL_JAM {
            return "Jammed. Ease off with S until things can move again.".into();
        }
        match self {
            Lock::Wheel(l) => l.hint(),
            Lock::Dial(l) => l.hint(),
            Lock::Pin(l) => l.hint(),
        }
    }
}
