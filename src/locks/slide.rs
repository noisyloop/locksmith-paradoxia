//! Three locks that are one machine: parts that slide or turn, each with a gate
//! somewhere along its travel.
//!
//!   Wafer  flat plates that must sit flush. Some go up and some go DOWN, and
//!          passing the right spot either way blocks the lock again.
//!   Lever  plates that must all lift until a bolt can slide through their slots.
//!   Disc   a disc detainer: discs that turn, with no springs at all, so every
//!          disc stays exactly where you leave it.
//!
//! The load works just as it does on the number wheels, so `disc_load` is
//! reused. Only the travel and the springs differ.
use super::common::*;
use super::Step;
use crate::config::*;
use crate::feedback::*;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wafer,
    Lever,
    Disc,
}

impl Kind {
    /// Lowest and highest position. Everything starts at 0.
    pub fn travel(self) -> (i32, i32) {
        match self {
            Kind::Wafer => (-WAFER_TRAVEL, WAFER_TRAVEL),
            Kind::Lever => (0, LEVER_TRAVEL),
            Kind::Disc => (0, DISC_TRAVEL),
        }
    }
    pub fn springs(self) -> bool {
        self != Kind::Disc
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Wafer => "Wafer",
            Kind::Lever => "Lever",
            Kind::Disc => "Disc",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SlideLock {
    pub kind: Kind,
    pub at: Vec<i32>,
    pub notches: Vec<Notches>,
    pub sizes: Vec<f32>,
    pub order: Vec<usize>,
    pub picked: usize,
    pub pull: f32,
    pub sweet_end: f32,
    pub open: bool,
}

impl SlideLock {
    pub fn new(kind: Kind, seed: u64, d: Difficulty) -> SlideLock {
        let mut rng = Rng::new(seed);
        let level = d.level as usize;
        let (n, false_count) = match kind {
            Kind::Wafer => (WAFERS[level], WAFER_FALSE[level]),
            Kind::Lever => (LEVERS[level], LEVER_FALSE[level]),
            Kind::Disc => (DISCS[level], DISC_FALSE[level]),
        };
        let (sizes, order) = random_sizes(&mut rng, n, d);
        let (lo, hi) = kind.travel();
        let notches = (0..n)
            .map(|_| {
                // Every position except the starting one, in random order.
                let mut spots = rng.shuffled((hi - lo + 1) as usize).into_iter().map(|i| i as i32 + lo).filter(|&p| p != 0);
                let true_gate = spots.next().unwrap_or(hi);
                let marks: Vec<i32> = spots.take(false_count).collect();
                Notches {
                    true_gate,
                    true_depth: true_depth(&mut rng),
                    false_gates: marks.into_iter().map(|m| (m, d.false_depth(&mut rng))).collect(),
                }
            })
            .collect();
        SlideLock { kind, at: vec![0; n], notches, sizes, order, picked: 0, pull: 0.0, sweet_end: d.sweet_end(), open: false }
    }

    pub fn load(&self) -> Load {
        disc_load(&self.notches, &self.order, &self.at, self.pull)
    }

    /// Moves the pick. Without a spring, or with load on it, the old part stays.
    pub fn select(&mut self, part: usize) {
        let old = std::mem::replace(&mut self.picked, part);
        if old == part || !self.kind.springs() {
            return;
        }
        let load = self.load();
        let held = self.order[..load.seated].contains(&old) || matches!(load.in_false, Some((p, _)) if p == old);
        if !held {
            self.at[old] = 0;
        }
    }

    pub fn step(&mut self, part: usize, dir: i32) -> Step {
        self.select(part);
        let to = self.at[part] + dir.signum();
        let (lo, hi) = self.kind.travel();
        if self.open || self.pull >= PULL_JAM || to < lo || to > hi {
            return Step::default();
        }
        let before = self.load();
        self.at[part] = to;
        let mut events = vec![Event::Tick { part }];
        events.extend(load_events(before, self.load(), part));
        self.check_open(&mut events);
        Step { moved: true, events }
    }

    pub fn set_pull(&mut self, pull: f32) -> Vec<Event> {
        if self.open {
            return Vec::new();
        }
        let before = self.load();
        let was_jammed = self.pull >= PULL_JAM;
        self.pull = pull;
        if pull < PULL_MIN && self.kind.springs() {
            for i in 0..self.at.len() {
                if i != self.picked {
                    self.at[i] = 0;
                }
            }
        }
        let mut events = load_events(before, self.load(), self.picked);
        if pull >= PULL_JAM && !was_jammed {
            events.push(Event::Jam);
        }
        self.check_open(&mut events);
        events
    }

    fn check_open(&mut self, events: &mut Vec<Event>) {
        if self.load().seated == self.at.len() {
            self.open = true;
            events.push(Event::Open);
        }
    }

    pub fn feedback(&self) -> Feedback {
        let load = self.load();
        let mut drag = vec![0.0; self.at.len()];
        if !self.open {
            if let Some(&i) = self.order.get(load.seated) {
                drag[i] = binding_drag(self.pull);
            }
            if let Some(&i) = self.order.get(load.seated + 1) {
                drag[i] = blur_drag(self.pull, self.sweet_end);
            }
        }
        Feedback { drag, rise: load.rise, jammed: self.pull >= PULL_JAM, open: self.open }
    }

    pub fn hint(&self) -> String {
        if self.pull < PULL_MIN {
            return "Nothing is touching yet. Hold W for a light, steady pressure.".into();
        }
        let load = self.load();
        let i = self.order[load.seated];
        let name = format!("{} {}", self.kind.name(), i + 1);
        if load.in_false.is_some() {
            return format!("{name} is in a false gate: it still drags. Keep moving it.");
        }
        let way = if self.notches[i].true_gate > self.at[i] { "up" } else { "down" };
        match self.kind {
            Kind::Disc => format!("{name} is binding. Turn it ({way} key) until it clicks."),
            _ => format!("{name} is binding. Move it {way} until it clicks."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock(kind: Kind) -> SlideLock {
        let mut l = SlideLock::new(kind, 1, Difficulty::of(Level::Easy));
        l.order = (0..l.at.len()).rev().collect();
        for n in &mut l.notches {
            n.true_gate = 3;
            n.false_gates.clear();
        }
        l
    }
    fn go(l: &mut SlideLock, p: usize, n: i32) -> Vec<Event> {
        (0..n.abs()).flat_map(|_| l.step(p, n).events).collect()
    }

    #[test]
    fn wafers_can_need_either_direction() {
        let (mut up, mut down) = (0, 0);
        for seed in 0..100 {
            for n in SlideLock::new(Kind::Wafer, seed, Difficulty::of(Level::Hard)).notches {
                assert!(n.true_gate != 0 && n.true_gate.abs() <= WAFER_TRAVEL);
                if n.true_gate > 0 { up += 1 } else { down += 1 }
            }
        }
        assert!(up > 100 && down > 100);
    }

    #[test]
    fn going_past_blocks_again_but_you_can_come_back() {
        let mut l = lock(Kind::Wafer);
        l.set_pull(25.0);
        go(&mut l, 2, 3);
        assert_eq!(l.load().seated, 1);
        assert!(go(&mut l, 2, 1).contains(&Event::Drop { part: 2 }));
        go(&mut l, 2, -1);
        assert_eq!(l.load().seated, 1);
    }

    #[test]
    fn springs_return_loose_parts_but_never_discs() {
        for kind in [Kind::Wafer, Kind::Lever, Kind::Disc] {
            let mut l = lock(kind);
            go(&mut l, 0, 2);
            l.select(1);
            assert_eq!(l.at[0], if kind == Kind::Disc { 2 } else { 0 });
        }
    }

    #[test]
    fn a_seated_part_stays_until_you_let_go() {
        let mut l = lock(Kind::Lever);
        l.set_pull(25.0);
        go(&mut l, 2, 3);
        l.select(0);
        assert_eq!(l.at[2], 3);
        l.set_pull(0.0);
        assert_eq!(l.at[2], 0);
    }

    #[test]
    fn opens_in_order_stops_at_the_ends_and_jams() {
        let mut l = lock(Kind::Disc);
        assert!(!l.step(0, -1).moved);
        assert!(l.set_pull(90.0).contains(&Event::Jam));
        assert!(!l.step(0, 1).moved);
        l.set_pull(25.0);
        for p in (0..l.at.len()).rev() {
            go(&mut l, p, 3);
        }
        assert!(l.open);
    }
}
