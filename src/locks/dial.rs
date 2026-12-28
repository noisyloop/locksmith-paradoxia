//! Bench 2: the round school-locker padlock. Three numbers, but only one dial.
//!
//! Three discs sit on the dial's spindle. Only disc C is fixed to it. Each disc
//! has a tab that pushes its neighbour, but only after nearly a full turn of
//! slack. So the dial drags C, C picks up B, and B picks up A:
//!
//!   turn right 3 times  -> everything is picked up; stop, and A stays there
//!   left, past it once  -> B is picked up the other way; stop, and B stays
//!   right, straight there -> only C moves
//!
//! That is the whole reason you turn right, left, right.
//!
//! Simplified on purpose: the tabs here have no width, so the slack is exactly
//! one turn, and the discs always bind in the order A, B, C.
use super::common::*;
use super::Step;
use crate::config::*;
use crate::feedback::*;
use crate::rng::Rng;

pub const A: usize = 0;
pub const B: usize = 1;
pub const C: usize = 2;
pub const ORDER: [usize; 3] = [A, B, C];

/// The numbers run clockwise around the dial, so turning it to the RIGHT
/// (clockwise) makes the number under the arrow go DOWN.
pub const RIGHT: i32 = -1;
pub const LEFT: i32 = 1;

/// Turns the dial one mark and drags the other discs along. A tab can trail its
/// neighbour by at most one turn. Clamping the gap to that is the entire "pick
/// up" mechanism.
pub fn turn_discs([a, b, c]: &mut [i32; 3], dir: i32, turn: i32) {
    *c += dir.signum();
    *b = (*b).clamp(*c - turn, *c);
    *a = (*a).clamp(*b - turn, *b);
}

/// Is C pushing B, and is B pushing A? +1 left, -1 right, 0 not touching.
pub fn pushing([a, b, c]: [i32; 3], turn: i32) -> [i32; 2] {
    [c - b, b - a].map(|gap| match gap {
        0 => RIGHT,
        g if g == turn => LEFT,
        _ => 0,
    })
}

#[derive(Clone, Debug)]
pub struct DialLock {
    /// Where discs A, B and C are, in marks, counting past full turns.
    /// Always true: 0 <= C - B <= 40 and 0 <= B - A <= 40.
    pub discs_at: [i32; 3],
    pub notches: Vec<Notches>,
    /// Which of the three numbers the player is told.
    pub known: [bool; 3],
    pub pull: f32,
    pub sweet_end: f32,
    pub open: bool,
}

impl DialLock {
    pub fn new(seed: u64, d: Difficulty) -> DialLock {
        let mut rng = Rng::new(seed);
        // Work with 10 slots of 4 marks so numbers never end up side by side.
        let mut notches: Vec<Notches> = Vec::new();
        let mut last_slot = 99;
        for disc in ORDER {
            let previous = last_slot;
            let mut slots = rng.shuffled(10).into_iter().filter(|&s| s != previous && s != 0);
            let mut mark = |rng: &mut Rng| {
                let s = slots.next().unwrap_or(1);
                (s, (s * 4 + rng.below(3)) as i32)
            };
            let (slot, true_gate) = mark(&mut rng);
            last_slot = slot;
            // A false gate on C would be pointless: C seats last, so the lock
            // simply opens or it doesn't.
            let mut false_gates = Vec::new();
            if d.level == Level::Hard && disc != C {
                let (_, m) = mark(&mut rng);
                false_gates.push((m, d.false_depth(&mut rng)));
            }
            notches.push(Notches { true_gate, true_depth: true_depth(&mut rng), false_gates });
        }
        // Leave the discs scattered, as the last person to spin the dial would.
        let b = -(rng.below(DIAL_MARKS as usize) as i32);
        let a = b - rng.below(DIAL_MARKS as usize) as i32;
        DialLock {
            discs_at: [a, b, 0],
            notches,
            known: match d.level {
                Level::Easy => [true, true, true],
                Level::Medium => [true, true, false],
                Level::Hard => [false, false, false],
            },
            pull: 0.0,
            sweet_end: d.sweet_end(),
            open: false,
        }
    }

    /// The mark of each disc that faces its peg.
    pub fn marks(&self) -> [i32; 3] {
        self.discs_at.map(|p| p.rem_euclid(DIAL_MARKS))
    }

    pub fn pushing(&self) -> [i32; 2] {
        pushing(self.discs_at, DIAL_MARKS)
    }

