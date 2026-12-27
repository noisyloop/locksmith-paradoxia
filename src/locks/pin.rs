//! Bench 3: a pin tumbler, the lock in most front doors.
//!
//! Each hole holds two stacked pins and a spring. The gap between the two pins
//! has to reach the shear line, where the core meets the housing. The L-shaped
//! tension wrench does what pulling the shackle does on the other benches: it
//! presses the core against the pins, and one pin binds first.
//!
//! What is new compared with the wheels:
//!   * springs push a pin back down unless it is binding or set
//!   * lifting too far is as wrong as too little (an "overset" pin)
//!   * a spool pin has a narrow waist that catches early: a false set
use super::common::*;
use super::Step;
use crate::config::*;
use crate::feedback::*;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinState {
    /// Resting on its spring, or on your pick.
    Loose,
    /// The gap is at the shear line and the top pin is held up on the ledge.
    Set,
    /// Pushed too far: the bottom pin now blocks the shear line.
    Overset,
}

#[derive(Clone, Debug)]
pub struct Pin {
    /// How many steps it must be lifted for its gap to reach the shear line.
    pub set_at: i32,
    /// For a spool: the lower height where its waist catches, and how far the
    /// core turns when it does.
    pub spool: Option<(i32, f32)>,
    pub depth: f32,
    pub size: f32,
}

#[derive(Clone, Debug)]
pub struct PinLock {
    pub pins: Vec<Pin>,
    pub order: Vec<usize>,
    pub height: Vec<i32>,
    pub state: Vec<PinState>,
    /// The pin your pick is under.
    pub picked: usize,
    pub pull: f32,
    pub sweet_end: f32,
    pub open: bool,
}

impl PinLock {
    pub fn new(seed: u64, d: Difficulty) -> PinLock {
        let mut rng = Rng::new(seed);
        let n = PINS[d.level as usize];
        let (sizes, order) = random_sizes(&mut rng, n, d);
        let spools = rng.shuffled(n);
        let spools = &spools[..SPOOLS[d.level as usize]];
        let mut pins = Vec::new();
        for (i, size) in sizes.into_iter().enumerate() {
            let set_at = 5 + rng.below(8) as i32;
            let spool = spools.contains(&i).then(|| (set_at - 2 - rng.below(2) as i32, d.false_depth(&mut rng)));
            pins.push(Pin { set_at, spool, depth: true_depth(&mut rng), size });
        }
        PinLock {
            pins,
            order,
            height: vec![0; n],
            state: vec![PinState::Loose; n],
            picked: 0,
            pull: 0.0,
            sweet_end: d.sweet_end(),
            open: false,
        }
    }

    pub fn load(&self) -> Load {
        let mut load = Load::default();
        if self.pull < PULL_MIN {
            return load;
        }
        for &i in &self.order {
            let p = &self.pins[i];
            if self.state[i] == PinState::Set {
                load.seated += 1;
                load.rise += p.depth;
                load.seated_rise = load.rise;
                continue;
            }
            if let (Some((at, depth)), PinState::Loose) = (p.spool, self.state[i]) {
                if self.height[i] >= at {
                    load.in_false = Some((i, depth));
                    load.rise += depth;
                }
            }
            break;
        }
        load
    }

    fn binding(&self) -> Option<usize> {
        if self.pull < PULL_MIN {
            return None;
        }
        self.order.get(self.load().seated).copied()
    }

    /// True if this pin is a spool caught by its waist and the wrench is too
    /// heavy to let it slide further.
    pub fn caught(&self, part: usize) -> bool {
        self.pull >= SPOOL_EASE && matches!(self.load().in_false, Some((p, _)) if p == part)
    }

    /// Slides the pick under another pin. The old one springs back down,
    /// unless the wrench is holding it.
    pub fn select(&mut self, part: usize) {
        if part == self.picked {
            return;
        }
        let old = self.picked;
        self.picked = part;
        let held = self.state[old] == PinState::Overset || matches!(self.load().in_false, Some((p, _)) if p == old);
        if !held {
            // A set pin's lower half also falls. Its upper half stays on the
            // ledge, and that is what keeps it set.
            self.height[old] = 0;
        }
    }

    pub fn step(&mut self, part: usize, dir: i32) -> Step {
        self.select(part);
        let to = self.height[part] + dir.signum();
        if self.open
            || self.pull >= PULL_JAM
            || !(0..=PIN_TOP).contains(&to)
            || self.state[part] == PinState::Overset
            || (dir > 0 && self.caught(part))
        {
            return Step::default();
        }
        let before = self.load();
        self.height[part] = to;
        let mut events = vec![Event::Tick { part }];
        if self.state[part] == PinState::Set && to > self.pins[part].set_at {
            self.state[part] = PinState::Overset;
            events.push(Event::Overset { part });
        }
        self.settle(before, part, &mut events);
        Step { moved: true, events }
    }

    pub fn set_pull(&mut self, pull: f32) -> Vec<Event> {
        if self.open {
            return Vec::new();
        }
        let before = self.load();
        let was_jammed = self.pull >= PULL_JAM;
        self.pull = pull;
        let mut events = Vec::new();
        if pull < PULL_MIN {
            // Letting go of the wrench is the only cure for an overset pin,
            // and the price is that every pin you had set falls too.
            for i in 0..self.pins.len() {
                self.state[i] = PinState::Loose;
                if i != self.picked {
                    self.height[i] = 0;
                }
            }
        }
        self.settle(before, self.picked, &mut events);
        if pull >= PULL_JAM && !was_jammed {
            events.push(Event::Jam);
        }
        events
    }

