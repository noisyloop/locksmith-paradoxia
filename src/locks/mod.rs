//! The locks. No graphics or sound in this folder, so it can be read and
//! tested alone.
//!
//! `Lock` is a plain enum: to add a lock, write its file, add a variant and
//! let the compiler list every `match` that needs a new line.
pub mod common;
pub mod dial;
pub mod pin;
pub mod safe;
pub mod slide;
pub mod wheel;

use crate::feedback::{Event, Feedback};
use common::Difficulty;
use dial::DialLock;
use pin::PinLock;
use safe::SafeLock;
use slide::{Kind, SlideLock};
use wheel::WheelLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bench {
    Wheel,
    Dial,
    Pin,
    Wafer,
    Lever,
    Disc,
    Tube,
    Safe,
}

impl Bench {
    pub const COUNT: usize = 8;
    pub const ALL: [Bench; Bench::COUNT] =
        [Bench::Wheel, Bench::Dial, Bench::Pin, Bench::Wafer, Bench::Lever, Bench::Disc, Bench::Tube, Bench::Safe];

    /// One dial to turn, instead of several parts to pick from.
    pub fn is_dial(self) -> bool {
        matches!(self, Bench::Dial | Bench::Safe)
    }
    /// Worked with a wrench and a pick rather than a shackle.
    pub fn has_wrench(self) -> bool {
        matches!(self, Bench::Pin | Bench::Tube | Bench::Wafer | Bench::Lever)
    }

    pub fn name(self) -> &'static str {
        match self {
            Bench::Wheel => "Four Wheel",
            Bench::Dial => "Round Dial",
            Bench::Pin => "Pin Tumbler",
            Bench::Wafer => "Wafer",
            Bench::Lever => "Lever",
            Bench::Disc => "Disc Detainer",
            Bench::Tube => "Tubular",
            Bench::Safe => "Safe Dial",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Lock {
    Wheel(WheelLock),
    Dial(DialLock),
    /// The pin tumbler and the tubular lock.
    Pin(PinLock),
    /// Wafers, levers and disc detainers.
    Slide(SlideLock),
    Safe(SafeLock),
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
            Bench::Tube => Lock::Pin(PinLock::tubular(seed, difficulty)),
            Bench::Wafer => Lock::Slide(SlideLock::new(Kind::Wafer, seed, difficulty)),
            Bench::Lever => Lock::Slide(SlideLock::new(Kind::Lever, seed, difficulty)),
            Bench::Disc => Lock::Slide(SlideLock::new(Kind::Disc, seed, difficulty)),
            Bench::Safe => Lock::Safe(SafeLock::new(seed, difficulty)),
        }
    }

    pub fn bench(&self) -> Bench {
        match self {
            Lock::Wheel(_) => Bench::Wheel,
            Lock::Dial(_) => Bench::Dial,
            Lock::Pin(l) if l.rounds > 1 => Bench::Tube,
            Lock::Pin(_) => Bench::Pin,
            Lock::Slide(l) => match l.kind {
                Kind::Wafer => Bench::Wafer,
                Kind::Lever => Bench::Lever,
                Kind::Disc => Bench::Disc,
            },
            Lock::Safe(_) => Bench::Safe,
        }
    }

    /// How many things you can move.
    pub fn parts(&self) -> usize {
        match self {
            Lock::Wheel(l) => l.wheels.len(),
            Lock::Dial(_) => 1,
            Lock::Pin(l) => l.pins.len(),
            Lock::Slide(l) => l.at.len(),
            Lock::Safe(_) => 1,
        }
    }

    /// Where a part is, in steps. Wheels and dials keep counting past a full
    /// turn, so the drawing never has to spin backwards from 9 to 0.
    pub fn position(&self, part: usize) -> i32 {
        match self {
            Lock::Wheel(l) => l.wheels[part].turned,
            Lock::Dial(l) => l.discs_at[2],
            Lock::Pin(l) => l.height[part],
            Lock::Slide(l) => l.at[part],
            Lock::Safe(l) => l.discs_at[2],
        }
    }

    pub fn step(&mut self, part: usize, dir: i32) -> Step {
        match self {
            Lock::Wheel(l) => l.step(part, dir),
            Lock::Dial(l) => l.step(dir),
            Lock::Pin(l) => l.step(part, dir),
            Lock::Slide(l) => l.step(part, dir),
            Lock::Safe(l) => l.step(dir),
        }
    }

    pub fn pull(&self) -> f32 {
        match self {
            Lock::Wheel(l) => l.pull,
            Lock::Dial(l) => l.pull,
            Lock::Pin(l) => l.pull,
            Lock::Slide(l) => l.pull,
            Lock::Safe(l) => l.pull,
        }
    }

    pub fn set_pull(&mut self, pull: f32) -> Vec<Event> {
        let pull = pull.clamp(0.0, 100.0);
        match self {
            Lock::Wheel(l) => l.set_pull(pull),
            Lock::Dial(l) => l.set_pull(pull),
            Lock::Pin(l) => l.set_pull(pull),
            Lock::Slide(l) => l.set_pull(pull),
            Lock::Safe(l) => l.set_pull(pull),
        }
    }

    /// Put your hand (or pick) on a part.
    pub fn select(&mut self, part: usize) {
        match self {
            Lock::Pin(l) => l.select(part),
            Lock::Slide(l) => l.select(part),
            _ => {} // nothing springs back on the others
        }
    }

    pub fn feedback(&self) -> Feedback {
        match self {
            Lock::Wheel(l) => l.feedback(),
            Lock::Dial(l) => l.feedback(),
            Lock::Pin(l) => l.feedback(),
            Lock::Slide(l) => l.feedback(),
            Lock::Safe(l) => l.feedback(),
        }
    }

    pub fn sweet_end(&self) -> f32 {
        match self {
            Lock::Wheel(l) => l.sweet_end,
            Lock::Dial(l) => l.sweet_end,
            Lock::Pin(l) => l.sweet_end,
            Lock::Slide(l) => l.sweet_end,
            Lock::Safe(l) => l.sweet_end,
        }
    }

    pub fn is_open(&self) -> bool {
        match self {
            Lock::Wheel(l) => l.open,
            Lock::Dial(l) => l.open,
            Lock::Pin(l) => l.open,
            Lock::Slide(l) => l.open,
            Lock::Safe(l) => l.open,
        }
    }

    // ---- The rest looks inside. Only the see-through view, hints and the
    // ---- replay may use it, never the solvers, sound or Blind mode.

    /// The order in which the inner parts bind.
    pub fn order(&self) -> &[usize] {
        match self {
            Lock::Wheel(l) => &l.order,
            Lock::Dial(_) | Lock::Safe(_) => &dial::ORDER,
            Lock::Pin(l) => &l.order,
            Lock::Slide(l) => &l.order,
        }
    }

    /// How many inner parts have truly seated, and any part in a false gate.
    pub fn load(&self) -> common::Load {
        match self {
            Lock::Wheel(l) => l.load(),
            Lock::Dial(l) => l.load(),
            Lock::Pin(l) => l.load(),
            Lock::Slide(l) => l.load(),
            Lock::Safe(l) => l.load(),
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
            Lock::Slide(l) => l.hint(),
            Lock::Safe(l) => l.hint(),
        }
    }
}
