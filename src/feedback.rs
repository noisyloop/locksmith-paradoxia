//! What a person holding the lock can sense, and nothing more.
//!
//! Sound, Blind mode and the test solvers use only these types. That keeps the
//! game honest: if a solver can open a lock through `Feedback`, so can you.
use crate::config::*;

/// Something that just happened, that you would feel or hear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A part passed one step. Always the same tick, so ticks reveal nothing.
    Tick { part: usize },
    /// Something dropped into a gate. `depth` is how far the shackle moved.
    /// It does NOT say whether the gate was true: that is for you to work out.
    Click { part: usize, depth: f32 },
    /// The shackle (or core) slipped back.
    Drop { part: usize },
    /// A pin was pushed too far and is stuck until you let go.
    Overset { part: usize },
    /// The core turned one step and every pin fell into a new hole.
    Relock,
    /// Pulled so hard that nothing turns.
    Jam,
    Open,
}

/// How the lock feels right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    /// 0 = moves freely, 1 = will hardly move. One per wheel, dial or pin.
    pub drag: Vec<f32>,
    /// How far the shackle has risen (or the core has turned), in steps.
    pub rise: f32,
    pub jammed: bool,
    pub open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Light,
    Sweet,
    Heavy,
    Jammed,
}

impl Zone {
    pub fn name(self) -> &'static str {
        match self {
            Zone::Light => "TOO LIGHT",
            Zone::Sweet => "SWEET SPOT",
            Zone::Heavy => "HEAVY",
            Zone::Jammed => "JAMMED",
        }
    }
}

/// `sweet_end` differs from lock to lock: tighter locks blur sooner.
pub fn zone(pull: f32, sweet_end: f32) -> Zone {
    if pull < PULL_MIN {
        Zone::Light
    } else if pull <= sweet_end {
        Zone::Sweet
    } else if pull < PULL_JAM {
        Zone::Heavy
    } else {
        Zone::Jammed
    }
}

/// Drag on the binding part. It starts well above zero, because the moment a
/// part carries load you can feel it, and then grows smoothly with the pull.
pub fn binding_drag(pull: f32) -> f32 {
    if pull < PULL_MIN {
        return 0.0;
    }
    let t = ((pull - PULL_MIN) / (PULL_JAM - PULL_MIN)).clamp(0.0, 1.0);
    0.25 + 0.75 * t
}

/// Drag on the next part in line. Zero in the sweet spot, then it catches up
/// with the binding part. That is why pulling hard makes the clues blur.
pub fn blur_drag(pull: f32, sweet_end: f32) -> f32 {
    let t = ((pull - sweet_end) / (PULL_JAM - sweet_end)).clamp(0.0, 1.0);
    binding_drag(pull) * t * BLUR_STRENGTH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_meet_where_the_config_says() {
        assert_eq!(zone(9.9, 55.0), Zone::Light);
        assert_eq!(zone(10.0, 55.0), Zone::Sweet);
        assert_eq!(zone(55.0, 55.0), Zone::Sweet);
        assert_eq!(zone(55.1, 55.0), Zone::Heavy);
        assert_eq!(zone(80.0, 55.0), Zone::Jammed);
    }

    #[test]
    fn drag_only_ever_grows_and_the_next_part_never_beats_the_binding_one() {
        let mut last = 0.0;
        for p in 0..=100 {
            let p = p as f32;
            assert!(binding_drag(p) >= last);
            last = binding_drag(p);
            assert!(blur_drag(p, 55.0) <= binding_drag(p));
        }
        assert_eq!(blur_drag(50.0, 55.0), 0.0);
        assert!(blur_drag(70.0, 55.0) > 0.0);
    }
}
