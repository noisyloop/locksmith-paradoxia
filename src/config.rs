//! Every number you might want to tweak lives here.
//!
//! Change one, run `cargo run --release`, and see what it does. `cargo test`
//! tells you if the locks can still be opened by feel.

// ------------------------------------------------------------------ pull ---
// Pull runs from 0 (hands off) to 100 (as hard as you can).

/// Below this nothing touches anything: every part moves freely.
pub const PULL_MIN: f32 = 10.0;
/// End of the sweet spot on an easy lock. Above it a second part drags too.
pub const SWEET_END_EASY: f32 = 55.0;
/// End of the sweet spot on the tightest lock (narrower: you must be gentler).
pub const SWEET_END_HARD: f32 = 40.0;
/// Above this the lock is jammed and nothing turns.
pub const PULL_JAM: f32 = 80.0;
/// How fast W and S change the pull, per second.
pub const PULL_KEY_SPEED: f32 = 32.0;
/// How strongly the second part drags in the heavy zone, next to the first.
pub const BLUR_STRENGTH: f32 = 0.85;

// ------------------------------------------------------------------ feel ---

/// How quickly a free part follows your hand, in steps per second:
/// wheels, dial, pins, wafers, levers, discs, tubular, safe (`Bench` order,
/// like every list with eight entries here).
pub const FOLLOW_SPEED: [f32; 8] = [22.0, 90.0, 26.0, 26.0, 26.0, 24.0, 26.0, 180.0];
/// How much full drag slows a part: 9 means ten times slower.
pub const DRAG_SLOWDOWN: f32 = 9.0;
/// How far your hand can get ahead of a dragging part, in steps.
pub const MAX_LAG: [f32; 8] = [2.5, 10.0, 2.5, 2.5, 2.5, 2.5, 2.5, 20.0];
/// After a click the part "falls in": this much further hand movement does nothing.
pub const CATCH_STEPS: [f32; 8] = [0.8, 1.2, 1.6, 1.2, 1.2, 1.0, 1.6, 0.0];
/// Steps per second while a key is held down.
pub const KEY_SPEED: [f32; 8] = [7.0, 28.0, 9.0, 8.0, 8.0, 7.0, 9.0, 45.0];
/// How long a key must be held before it repeats, in seconds.
pub const KEY_DELAY: f32 = 0.28;

// ----------------------------------------------------------------- locks ---

pub const WHEELS: usize = 4;
pub const DIGITS: i32 = 10;
/// False gates on each wheel: easy, medium, hard.
pub const FALSE_GATES: [usize; 3] = [0, 1, 3];

pub const DIAL_MARKS: i32 = 40;

/// How many pins: easy, medium, hard.
pub const PINS: [usize; 3] = [3, 4, 5];
/// How many of them are security pins: spool, mushroom or serrated, at random.
pub const TRICK_PINS: [usize; 3] = [0, 1, 3];
/// The highest a pin can be lifted, in steps.
pub const PIN_TOP: i32 = 13;
/// A caught pin only slides on if the wrench is gentler than this.
pub const SPOOL_EASE: f32 = 30.0;
/// A mushroom pin tapers, so it lets go a little sooner than a spool.
pub const MUSHROOM_EASE: f32 = 38.0;

/// The tubular lock: how many pins, and how many times it must be picked. The
/// core stops after each step round, because the pins fall into the next holes.
pub const TUBE_PINS: [usize; 3] = [4, 5, 7];
pub const TUBE_ROUNDS: [u32; 3] = [2, 2, 3];

/// Parts and false gates of the sliding locks: easy, medium, hard.
pub const WAFERS: [usize; 3] = [3, 4, 5];
pub const WAFER_FALSE: [usize; 3] = [0, 0, 1];
pub const WAFER_TRAVEL: i32 = 5;
pub const LEVERS: [usize; 3] = [3, 4, 5];
pub const LEVER_FALSE: [usize; 3] = [0, 1, 2];
pub const LEVER_TRAVEL: i32 = 10;
pub const DISCS: [usize; 3] = [4, 5, 6];
pub const DISC_FALSE: [usize; 3] = [1, 2, 4];
pub const DISC_TRAVEL: i32 = 11;

pub const SAFE_MARKS: i32 = 100;
/// How many marks off a number may be and still work.
pub const SAFE_SLOP: i32 = 1;
/// How high a true gate peaks on the graph, how rough the rest is, and how many
/// weaker false peaks each wheel has: easy, medium, hard.
pub const SAFE_PEAK: [(f32, f32); 3] = [(0.7, 1.0), (0.55, 0.85), (0.42, 0.65)];
pub const SAFE_WOBBLE: [f32; 3] = [0.03, 0.05, 0.05];
pub const SAFE_FALSE: [usize; 3] = [0, 0, 1];

/// A gap between two parts' sizes, in millimetres (smallest, largest).
pub const SIZE_GAP: (f32, f32) = (0.02, 0.05);
/// How much smaller those gaps are on the tightest lock.
pub const TIGHT_GAP: f32 = 0.35;
/// How far a true gate lets the shackle move, in steps (1 = one full step).
pub const TRUE_DEPTH: (f32, f32) = (0.9, 1.0);
/// The same for a false gate. On tight locks the two are nearly equal, so the
/// real clue is whether a *different* part starts to bind.
pub const FALSE_DEPTH_EASY: (f32, f32) = (0.3, 0.45);
pub const FALSE_DEPTH_HARD: (f32, f32) = (0.75, 0.97);

// --------------------------------------------------------------- scoring ---

/// Points for opening a lock: easy, medium, hard.
pub const BASE_POINTS: [i32; 3] = [100, 200, 350];
/// Free moves for each bench at [easy, medium, hard]. About half as
/// many again as the test solver needs (`cargo test par -- --nocapture` prints that).
pub const PAR: [[u32; 3]; 8] = [
    [32, 36, 45],
    [260, 260, 440],
    [32, 45, 65],
    [40, 54, 80],
    [28, 42, 64],
    [45, 70, 130],
    [88, 110, 250],
    [1400, 1400, 1400],
];
/// How many moves over par count as one: a dial has 40 marks to a turn.
pub const PAR_UNIT: [u32; 8] = [1, 20, 1, 1, 1, 1, 1, 50];
pub const OVER_PAR_COST: i32 = 2;
pub const HINT_COST: i32 = 25;
pub const JAM_COST: i32 = 10;
pub const MIN_POINTS: i32 = 10;
/// Each lock in a row without a hint adds this many percent, up to the maximum.
pub const STREAK_STEP: i32 = 10;
pub const STREAK_MAX: i32 = 50;

pub const CHALLENGE_LOCKS: usize = 10;
