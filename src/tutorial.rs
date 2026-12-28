//! The lessons. Each step sets up a lock, says at most two sentences, and
//! finishes when you DO the thing.
use crate::config::*;
use crate::feedback::{zone, Zone};
use crate::locks::common::*;
use crate::locks::dial::{A, B, C, LEFT, RIGHT};
use crate::locks::pin::Trick;
use crate::locks::{Bench, Lock};
use crate::session::Session;

pub struct Lesson {
    pub title: &'static str,
    pub text: &'static str,
    /// No see-through view and no gauge.
    pub blind: bool,
}

const fn lesson(title: &'static str, text: &'static str) -> Lesson {
    Lesson { title, text, blind: false }
}

const WHEEL: [Lesson; 8] = [
    lesson("Parts of the lock", "Four wheels stop the shackle from lifting. Pick each wheel in turn with Left and Right, or click it."),
    lesson("What a gate is", "Each wheel has one deep notch, its gate. Turn wheel 1 with Up and Down until the gate faces the peg below it."),
    lesson("Pull and the sweet spot", "Pulling the shackle presses the pegs up. Hold W, stop in the sweet spot and stay there for two seconds."),
    lesson("Why one wheel binds first", "The wheels differ by hundredths of a millimetre, so one peg lands first. Press Z to see it, then turn the wheel that drags."),
    lesson("Seating a wheel", "Keep a light pull and turn the dragging wheel until it clicks. The load then jumps to another wheel."),
    lesson("False gates", "Shallow notches click too, but the same wheel keeps dragging. Find a false gate, then go on until the wheel truly seats."),
    lesson("Too much pull", "Pull past 80 until the lock jams. Then ease back with S to the sweet spot."),
    Lesson { title: "Going blind", text: "No picture and no gauge now. Find the wheel that lags behind your hand, turn it until it clicks, and repeat until the lock opens.", blind: true },
];

const DIAL: [Lesson; 6] = [
    lesson("One dial, three discs", "Only disc C is fixed to the dial. Turn the dial with Left and Right, or drag it, for one whole turn."),
    lesson("Picking up", "Each disc pushes the next, but only after a turn of slack. Turn right until all three discs move together."),
    lesson("First number", "Disc A moves last, so it is set first. Keep turning right and stop at the first number."),
    lesson("Second number", "Turn left, pass the first number once, and stop at the second. That one extra turn is what picks up disc B."),
    lesson("Third number", "Turn right, straight to the third number: only disc C moves now. Then pull with W."),
    lesson("Finding a number by feel", "A and B are set, but the last number is missing. Hold a light pull and turn right until the lock opens."),
];

const PIN: [Lesson; 8] = [
    lesson("Parts of the lock", "Pins on springs stop the core from turning. Move the pick under each pin with Left and Right."),
    lesson("The shear line", "Each pin is cut in two. Lift pin 1 with Up until the cut is level with the shear line."),
    lesson("The tension wrench", "The L-shaped wrench turns the core gently, just like pulling a shackle. Hold W and stay in the sweet spot for two seconds."),
    lesson("Setting a pin", "One pin binds first, and it feels stiff. Lift that pin until it clicks: its top half now rests on the ledge."),
    lesson("Too far", "Push a pin past its click and it gets stuck, which is called overset. Do that once, then let go with Space to drop everything."),
    lesson("Spool pins", "A spool has a narrow waist that clicks too early. Find the false set, then lift on with the wrench below 30."),
    lesson("Serrated pins", "Fine grooves make this pin click several times on the way up. Keep lifting gently until a different pin goes stiff."),
    lesson("Open it", "Find the stiff pin, lift until it clicks, find the next one. Open the lock."),
];

const WAFER: [Lesson; 4] = [
    lesson("Flat plates", "Each wafer is one flat plate that sticks out of the core and stops it turning. Try each one with Left and Right."),
    lesson("Flush, not high", "A wafer must sit exactly level with both lines. Some go up and some go down, so move wafer 1 until it is flush."),
    lesson("Feel for the stiff one", "Hold a light pressure with W and find the stiff wafer. Move it either way until it clicks."),
    lesson("Open it", "Too far blocks it again, but you can always come back. Open the lock."),
];

const LEVER: [Lesson; 4] = [
    lesson("Levers and the bolt", "The bolt can only slide when every lever's slot lines up with it. Try each lever with Left and Right."),
    lesson("Line up a slot", "Lift lever 1 with Up until its deep slot is level with the bolt."),
    lesson("False slots", "Shallow slots catch the bolt too, but the same lever stays stiff. Find one with a light pressure, then lift on until it truly seats."),
    lesson("Open it", "Stiff lever, click, next stiff lever. Open the lock."),
];

const DISC: [Lesson; 4] = [
    lesson("A row of discs", "These discs turn instead of lifting. Try each one with Left and Right."),
    lesson("No springs", "Turn disc 1 with Up, then pick another disc. Nothing springs back: a disc stays where you leave it."),
    lesson("Many false gates", "Good disc locks are full of false gates. Pull lightly, find one, then go on until the disc truly seats."),
    lesson("Open it", "If you reach the end of a disc's travel, turn it back the other way. Open the lock."),
];

