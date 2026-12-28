//! The safe: the round dial's grown-up version.
//!
//! The three wheels work exactly like the discs in the round padlock. What is
//! new is that nothing clicks. Resting the lever on the wheels gives a small
//! READING, and it peaks when a wheel's gate passes underneath. One reading
//! means nothing; a graph of a whole turn shows where the gates are.
//!
//! The trick is knowing WHICH wheel made a peak:
//!   all three turning together      -> three peaks, one for each wheel
//!   then one turn the other way     -> only C moves, so the peak is C's
//!   one more turn                   -> B and C move, so the new peak is B's
//!
//! Simplified on purpose: on a real safe the readings are a tiny change in
//! where the dial touches, taken one stop at a time, over hours.
use super::common::*;
use super::dial::{turn_discs, LEFT, RIGHT};
use super::Step;
use crate::config::*;
use crate::feedback::*;
use crate::rng::Rng;

const N: usize = SAFE_MARKS as usize;

/// What you would write down on paper: a reading for each number.
#[derive(Clone, Debug)]
pub struct Graph {
    pub together: Vec<Option<f32>>,
    pub apart: Vec<Option<f32>>,
    last_dir: i32,
}

#[derive(Clone, Debug)]
pub struct SafeLock {
    pub discs_at: [i32; 3],
    /// `true_depth` and the false gates' depths are how strongly they show up.
    pub notches: Vec<Notches>,
    pub known: [bool; 3],
    /// Every wheel is slightly rough, so readings wobble from mark to mark.
    wobble: Vec<f32>,
    pub graph: Graph,
    pub pull: f32,
    pub sweet_end: f32,
    pub open: bool,
}

pub fn apart(a: i32, b: i32) -> i32 {
    let d = (a - b).rem_euclid(SAFE_MARKS);
    d.min(SAFE_MARKS - d)
}

impl SafeLock {
    pub fn new(seed: u64, d: Difficulty) -> SafeLock {
        let mut rng = Rng::new(seed);
        // Ten slots of ten numbers, one gate in each, so peaks never overlap.
        let slots = rng.shuffled(10);
        let mut slots = slots.into_iter();
        let mut mark = |rng: &mut Rng| (slots.next().unwrap_or(0) * 10 + rng.below(4) + 3) as i32;
        let (lo, hi) = SAFE_PEAK[d.level as usize];
        let notches = (0..3)
            .map(|_| {
                let true_depth = rng.range(lo, hi);
                Notches {
                    true_gate: mark(&mut rng),
                    true_depth,
                    // Always weaker than the weakest true gate.
                    false_gates: (0..SAFE_FALSE[d.level as usize]).map(|_| (mark(&mut rng), lo * 0.55)).collect(),
                }
            })
            .collect();
        let wobble = SAFE_WOBBLE[d.level as usize];
        let b = -(rng.below(N) as i32);
        SafeLock {
            discs_at: [b - rng.below(N) as i32, b, 0],
            notches,
            known: [false; 3],
            wobble: (0..N).map(|_| rng.range(-wobble, wobble)).collect(),
            graph: Graph { together: vec![None; N], apart: vec![None; N], last_dir: 0 },
            pull: 0.0,
            sweet_end: d.sweet_end(),
            open: false,
        }
    }

    pub fn marks(&self) -> [i32; 3] {
        self.discs_at.map(|p| p.rem_euclid(SAFE_MARKS))
    }

    pub fn pushing(&self) -> [i32; 2] {
        super::dial::pushing(self.discs_at, SAFE_MARKS)
    }

    /// True when the last wheel has been picked up and all three turn as one.
    pub fn together(&self) -> bool {
        matches!(self.pushing(), [LEFT, LEFT] | [RIGHT, RIGHT])
    }

    /// How far the lever sinks in. 0 when you aren't resting it on the wheels.
    pub fn reading(&self) -> f32 {
        if self.pull < PULL_MIN {
            return 0.0;
        }
        let at = self.marks();
        let mut r = 0.0;
        for (n, m) in self.notches.iter().zip(at) {
            let all = n.false_gates.iter().copied().chain([(n.true_gate, n.true_depth)]);
            for (gate, depth) in all {
                r += depth * match apart(gate, m) {
                    0 => 1.0,
                    1 => 0.8,
                    2 => 0.35,
                    _ => 0.0,
                };
            }
        }
        // Leaning on the lever squeezes everything and drowns the reading.
        let rough = if self.pull > self.sweet_end { 5.0 } else { 1.0 };
        (r + 0.12 + self.wobble[at[2] as usize] * rough).max(0.0)
    }

