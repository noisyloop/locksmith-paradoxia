//! "How doors fail": seven doors, each with one weak spot to find.
//!
//! A good lock on a weak door is a weak door. This page is about noticing the
//! problem and knowing the fix, which is what a security survey is.
use crate::ui::*;
use macroquad::prelude::*;

pub struct Door {
    pub title: &'static str,
    pub scene: &'static str,
    pub choices: [&'static str; 3],
    pub right: usize,
    pub why: &'static str,
    pub fix: &'static str,
}

pub const DOORS: [Door; 7] = [
    Door {
        title: "The office door",
        scene: "It clicks shut and feels solid. Look closely at the latch and the hole it goes into.",
        choices: ["The handle is too low", "The little guard pin falls into the hole too", "The latch is too short"],
        right: 1,
        why: "The small pin beside the latch must stay pressed against the plate. That is what stops the latch from being pushed back. Here the hole is so big that both drop in.",
        fix: "Fit a strike plate with a smaller hole, so the pin stays pressed.",
    },
    Door {
        title: "The side entrance",
        scene: "A good lock and a heavy door, but the frame has moved over the years.",
        choices: ["The gap leaves the latch in plain view", "The door is too thick", "There is no window"],
        right: 0,
        why: "A wide gap lets someone reach the latch without ever touching the lock.",
        fix: "Realign the door, then cover the gap with a latch guard. A deadbolt helps too.",
    },
    Door {
        title: "The storeroom",
        scene: "This one opens outward, into the alley. You are standing in the alley.",
        choices: ["The lock is upside down", "It opens the wrong way for a store", "The hinge pins are on your side"],
        right: 2,
        why: "If the pins can be taken out from outside, the lock no longer matters: the door comes off the other edge.",
        fix: "Use security hinges, with fixed pins or studs that lock into the frame.",
    },
    Door {
        title: "The back door",
        scene: "Everyone here has a key. Smokers use this door ten times a day.",
        choices: ["Too many people have keys", "A wedge holds it open", "It has no peephole"],
        right: 1,
        why: "The best lock in the world does nothing on an open door. This is one of the most common findings in any survey.",
        fix: "Take the wedge away, fix the closer, and give people a proper way to step outside.",
    },
    Door {
        title: "The key cabinet",
        scene: "One key opens all forty rooms. It was lost in March, and nobody wrote it down.",
        choices: ["One lost key opens everything", "The cabinet is too small", "The keys have no labels"],
        right: 0,
        why: "With a master key, the whole building is only as safe as that one key. Nobody knows who has it now.",
        fix: "Replace the lock cores, split the building into smaller groups, and sign keys in and out.",
    },
    Door {
        title: "The front door",
        scene: "It has a brand new deadbolt, the best in the shop. Look at how the frame is held.",
        choices: ["The bolt is too shiny", "The frame is held by tiny screws", "The door needs a second handle"],
        right: 1,
        why: "The bolt is only as strong as what it slides into. Short screws hold on to thin trim, not to the wall.",
        fix: "Use a heavy strike plate, with long screws that reach the solid wood behind the frame.",
    },
    Door {
        title: "The push-button door",
        scene: "A mechanical lock with buttons and no key. The code hasn't changed in six years.",
        choices: ["The buttons are too small", "It should have more buttons", "Worn buttons show which ones are used"],
        right: 2,
        why: "Four worn buttons turn thousands of guesses into a handful. It is the lesson of every bench here: small signs give a lock away.",
        fix: "Change the code often, use different buttons each time, and replace worn ones.",
    },
];

#[derive(Default)]
pub struct Round {
    pub door: usize,
    pub picked: Option<usize>,
    pub found: u32,
}

pub enum Outcome {
    Stay,
    Leave,
    /// All doors done.
    Finished,
}

impl Round {
    pub fn frame(&mut self, ui: &Ui, live: bool, best: u32) -> Outcome {
        let key = |k| live && is_key_pressed(k);
        ui.text("How doors fail", 40.0, 50.0, 34.0, INK);
        if ui.button(Rect::new(ui.w - 116.0, 16.0, 92.0, 30.0), "Menu Esc", false) || key(KeyCode::Escape) {
            return Outcome::Leave;
        }
        let Some(d) = DOORS.get(self.door) else {
            let c = ui.w / 2.0;
            ui.center(&format!("You spotted {} of {} weak doors", self.found, DOORS.len()), c, 230.0, 36.0, SEATED);
            ui.center(&format!("Your best is {}.", best.max(self.found)), c, 270.0, 22.0, INK);
            ui.center("Now look at your own front door.", c, 330.0, 24.0, INK);
            let menu = ui.button(Rect::new(c - 120.0, 380.0, 240.0, 44.0), "Menu (Enter)", false);
            return if menu || key(KeyCode::Enter) { Outcome::Leave } else { Outcome::Stay };
        };
        ui.text(&format!("{} of {}   Spotted {}", self.door + 1, DOORS.len(), self.found), 40.0, 74.0, 18.0, DIM);
        let pic = Rect::new(40.0, 96.0, 330.0, ui.h - 136.0);
        ui.fill(pic, PAPER_DARK);
        ui.frame(pic, 1.2, DIM);
        picture(ui, self.door, vec2(pic.x + pic.w / 2.0, pic.y + pic.h / 2.0), self.picked.is_some());

        let (x, w) = (400.0, ui.w - 440.0);
        ui.text(d.title, x, 118.0, 28.0, INK);
        let y = ui.wrap(d.scene, x, 146.0, w, 20.0, INK);
        ui.text("What is the weak spot?", x, y + 12.0, 20.0, LOAD);
        for (i, c) in d.choices.iter().enumerate() {
            let r = Rect::new(x, y + 26.0 + i as f32 * 48.0, w, 40.0);
            let hit = ui.button(r, &format!("{}  {c}", i + 1), self.picked == Some(i));
            let hit = hit || key([KeyCode::Key1, KeyCode::Key2, KeyCode::Key3][i]);
            if self.picked.is_some() && i == d.right {
                ui.frame(r, 3.0, SEATED);
            }
            if hit && self.picked.is_none() {
                self.picked = Some(i);
                self.found += (i == d.right) as u32;
                return Outcome::Stay;
            }
        }
        if let Some(p) = self.picked {
            let y = y + 192.0;
            let (word, col) = if p == d.right { ("Spotted.", SEATED) } else { ("Not quite.", WARN) };
            ui.text(word, x, y, 22.0, col);
            let y = ui.wrap(d.why, x, y + 24.0, w, 18.0, INK) + 6.0;
            ui.text("The fix", x, y, 19.0, SEATED);
            ui.wrap(d.fix, x, y + 21.0, w, 18.0, INK);
            if ui.button(Rect::new(x + w - 180.0, ui.h - 78.0, 180.0, 38.0), "Next (Enter)", false) || key(KeyCode::Enter) {
                self.door += 1;
                self.picked = None;
                if self.door == DOORS.len() {
                    return Outcome::Finished;
                }
            }
        }
        Outcome::Stay
    }
}

/// Simple sketches. Once you have answered, a ring marks the weak spot.
fn picture(ui: &Ui, door: usize, c: Vec2, answered: bool) {
    let at = |x: f32, y: f32| c + vec2(x, y);
    let boxed = |x: f32, y: f32, w: f32, h: f32, fill: Color| {
        let r = Rect::new(c.x + x, c.y + y, w, h);
        ui.fill(r, fill);
        ui.frame(r, 1.5, INK);
    };
    let label = |t: &str, x: f32, y: f32| ui.center(t, c.x + x, c.y + y, 16.0, DIM);
    let weak = match door {
        0 => {
            // The door edge on the left, the plate on the frame on the right.
            boxed(-110.0, -130.0, 90.0, 260.0, PAPER_LIGHT);
            boxed(20.0, -130.0, 90.0, 260.0, PAPER_LIGHT);
            boxed(20.0, -52.0, 50.0, 96.0, PAPER_DARK);
            boxed(-20.0, -34.0, 66.0, 38.0, FAINT);
            boxed(-20.0, 14.0, 60.0, 14.0, FAINT);
            label("door", -65.0, 160.0);
            label("frame", 65.0, 160.0);
            label("latch", -65.0, -10.0);
            label("pin", -65.0, 26.0);
            (at(24.0, 21.0), 26.0)
        }
        1 => {
            boxed(-120.0, -150.0, 120.0, 300.0, PAPER_LIGHT);
            boxed(36.0, -150.0, 80.0, 300.0, PAPER_LIGHT);
            boxed(0.0, -12.0, 48.0, 24.0, FAINT);
            ui.disc(at(-28.0, 0.0), 9.0, INK);
            label("door", -65.0, 176.0);
            label("frame", 76.0, 176.0);
            (at(18.0, 0.0), 30.0)
        }
        2 => {
            boxed(-80.0, -150.0, 160.0, 300.0, PAPER_LIGHT);
            for y in [-110.0, -10.0, 90.0] {
                boxed(-92.0, y, 24.0, 40.0, FAINT);
                boxed(-84.0, y - 7.0, 8.0, 54.0, INK);
            }
            ui.disc(at(60.0, 10.0), 8.0, INK);
            label("seen from the alley", 0.0, 176.0);
            (at(-80.0, 10.0), 40.0)
        }
        3 => {
            // Standing open, with a wedge under it.
            boxed(-90.0, -150.0, 170.0, 290.0, PAPER_DARK);
            let q = [at(-90.0, -150.0), at(10.0, -120.0), at(10.0, 165.0), at(-90.0, 140.0)];
            ui.tri(q[0], q[1], q[2], PAPER_LIGHT);
            ui.tri(q[0], q[2], q[3], PAPER_LIGHT);
            ui.path(&[q[0], q[1], q[2], q[3], q[0]], 1.5, INK);
            ui.disc(at(-6.0, 20.0), 6.0, INK);
            ui.tri(at(6.0, 168.0), at(48.0, 168.0), at(6.0, 150.0), LOAD);
            (at(26.0, 160.0), 30.0)
        }
        4 => {
            boxed(-120.0, -140.0, 240.0, 230.0, PAPER_LIGHT);
            for i in 0..40 {
                let p = at(-98.0 + (i % 8) as f32 * 28.0, -112.0 + (i / 8) as f32 * 42.0);
                ui.ring(p, 5.0, 1.3, DIM);
                ui.line(p + vec2(0.0, 5.0), p + vec2(0.0, 20.0), 1.6, DIM);
            }
            ui.ring(at(0.0, 126.0), 12.0, 2.0, FAINT);
            ui.dashed(at(0.0, 138.0), at(0.0, 172.0), DIM);
            label("master: ?", 60.0, 146.0);
            (at(0.0, 140.0), 38.0)
        }
        5 => {
            boxed(-120.0, -130.0, 100.0, 260.0, PAPER_LIGHT);
            boxed(-14.0, -130.0, 24.0, 260.0, PAPER_LIGHT);
            boxed(22.0, -130.0, 90.0, 260.0, PAPER_DARK);
            boxed(-50.0, -16.0, 54.0, 32.0, INK);
            for y in [-44.0, 36.0] {
                ui.line(at(-10.0, y), at(7.0, y), 4.0, LOAD);
            }
            label("door", -70.0, 156.0);
            label("trim", -2.0, 156.0);
            label("wall", 66.0, 156.0);
            (at(-1.0, 38.0), 24.0)
        }
        _ => {
            boxed(-70.0, -150.0, 140.0, 300.0, PAPER_LIGHT);
            for i in 0..10 {
                let p = at(-28.0 + (i % 2) as f32 * 56.0, -112.0 + (i / 2) as f32 * 46.0);
                let worn = [1, 4, 5, 8].contains(&i);
                ui.disc(p, 16.0, if worn { DIM } else { PAPER_DARK });
                ui.ring(p, 16.0, if worn { 0.6 } else { 2.0 }, INK);
                if !worn {
                    ui.center(&((i + 1) % 10).to_string(), p.x, p.y + 6.0, 20.0, INK);
                }
            }
            boxed(-30.0, 112.0, 60.0, 16.0, FAINT);
            (at(28.0, -112.0), 24.0)
        }
    };
    if answered {
        ui.ring(weak.0, weak.1 + (ui.t * 4.0).sin() * 2.0, 3.0, LOAD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_use_plain_letters_and_answers_exist() {
        for d in DOORS {
            assert!(d.right < 3);
            assert!([d.title, d.scene, d.why, d.fix].iter().chain(&d.choices).all(|t| t.is_ascii()));
        }
    }
}