const TUBE: [Lesson; 3] = [
    lesson("Pins in a circle", "The same pins as before, but arranged in a ring. They are drawn unrolled here, so try each one with Left and Right."),
    lesson("It locks again", "Set every pin with a light wrench. The core then turns one step, and the pins fall into the next holes."),
    lesson("Keep going", "The binding order changes after each step. Pick it again until it opens."),
];

const SAFE: [Lesson; 5] = [
    lesson("Nothing clicks here", "Behind this dial are three wheels, like the discs in the round padlock. Turn right until all three move together."),
    lesson("Take readings", "Rest the lever on the wheels with W, in the sweet spot. Then turn right for one full turn and watch the graph rise at three numbers."),
    lesson("Whose peak is it?", "Keep the lever resting and turn left for one turn. Only wheel C moves now, so the one new peak is C's number."),
    lesson("The next wheel", "Turn left for one more turn with the lever resting. B moves as well now, so the extra peak is B's."),
    lesson("Dial it", "The peak left over is A's. Let go, turn right three turns to the first number, left past it once to the second, right to the third, and pull."),
];

pub fn lessons(bench: Bench) -> &'static [Lesson] {
    match bench {
        Bench::Wheel => &WHEEL,
        Bench::Dial => &DIAL,
        Bench::Pin => &PIN,
        Bench::Wafer => &WAFER,
        Bench::Lever => &LEVER,
        Bench::Disc => &DISC,
        Bench::Tube => &TUBE,
        Bench::Safe => &SAFE,
    }
}

/// The lock for a step. Seeds are fixed so a lesson is the same every time.
pub fn setup(bench: Bench, step: usize) -> Session {
    let d = Difficulty::of(Level::Easy);
    let seed = 100 + step as u64;
    let mut lock = Lock::new(bench, seed, d);
    match &mut lock {
        Lock::Wheel(l) if step == 5 => {
            // Put a false gate on every wheel, always met before the true one
            // whichever way you turn.
            for (n, w) in l.notches.iter_mut().zip(&mut l.wheels) {
                w.turned = n.true_gate + 5;
                n.false_gates = [2, 8].map(|k| ((n.true_gate + k).rem_euclid(DIGITS), 0.4)).to_vec();
            }
        }
        Lock::Dial(l) => {
            let [a, b] = [A, B].map(|d| l.notches[d].true_gate);
            // Each step starts where the one before it ended.
            l.discs_at = match step {
                0 | 1 => l.discs_at,
                // All together, a third of a turn before the first number.
                2 => [a + 13; 3],
                3 => [a; 3],
                _ => {
                    let left = DIAL_MARKS + (b - a).rem_euclid(DIAL_MARKS);
                    [a, a + left - DIAL_MARKS, a + left]
                }
            };
            l.known[C] = step != 5;
        }
        Lock::Pin(l) if bench == Bench::Pin && (step == 5 || step == 6) => {
            for p in &mut l.pins {
                p.make(if step == 5 { Trick::Spool } else { Trick::Serrated }, 0.4);
            }
        }
        Lock::Slide(l) if step == 2 && bench != Bench::Wafer => {
            // Only the way up leads anywhere from 0, and a false gate is on it.
            for n in &mut l.notches {
                n.true_gate = n.true_gate.max(5);
                n.false_gates = vec![(n.true_gate - 3, 0.4)];
            }
        }
        Lock::Safe(l) => {
            // Each step starts where the one before it ended.
            if step >= 1 {
                l.discs_at = [0; 3];
            }
            if step >= 2 {
                l.set_pull(25.0);
                (0..SAFE_MARKS).for_each(|_| {
                    l.step(RIGHT);
                });
                // Park clear of every gate, so no wheel left behind adds a peak.
                while l.reading() > 0.3 {
                    l.step(RIGHT);
                }
            }
            if step >= 3 {
                (0..SAFE_MARKS).for_each(|_| {
                    l.step(LEFT);
                });
            }
            l.known = [step >= 4; 3];
            l.set_pull(0.0);
        }
        _ => {}
    }
    Session::with_lock(lock, seed, d)
}