    /// Sets the binding pin if its gap is at the shear line, and reports what
    /// changed.
    fn settle(&mut self, before: Load, part: usize, events: &mut Vec<Event>) {
        while let Some(i) = self.binding() {
            if self.state[i] == PinState::Overset || self.height[i] < self.pins[i].set_at {
                break;
            }
            if self.height[i] > self.pins[i].set_at {
                // It was already too high when the load reached it.
                self.state[i] = PinState::Overset;
                events.push(Event::Overset { part: i });
                break;
            }
            self.state[i] = PinState::Set;
        }
        let after = self.load();
        events.extend(load_events(before, after, part));
        if after.seated == self.pins.len() {
            self.open = true;
            events.push(Event::Open);
        }
    }

    pub fn feedback(&self) -> Feedback {
        let load = self.load();
        let mut drag = vec![0.0; self.pins.len()];
        if !self.open {
            if let Some(&i) = self.order.get(load.seated) {
                drag[i] = if self.caught(i) { 1.0 } else { binding_drag(self.pull) };
            }
            if let Some(&i) = self.order.get(load.seated + 1) {
                drag[i] = blur_drag(self.pull, self.sweet_end);
            }
        }
        Feedback { drag, rise: load.rise, jammed: self.pull >= PULL_JAM, open: self.open }
    }

    pub fn hint(&self) -> String {
        if let Some(i) = self.state.iter().position(|s| *s == PinState::Overset) {
            return format!("Pin {} is overset. Let go of the wrench (Space) and start again.", i + 1);
        }
        let Some(i) = self.binding() else {
            return "The springs are winning. Hold W to put light turning pressure on the wrench.".into();
        };
        let p = i + 1;
        if self.caught(i) {
            return format!("Pin {p} is a spool, caught by its waist. Ease the wrench below {SPOOL_EASE:.0}, then lift.");
        }
        match self.load().in_false {
            Some(_) => format!("Pin {p} is in a false set: it still drags. Lift it a little more."),
            None => format!("Pin {p} is binding. Lift it slowly until it clicks, then stop."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three pins that bind 1, 2, 0 and set at height 6. Pin 2 is a spool.
    fn lock() -> PinLock {
        let mut l = PinLock::new(1, Difficulty::of(Level::Easy));
        l.order = vec![1, 2, 0];
        for p in &mut l.pins {
            p.set_at = 6;
        }
        l.pins[2].spool = Some((4, 0.5));
        l
    }
    fn lift(l: &mut PinLock, p: usize, n: i32) -> Vec<Event> {
        (0..n.abs()).flat_map(|_| l.step(p, n).events).collect()
    }

    #[test]
    fn without_the_wrench_pins_spring_back() {
        let mut l = lock();
        lift(&mut l, 1, 6);
        l.select(0);
        assert_eq!(l.height[1], 0);
        assert_eq!(l.state[1], PinState::Loose);
    }

    #[test]
    fn pins_set_in_binding_order_and_open() {
        let mut l = lock();
        l.set_pull(25.0);
        assert!(l.feedback().drag[1] > 0.0 && l.feedback().drag[0] == 0.0);
        lift(&mut l, 0, 6);
        assert_eq!(l.state[0], PinState::Loose, "not its turn yet");
        lift(&mut l, 1, 6);
        assert_eq!(l.state[1], PinState::Set);
        lift(&mut l, 2, 6);
        assert!(lift(&mut l, 0, 6).contains(&Event::Open));
    }

    #[test]
    fn too_far_is_an_overset_and_only_letting_go_fixes_it() {
        let mut l = lock();
        l.set_pull(25.0);
        assert!(lift(&mut l, 1, 7).contains(&Event::Overset { part: 1 }));
        assert!(!l.step(1, -1).moved, "stuck");
        assert_eq!(l.feedback().rise, 0.0);
        l.set_pull(0.0);
        assert_eq!(l.state[1], PinState::Loose);
        assert!(l.step(1, -1).moved);
    }

    #[test]
    fn pulling_with_a_pin_already_too_high_oversets_it() {
        let mut l = lock();
        lift(&mut l, 1, 9);
        assert!(l.set_pull(25.0).contains(&Event::Overset { part: 1 }));
    }

    #[test]
    fn a_spool_catches_until_you_ease_off() {
        let mut l = lock();
        l.set_pull(40.0);
        lift(&mut l, 1, 6);
        let ev = lift(&mut l, 2, 4);
        assert!(ev.contains(&Event::Click { part: 2, depth: 0.5 }));
        assert!(l.feedback().drag[2] == 1.0 && l.feedback().drag[0] == 0.0, "still binding");
        assert!(!l.step(2, 1).moved, "wrench too heavy");
        l.set_pull(20.0);
        lift(&mut l, 2, 2);
        assert_eq!(l.state[2], PinState::Set);
    }

    #[test]
    fn letting_go_drops_everything() {
        let mut l = lock();
        l.set_pull(25.0);
        lift(&mut l, 1, 6);
        assert!(l.set_pull(0.0).contains(&Event::Drop { part: 1 }));
        assert_eq!(l.state, [PinState::Loose; 3]);
    }

    #[test]
    fn jams() {
        let mut l = lock();
        assert!(l.set_pull(80.0).contains(&Event::Jam));
        assert!(!l.step(1, 1).moved);
    }
}