    pub fn load(&self) -> Load {
        let all = self.pull >= PULL_MIN && self.notches.iter().zip(self.marks()).all(|(n, m)| apart(n.true_gate, m) <= SAFE_SLOP);
        Load { seated: if all { 3 } else { 0 }, rise: self.reading(), ..Load::default() }
    }

    pub fn step(&mut self, dir: i32) -> Step {
        if self.open || self.pull >= PULL_JAM {
            return Step::default();
        }
        turn_discs(&mut self.discs_at, dir, SAFE_MARKS);
        if dir != self.graph.last_dir {
            // A new direction moves different wheels, so old notes would mislead.
            self.graph.apart = vec![None; N];
            self.graph.last_dir = dir;
        }
        if self.pull >= PULL_MIN {
            let (mark, r) = (self.marks()[2] as usize, self.reading());
            if self.together() {
                self.graph.together[mark] = Some(r);
            } else {
                self.graph.apart[mark] = Some(r);
            }
        }
        let mut events = vec![Event::Tick { part: 0 }];
        self.check_open(&mut events);
        Step { moved: true, events }
    }

    pub fn set_pull(&mut self, pull: f32) -> Vec<Event> {
        if self.open {
            return Vec::new();
        }
        let was_jammed = self.pull >= PULL_JAM;
        self.pull = pull;
        let mut events = Vec::new();
        if pull >= PULL_JAM && !was_jammed {
            events.push(Event::Jam);
        }
        self.check_open(&mut events);
        events
    }

    fn check_open(&mut self, events: &mut Vec<Event>) {
        if self.load().seated == 3 {
            self.open = true;
            events.push(Event::Open);
        }
    }

    pub fn feedback(&self) -> Feedback {
        let drag = if self.open { 0.0 } else { binding_drag(self.pull) * 0.3 };
        Feedback { drag: vec![drag], rise: self.reading(), jammed: self.pull >= PULL_JAM, open: self.open }
    }

    pub fn hint(&self) -> String {
        let count = |g: &[Option<f32>]| g.iter().flatten().count();
        let [a, b, c] = [0, 1, 2].map(|i| self.notches[i].true_gate);
        if count(&self.graph.together) < N * 9 / 10 {
            return if self.together() {
                "All three wheels are moving. Rest the lever with W, in the sweet spot, and go on for one full turn.".into()
            } else {
                "Turn right for three full turns, so that all three wheels move together.".into()
            };
        }
        let [ma, mb, _] = self.marks();
        if apart(ma, a) > SAFE_SLOP {
            return format!("The three tallest peaks are the numbers. Wheel A's is {a}: let go, turn right three turns and stop there.");
        }
        if apart(mb, b) > SAFE_SLOP {
            return format!("A is set. Turn left, pass {a} once, and stop at {b} for wheel B.");
        }
        format!("A and B are set. Turn right, straight to {c}, and pull.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak_marks(g: &[Option<f32>]) -> Vec<i32> {
        (0..SAFE_MARKS).filter(|&m| g[m as usize].unwrap_or(0.0) > 0.45).collect()
    }

    #[test]
    fn one_turn_back_shows_only_the_last_wheel() {
        for seed in 0..100 {
            let mut l = SafeLock::new(seed, Difficulty::of(Level::Easy));
            let gates = [0, 1, 2].map(|i| l.notches[i].true_gate);
            for _ in 0..200 {
                l.step(RIGHT);
            }
            l.set_pull(25.0);
            for _ in 0..100 {
                l.step(RIGHT);
            }
            let peaks = peak_marks(&l.graph.together);
            assert!(gates.iter().all(|g| peaks.contains(g)), "every wheel shows up");
            // Park clear of every gate, then come back the other way.
            while gates.iter().any(|&g| apart(g, l.marks()[2]) <= 3) {
                l.step(RIGHT);
            }
            for _ in 0..99 {
                l.step(LEFT);
            }
            let peaks = peak_marks(&l.graph.apart);
            assert!(peaks.contains(&gates[2]) && !peaks.contains(&gates[0]) && !peaks.contains(&gates[1]));
        }
    }

    #[test]
    fn no_pull_means_no_reading_and_too_much_blurs_it() {
        let mut l = SafeLock::new(1, Difficulty::of(Level::Easy));
        assert_eq!(l.reading(), 0.0);
        l.set_pull(25.0);
        let calm = l.reading();
        l.set_pull(70.0);
        assert_ne!(l.reading(), calm);
        assert!(l.set_pull(95.0).contains(&Event::Jam));
        assert!(!l.step(LEFT).moved);
    }
}