pub fn done(bench: Bench, step: usize, s: &Session, zoom_seen: bool) -> bool {
    let st = &s.stats;
    let now = zone(s.lock.pull(), s.lock.sweet_end());
    let all_touched = st.touched == (1 << s.lock.parts()) - 1;
    match (&s.lock, step) {
        (Lock::Safe(l), _) => {
            let filled = |g: &[Option<f32>]| g.iter().flatten().count() >= 95;
            match step {
                0 => l.pushing() == [RIGHT, RIGHT],
                1 => filled(&l.graph.together),
                2 => filled(&l.graph.apart),
                3 => l.pushing()[0] == LEFT && st.moves >= 95 && filled(&l.graph.apart),
                _ => s.lock.is_open(),
            }
        }
        (_, 0) if bench != Bench::Dial => all_touched,
        (Lock::Pin(_), 1) if bench == Bench::Tube => st.relocks >= 1,
        (Lock::Pin(_), _) if bench == Bench::Tube => s.lock.is_open(),
        (Lock::Slide(l), 1) if bench == Bench::Disc => l.at[0] != 0 && s.selected != 0,
        (Lock::Slide(l), 1) => l.at[0] == l.notches[0].true_gate,
        (Lock::Slide(_), 2) if bench == Bench::Wafer => st.seats >= 1,
        (Lock::Slide(_), 2) => st.false_clicks >= 1 && st.seats >= 1,
        (Lock::Wheel(l), 1) => l.wheels[0].digit() == l.notches[0].true_gate,
        (Lock::Wheel(_), 2) | (Lock::Pin(_), 2) => st.sweet_seconds >= 2.0,
        (Lock::Wheel(_), 3) => zoom_seen && st.binding_moves >= 1,
        (Lock::Wheel(_), 4) | (Lock::Pin(_), 3) => st.seats >= 1,
        (Lock::Wheel(_), 5) | (Lock::Pin(_), 5 | 6) => st.false_clicks >= 1 && st.seats >= 1,
        (Lock::Wheel(_), 6) => st.jams >= 1 && now == Zone::Sweet,
        (Lock::Dial(_), 0) => st.moves >= DIAL_MARKS as u32,
        (Lock::Dial(l), 1) => l.pushing() == [RIGHT, RIGHT],
        (Lock::Dial(l), 2) => l.pushing() == [RIGHT, RIGHT] && resting(s) && l.marks()[A] == l.notches[A].true_gate,
        (Lock::Dial(l), 3) => resting(s) && (0..2).all(|d| l.marks()[d] == l.notches[d].true_gate),
        (Lock::Pin(l), 1) => l.height[0] == l.pins[0].set_at,
        (Lock::Pin(_), 4) => st.oversets >= 1 && now == Zone::Light,
        _ => s.lock.is_open(),
    }
}

/// The dial has stopped, and isn't just passing through.
fn resting(s: &Session) -> bool {
    (s.hand[0] - s.shown[0]).abs() < 0.05
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_step_starts_finished_and_every_text_is_short() {
        for bench in Bench::ALL {
            for (i, l) in lessons(bench).iter().enumerate() {
                assert!(!done(bench, i, &setup(bench, i), false), "{bench:?} {i}");
                assert!(l.text.matches(['.', '?', '!']).count() <= 2, "{}", l.text);
                assert!(l.text.is_ascii(), "the built-in font only has plain letters");
            }
        }
    }

    fn go(s: &mut Session, dir: i32, n: i32) {
        for _ in 0..n {
            s.tap(dir);
            for _ in 0..60 {
                s.update(1.0 / 60.0);
            }
        }
    }

    #[test]
    fn dial_lessons_can_be_done_as_written() {
        let numbers = |s: &Session| match &s.lock {
            Lock::Dial(l) => [A, B, C].map(|d| l.notches[d].true_gate),
            _ => unreachable!(),
        };
        let mut s = setup(Bench::Dial, 1);
        go(&mut s, -1, 120);
        assert!(done(Bench::Dial, 1, &s, false));
        let mut s = setup(Bench::Dial, 2);
        go(&mut s, -1, 13);
        assert!(done(Bench::Dial, 2, &s, false));
        let mut s = setup(Bench::Dial, 3);
        let [a, b, _] = numbers(&s);
        go(&mut s, 1, 40 + (b - a).rem_euclid(40));
        assert!(done(Bench::Dial, 3, &s, false));
        for step in [4, 5] {
            let mut s = setup(Bench::Dial, step);
            s.set_pull(25.0);
            go(&mut s, -1, 39);
            assert!(done(Bench::Dial, step, &s, false), "{step}");
        }
    }

    #[test]
    fn safe_lessons_can_be_done_as_written() {
        for (step, dir, turns) in [(0, -1, 3), (1, -1, 1), (2, 1, 1), (3, 1, 1)] {
            let mut s = setup(Bench::Safe, step);
            s.set_pull(if step == 0 { 0.0 } else { 25.0 });
            for _ in 0..turns * SAFE_MARKS {
                s.tap(dir);
                s.update(0.1);
            }
            assert!(done(Bench::Safe, step, &s, false), "{step}");
        }
    }

    #[test]
    fn false_gate_lessons_meet_a_false_gate_first() {
        for (bench, step, dirs) in [(Bench::Wheel, 5, [1, -1]), (Bench::Pin, 5, [1, 1]), (Bench::Pin, 6, [1, 1]), (Bench::Lever, 2, [1, 1]), (Bench::Disc, 2, [1, 1])] {
            for dir in dirs {
                let mut s = setup(bench, step);
                s.set_pull(25.0);
                let p = s.lock.binding().unwrap();
                s.select(p);
                while s.stats.false_clicks == 0 {
                    go(&mut s, dir, 1);
                }
                assert_eq!(s.stats.seats, 0);
                while s.stats.seats == 0 {
                    go(&mut s, dir, 1);
                }
                assert!(done(bench, step, &s, false));
            }
        }
    }
}
