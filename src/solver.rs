//! Test players. They may only touch a lock through `Hands`, which shows them
//! exactly what a person would sense. If they can open 1,000 random locks at
//! every difficulty, the clues in the game are honest and complete.
use crate::config::*;
use crate::feedback::Event;
use crate::locks::common::{Difficulty, Level};
use crate::locks::{Bench, Lock};

/// The private `lock` field is the point: nothing below can look inside.
mod hands {
    use super::*;

    pub struct Hands {
        lock: Lock,
        pub moves: u32,
    }

    impl Hands {
        pub fn new(lock: Lock) -> Hands {
            Hands { lock, moves: 0 }
        }
        /// Moves a part one step. Returns how stiff it felt and what happened.
        pub fn turn(&mut self, part: usize, dir: i32) -> (f32, Vec<Event>) {
            self.moves += 1;
            assert!(self.moves < 20_000, "the solver is lost");
            self.lock.select(part);
            let felt = self.lock.feedback().drag[part];
            (felt, self.lock.step(part, dir).events)
        }
        pub fn pull(&mut self, pull: f32) -> Vec<Event> {
            self.lock.set_pull(pull)
        }
        pub fn open(&self) -> bool {
            self.lock.feedback().open
        }
        pub fn parts(&self) -> usize {
            self.lock.parts()
        }
    }
}
use hands::Hands;

fn clicked(ev: &[Event]) -> bool {
    ev.iter().any(|e| matches!(e, Event::Click { .. }))
}

/// Wheels and pins: find the stiff one, move it until it clicks, then check
/// whether something else went stiff. If not, that was a false gate: go on.
fn solve_by_binding(h: &mut Hands) {
    h.pull(25.0);
    let mut done = vec![false; h.parts()];
    let mut binding: Option<usize> = None;
    while !h.open() {
        // Nudge every part we haven't seated and see which one resists.
        let mut found = None;
        for p in 0..h.parts() {
            if done[p] || Some(p) == binding {
                continue;
            }
            let (felt, ev) = h.turn(p, 1);
            if ev.iter().any(|e| matches!(e, Event::Drop { .. })) {
                // It had seated by itself. Put it back.
                h.turn(p, -1);
                done[p] = true;
            } else if felt > 0.0 {
                // The nudge itself may have landed it in a gate.
                found = Some((p, clicked(&ev)));
                break;
            }
        }
        let (p, already) = match (found, binding) {
            (Some((p, c)), old) => {
                if let Some(old) = old {
                    done[old] = true; // the load moved on, so that click was real
                }
                (p, c)
            }
            // Nothing else is stiff: the last click was a false gate.
            (None, Some(old)) => (old, false),
            (None, None) => continue,
        };
        binding = Some(p);
        if !already {
            while !h.open() && !clicked(&h.turn(p, 1).1) {}
        }
    }
}

/// The dial, knowing none of the numbers. Hold a light pull and let each disc
/// click in turn. If B never clicks, A was in a false gate.
fn solve_dial(h: &mut Hands) {
    const RIGHT: i32 = -1;
    const LEFT: i32 = 1;
    let turn = DIAL_MARKS as u32;
    for _ in 0..2 * turn {
        h.turn(0, RIGHT); // pick everything up
    }
    h.pull(25.0);
    loop {
        while !clicked(&h.turn(0, RIGHT).1) {} // A is in some gate
        // Sweep B once around. A isn't disturbed until the second turn ends.
        let mut left = 0;
        while left < 2 * turn - 1 {
            left += 1;
            let ev = h.turn(0, LEFT).1;
            if h.open() {
                return;
            }
            if clicked(&ev) {
                // B is in some gate: sweep C, then come back if it was false.
                let back = (turn - 1).min(left);
                for _ in 0..back {
                    h.turn(0, RIGHT);
                    if h.open() {
                        return;
                    }
                }
                for _ in 0..back {
                    h.turn(0, LEFT);
                }
            }
        }
        for _ in 0..2 * turn - 1 {
            h.turn(0, RIGHT); // back to where A was, then on to its next gate
        }
    }
}

fn solve(bench: Bench, seed: u64, d: Difficulty) -> u32 {
    let mut h = Hands::new(Lock::new(bench, seed, d));
    match bench {
        Bench::Dial => solve_dial(&mut h),
        _ => solve_by_binding(&mut h),
    }
    assert!(h.open(), "{bench:?} seed {seed} {d:?}");
    h.moves
}

#[test]
fn feel_alone_opens_a_thousand_locks_at_every_difficulty() {
    for bench in Bench::ALL {
        for level in Level::ALL {
            for seed in 0..1000 {
                solve(bench, seed, Difficulty::of(level));
            }
        }
    }
}

/// Prints how many moves the solver needs, to choose `PAR` in config.rs.
#[test]
fn par_is_fair() {
    for bench in Bench::ALL {
        for level in Level::ALL {
            let total: u32 = (0..1000).map(|s| solve(bench, s, Difficulty::of(level))).sum();
            let (mean, par) = (total / 1000, PAR[bench as usize][level as usize]);
            println!("{bench:?} {level:?}: solver {mean}, par {par}");
            assert!(par >= mean, "{bench:?} {level:?}: solver needs {mean}, par is {par}");
        }
    }
}