    pub fn load(&self) -> Load {
        disc_load(&self.notches, &ORDER, &self.marks(), self.pull)
    }

    pub fn step(&mut self, dir: i32) -> Step {
        if self.open || self.pull >= PULL_JAM {
            return Step::default();
        }
        let before = self.load();
        turn_discs(&mut self.discs_at, dir, DIAL_MARKS);
        let mut events = vec![Event::Tick { part: 0 }];
        events.extend(load_events(before, self.load(), 0));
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
        let mut events = load_events(before, self.load(), 0);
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
        let load = self.load();
        // There is only one thing to turn, so there is only one drag. In the
        // heavy zone the next disc rubs as well and the dial gets even stiffer.
        let drag = if self.open {
            0.0
        } else {
            (binding_drag(self.pull) * 0.55 + blur_drag(self.pull, self.sweet_end) * 0.6).min(1.0)
        };
        Feedback { drag: vec![drag], rise: load.rise, jammed: self.pull >= PULL_JAM, open: self.open }
    }

    pub fn hint(&self) -> String {
        let [a, b, c] = self.marks();
        let n = |d: usize| self.notches[d].true_gate;
        if a != n(A) {
            return if self.pushing() == [RIGHT, RIGHT] {
                format!("All three discs are moving. Keep turning right and stop at {}.", n(A))
            } else {
                "Turn right (three turns at most) until all three discs move together.".into()
            };
        }
        if b != n(B) {
            return format!("A is set. Turn left, pass {} once, and stop at {}.", n(A), n(B));
        }
        if c != n(C) {
            return format!("A and B are set. Turn right, straight to {}.", n(C));
        }
        "All three gates line up. Pull with W.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn easy(seed: u64) -> DialLock {
        DialLock::new(seed, Difficulty::of(Level::Easy))
    }
    /// Turns until `mark` is under the arrow, `extra` full turns later.
    fn turn_to(l: &mut DialLock, dir: i32, mark: i32, extra: i32) {
        let away = ((mark - l.marks()[C]) * dir).rem_euclid(DIAL_MARKS);
        for _ in 0..away + extra * DIAL_MARKS {
            l.step(dir);
        }
    }

    #[test]
    fn right_left_right_opens_every_dial() {
        for seed in 0..1000 {
            let mut l = easy(seed);
            let n: Vec<i32> = l.notches.iter().map(|d| d.true_gate).collect();
            turn_to(&mut l, RIGHT, n[A], 2);
            assert_eq!(l.marks()[A], n[A]);
            turn_to(&mut l, LEFT, n[B], 1);
            assert_eq!(l.marks()[..2], n[..2], "setting B must not disturb A");
            turn_to(&mut l, RIGHT, n[C], 0);
            assert_eq!(l.marks()[..], n[..], "setting C must not disturb A or B");
            assert!(l.set_pull(20.0).contains(&Event::Open));
        }
    }

    #[test]
    fn skipping_the_extra_left_turn_fails() {
        // The classic mistake: B is never picked up, so it stays with A.
        let mut l = easy(3);
        let n: Vec<i32> = l.notches.iter().map(|d| d.true_gate).collect();
        turn_to(&mut l, RIGHT, n[A], 2);
        turn_to(&mut l, LEFT, n[B], 0);
        turn_to(&mut l, RIGHT, n[C], 0);
        l.set_pull(20.0);
        assert!(!l.open);
    }

    #[test]
    fn discs_wait_a_whole_turn_before_they_move() {
        let mut l = easy(1);
        l.discs_at = [0, 0, 0];
        for _ in 0..DIAL_MARKS {
            l.step(LEFT);
        }
        assert_eq!(l.discs_at, [0, 0, 40]);
        l.step(LEFT);
        assert_eq!(l.discs_at, [0, 1, 41]);
        assert_eq!(l.pushing(), [LEFT, 0]);
    }

    #[test]
    fn jams_like_the_others() {
        let mut l = easy(1);
        assert!(l.set_pull(90.0).contains(&Event::Jam));
        assert!(!l.step(LEFT).moved);
    }

    #[test]
    fn neighbouring_numbers_always_differ() {
        for seed in 0..1000 {
            let l = DialLock::new(seed, Difficulty::of(Level::Hard));
            let n: Vec<i32> = l.notches.iter().map(|d| d.true_gate).collect();
            assert!(n[0] != n[1] && n[1] != n[2]);
            for d in &l.notches {
                assert!(d.false_gates.iter().all(|g| g.0 != d.true_gate));
            }
        }
    }
}
