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
            assert!(self.moves < 30_000, "the solver is lost");
            self.lock.select(part);
            let felt = self.lock.feedback().drag[part];
            (felt, self.lock.step(part, dir).events)
        }
        pub fn pull(&mut self, pull: f32) -> Vec<Event> {
            self.lock.set_pull(pull)
        }
        /// How far the shackle, core or lever has moved.
        pub fn rise(&self) -> f32 {
            self.lock.feedback().rise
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
    let mut dir = 1;
    while !h.open() {
        // Nudge every part we haven't seated and see which one resists.
        let mut found = None;
        for p in 0..h.parts() {
            if done[p] || Some(p) == binding {
                continue;
            }
            let (mut felt, mut ev) = h.turn(p, 1);
            let mut nudge = 1;
            if ev.is_empty() {
                nudge = -1; // it was at the end of its travel
                (felt, ev) = h.turn(p, -1);
            }
            if ev.iter().any(|e| matches!(e, Event::Drop { .. })) {
                // It had seated by itself. Put it back.
                h.turn(p, -nudge);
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
                dir = 1;
                (p, c)
            }
            // Nothing else is stiff: the last click was a false gate.
            (None, Some(old)) => (old, false),
            (None, None) => continue,
        };
        binding = Some(p);
        if !already {
            while !h.open() {
                let ev = h.turn(p, dir).1;
                if ev.contains(&Event::Relock) {
                    // A tubular lock: all over again.
                    done.fill(false);
                    binding = None;
                    break;
                }
                if ev.is_empty() {
                    dir = -dir; // the end of its travel: look the other way
                }
                if clicked(&ev) {
                    break;
                }
            }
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

/// The safe: one graph with all wheels turning, then one turn back for wheel C
/// alone and another for B. Every wheel's number is the tallest peak left over.
fn solve_safe(h: &mut Hands) {
    const RIGHT: i32 = -1;
    const LEFT: i32 = 1;
    let mut at = 0i32; // the number under the arrow, which anyone can see
    fn sweep(h: &mut Hands, at: &mut i32, dir: i32) -> Vec<f32> {
        let mut graph = vec![0.0; SAFE_MARKS as usize];
        for _ in 0..SAFE_MARKS {
            h.turn(0, dir);
            *at = (*at + dir).rem_euclid(SAFE_MARKS);
            graph[*at as usize] = h.rise();
        }
        graph
    }
    fn tallest(graph: &[f32], not_near: &[i32]) -> i32 {
        (0..SAFE_MARKS)
            .filter(|&m| not_near.iter().all(|&n| crate::locks::safe::apart(m, n) > 3))
            .max_by(|&a, &b| graph[a as usize].total_cmp(&graph[b as usize]))
            .unwrap()
    }
    sweep(h, &mut at, RIGHT);
    sweep(h, &mut at, RIGHT);
    h.pull(25.0);
    let all = sweep(h, &mut at, RIGHT);
    let c = tallest(&sweep(h, &mut at, LEFT), &[]);
    let b = tallest(&sweep(h, &mut at, LEFT), &[c]);
    let a = tallest(&all, &[b, c]);
    h.pull(0.0);
    for (dir, to, extra) in [(RIGHT, a, 2), (LEFT, b, 1), (RIGHT, c, 0)] {
        let n = ((to - at) * dir).rem_euclid(SAFE_MARKS) + extra * SAFE_MARKS;
        for _ in 0..n {
            h.turn(0, dir);
        }
        at = to;
    }
    h.pull(25.0);
}

fn solve(bench: Bench, seed: u64, d: Difficulty) -> u32 {
    let mut h = Hands::new(Lock::new(bench, seed, d));
    match bench {
        Bench::Dial => solve_dial(&mut h),
        Bench::Safe => solve_safe(&mut h),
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
