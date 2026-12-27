//! The one idea every lock here shares: no two parts are made exactly the same
//! size, so when you pull, ONE of them touches first and carries the load.
//! Move that one until it seats, and the load jumps to the next.
use crate::config::*;
use crate::feedback::Event;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "Easy",
            Level::Medium => "Medium",
            Level::Hard => "Hard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    pub level: Level,
    /// 0 = roomy, 1 = the parts are nearly the same size and the clues blur.
    pub tightness: f32,
}

impl Difficulty {
    pub fn of(level: Level) -> Difficulty {
        Difficulty { level, tightness: [0.0, 0.35, 1.0][level as usize] }
    }
    pub fn sweet_end(self) -> f32 {
        mix(SWEET_END_EASY, SWEET_END_HARD, self.tightness)
    }
    pub fn false_depth(self, rng: &mut Rng) -> f32 {
        let lo = mix(FALSE_DEPTH_EASY.0, FALSE_DEPTH_HARD.0, self.tightness);
        let hi = mix(FALSE_DEPTH_EASY.1, FALSE_DEPTH_HARD.1, self.tightness);
        rng.range(lo, hi)
    }
}

pub fn true_depth(rng: &mut Rng) -> f32 {
    rng.range(TRUE_DEPTH.0, TRUE_DEPTH.1)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Random sizes for `n` parts, and the binding order they lead to.
///
/// `sizes[i]` is how many millimetres part `i` falls short of the biggest one.
/// The biggest touches first, so sorting by size IS the binding order. Every
/// gap is at least `SIZE_GAP.0 * TIGHT_GAP`, so there is never a tie.
pub fn random_sizes(rng: &mut Rng, n: usize, d: Difficulty) -> (Vec<f32>, Vec<usize>) {
    let order = rng.shuffled(n);
    let mut sizes = vec![0.0; n];
    let mut short_by = 0.0;
    for &part in &order {
        sizes[part] = short_by;
        short_by += rng.range(SIZE_GAP.0, SIZE_GAP.1) * mix(1.0, TIGHT_GAP, d.tightness);
    }
    (sizes, order)
}

/// The notches around the rim of a wheel or disc.
#[derive(Clone, Debug)]
pub struct Notches {
    pub true_gate: i32,
    pub true_depth: f32,
    /// (where, how deep)
    pub false_gates: Vec<(i32, f32)>,
}

/// How the load sits inside the lock.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Load {
    /// How many parts, in binding order, have seated.
    pub seated: usize,
    /// The binding part and the depth of the false gate it is resting in.
    pub in_false: Option<(usize, f32)>,
    /// How far the shackle has risen, in steps.
    pub rise: f32,
    /// The part of `rise` that seated parts account for.
    pub seated_rise: f32,
}

/// Works out the load for locks made of notched discs.
/// `at[i]` is the mark of disc `i` that faces its peg.
pub fn disc_load(discs: &[Notches], order: &[usize], at: &[i32], pull: f32) -> Load {
    let mut load = Load::default();
    if pull < PULL_MIN {
        return load; // nothing is touching anything
    }
    for &i in order {
        let d = &discs[i];
        if at[i] == d.true_gate {
            load.seated += 1;
            load.rise += d.true_depth;
            load.seated_rise = load.rise;
            continue;
        }
        // The first disc that isn't at its true gate stops the shackle here. A
        // false gate lets it creep up a bit, but not enough to reach the next
        // disc, so this one goes on binding.
        if let Some(&(_, depth)) = d.false_gates.iter().find(|g| g.0 == at[i]) {
            load.in_false = Some((i, depth));
            load.rise += depth;
        }
        break;
    }
    load
}

/// The clicks and drops you would feel when the load changes. `part` is the
/// one your hand is on.
pub fn load_events(before: Load, after: Load, part: usize) -> Vec<Event> {
    let mut ev = Vec::new();
    if after.seated > before.seated {
        ev.push(Event::Click { part, depth: after.rise - before.seated_rise });
    } else if after.seated < before.seated {
        ev.push(Event::Drop { part });
    } else if after.in_false != before.in_false {
        if let Some((_, depth)) = after.in_false {
            ev.push(Event::Click { part, depth });
        }
    }
    ev
}
