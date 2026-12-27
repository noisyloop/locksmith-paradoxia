//! Bench 1: a padlock with four number wheels.
//!
//! Each wheel has one deep notch (its true gate) and maybe some shallow ones
//! (false gates). Pulling the shackle pushes a peg against every wheel, but the
//! wheels differ in size by hundredths of a millimetre, so one peg lands first.
use super::common::*;
use super::Step;
use crate::config::*;
use crate::feedback::*;
use crate::rng::Rng;

#[derive(Clone, Debug)]
pub struct Wheel {
    /// Steps turned since zero. The digit is this, wrapped to 0-9.
    pub turned: i32,
    /// Millimetres smaller than the biggest wheel.
    pub size: f32,
}

impl Wheel {
    pub fn digit(&self) -> i32 {
        // `%` would give -1 for one step below zero; rem_euclid gives 9.
        self.turned.rem_euclid(DIGITS)
    }
}

#[derive(Clone, Debug)]
pub struct WheelLock {
    pub wheels: Vec<Wheel>,
    pub notches: Vec<Notches>,
    /// Wheel numbers, first to bind first.
    pub order: Vec<usize>,
    pub pull: f32,
    pub sweet_end: f32,
    pub open: bool,
}

impl WheelLock {
    pub fn new(seed: u64, d: Difficulty) -> WheelLock {
        let mut rng = Rng::new(seed);
        let (sizes, order) = random_sizes(&mut rng, WHEELS, d);
        let mut wheels = Vec::new();
        let mut notches = Vec::new();
        for size in sizes {
            // Shuffle the ten digits and deal them out: the first is the true
            // gate, the next few are false gates, and the last is where the
            // wheel starts. That way none of them can ever be the same digit.
            let digits = rng.shuffled(DIGITS as usize);
            let false_count = FALSE_GATES[d.level as usize];
            notches.push(Notches {
                true_gate: digits[0] as i32,
                true_depth: true_depth(&mut rng),
                false_gates: digits[1..=false_count]
                    .iter()
                    .map(|&g| (g as i32, d.false_depth(&mut rng)))
                    .collect(),
            });
            wheels.push(Wheel { turned: digits[9] as i32, size });
        }
        WheelLock { wheels, notches, order, pull: 0.0, sweet_end: d.sweet_end(), open: false }
    }

    pub fn load(&self) -> Load {
        let at: Vec<i32> = self.wheels.iter().map(Wheel::digit).collect();
        disc_load(&self.notches, &self.order, &at, self.pull)
    }

    pub fn step(&mut self, part: usize, dir: i32) -> Step {
        if self.open || self.pull >= PULL_JAM {
            return Step::default();
        }
        let before = self.load();
        self.wheels[part].turned += dir.signum();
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
        let after = self.load();
        // Clicks can also happen here: a wheel may already be at its gate when
        // the pull arrives. Your hand is on the shackle, so blame the first.
        let mut events = load_events(before, after, self.order[0]);
        if pull >= PULL_JAM && !was_jammed {
            events.push(Event::Jam);
        }
        self.check_open(&mut events);
        events
    }

    fn check_open(&mut self, events: &mut Vec<Event>) {
        if self.load().seated == self.wheels.len() {
            self.open = true;
            events.push(Event::Open);
        }
    }

    pub fn feedback(&self) -> Feedback {
        let load = self.load();
        let mut drag = vec![0.0; self.wheels.len()];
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
            return "Nothing is touching yet. Hold W until the pull is in the sweet spot.".into();
        }
        let load = self.load();
        let w = self.order[load.seated] + 1;
        match load.in_false {
            Some(_) => format!("Wheel {w} is in a false gate: it still drags. Keep turning it."),
            None => format!("Wheel {w} is binding. Turn it slowly until it clicks."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Binding order 2, 0, 3, 1. Wheel 2 also has a false gate at 5.
    fn lock() -> WheelLock {
        let mut l = WheelLock::new(1, Difficulty::of(Level::Easy));
        l.order = vec![2, 0, 3, 1];
        for (i, w) in l.wheels.iter_mut().enumerate() {
            w.turned = 0;
            l.notches[i].true_gate = 3;
        }
        l.notches[2].false_gates = vec![(5, 0.4)];
        l
    }
    fn turn(l: &mut WheelLock, w: usize, n: i32) -> Vec<Event> {
        (0..n.abs()).flat_map(|_| l.step(w, n).events).collect()
    }
    fn clicks(ev: &[Event]) -> usize {
        ev.iter().filter(|e| matches!(e, Event::Click { .. })).count()
    }

    #[test]
    fn digits_wrap_both_ways() {
        let mut l = lock();
        turn(&mut l, 0, -1);
        assert_eq!(l.wheels[0].digit(), 9);
        turn(&mut l, 0, 11);
        assert_eq!(l.wheels[0].digit(), 0);
    }

    #[test]
    fn only_the_first_unseated_wheel_drags_and_the_load_moves_on() {
        let mut l = lock();
        l.set_pull(30.0);
        for &w in &[2usize, 0, 3, 1] {
            let f = l.feedback();
            let dragging: Vec<usize> = (0..4).filter(|&i| f.drag[i] > 0.0).collect();
            assert_eq!(dragging, [w]);
            assert_eq!(clicks(&turn(&mut l, w, 3)), 1);
        }
        assert!(l.open);
    }

    #[test]
    fn a_wheel_out_of_turn_gives_no_click() {
        let mut l = lock();
        l.set_pull(30.0);
        assert_eq!(clicks(&turn(&mut l, 1, 3)), 0, "wheel 1 binds last");
        assert_eq!(l.feedback().rise, 0.0);
    }

    #[test]
    fn a_false_gate_rises_less_and_keeps_binding() {
        let mut l = lock();
        l.set_pull(30.0);
        assert_eq!(clicks(&turn(&mut l, 2, -5)), 1);
        let f = l.feedback();
        assert_eq!(f.rise, 0.4);
        assert!(f.drag[2] > 0.0 && f.drag[0] == 0.0);
        turn(&mut l, 2, -2);
        assert!(l.feedback().rise > 0.8);
        assert!(l.feedback().drag[0] > 0.0);
    }

    #[test]
    fn turning_a_seated_wheel_drops_the_shackle() {
        let mut l = lock();
        l.set_pull(30.0);
        turn(&mut l, 2, 3);
        assert!(l.step(2, 1).events.contains(&Event::Drop { part: 2 }));
        assert_eq!(l.feedback().rise, 0.0);
    }

    #[test]
    fn letting_go_keeps_the_digits_and_pulling_again_rechecks_them() {
        let mut l = lock();
        l.set_pull(30.0);
        turn(&mut l, 2, 3);
        l.set_pull(0.0);
        assert_eq!((l.feedback().rise, l.wheels[2].digit()), (0.0, 3));
        assert_eq!(clicks(&l.set_pull(30.0)), 1);
        assert!(l.feedback().drag[0] > 0.0);
    }

    #[test]
    fn each_pull_zone_behaves() {
        let mut l = lock();
        l.set_pull(5.0);
        assert_eq!(l.feedback().drag, [0.0; 4]);
        assert_eq!(clicks(&turn(&mut l, 2, 3)), 0, "too light to feel a gate");
        turn(&mut l, 2, -3);
        l.set_pull(70.0);
        let f = l.feedback();
        assert!(f.drag[2] > f.drag[0] && f.drag[0] > 0.0 && f.drag[3] == 0.0);
        assert!(l.set_pull(85.0).contains(&Event::Jam));
        assert!(!l.step(2, 1).moved);
        assert_eq!(l.wheels[2].digit(), 0);
    }

    #[test]
    fn right_digits_open_only_once_pulled() {
        let mut l = lock();
        for w in 0..4 {
            turn(&mut l, w, 3);
        }
        assert!(!l.open);
        assert!(l.set_pull(15.0).contains(&Event::Open));
    }

    #[test]
    fn a_seed_replays_the_same_lock_and_gates_never_overlap() {
        for seed in 0..500 {
            let d = Difficulty::of(Level::Hard);
            let l = WheelLock::new(seed, d);
            assert_eq!(format!("{l:?}"), format!("{:?}", WheelLock::new(seed, d)));
            for (n, w) in l.notches.iter().zip(&l.wheels) {
                let mut all: Vec<i32> = n.false_gates.iter().map(|g| g.0).collect();
                all.extend([n.true_gate, w.digit()]);
                all.sort();
                all.dedup();
                assert_eq!(all.len(), 5);
            }
        }
    }
}
