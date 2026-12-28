//! Screens, modes and controls.
use crate::audio::{Audio, Sfx};
use crate::config::*;
use crate::doors;
use crate::feedback::Event;
use crate::locks::common::{Difficulty, Level};
use crate::locks::Bench;
use crate::render::{self, View};
use crate::rng::fresh_seed;
use crate::save::Save;
use crate::score::{self, Score};
use crate::session::Session;
use crate::tutorial;
use crate::ui::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Learn,
    Practice,
    Challenge,
    Blind,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::Learn, Mode::Practice, Mode::Challenge, Mode::Blind];
    fn name(self) -> &'static str {
        ["Learn", "Practice", "Challenge", "Blind"][self as usize]
    }
    fn about(self) -> &'static str {
        match self {
            Mode::Learn => "Short lessons. Each step ends when you do the thing yourself.",
            Mode::Practice => "Any level, with every aid and undo. No score.",
            Mode::Challenge => "Ten locks that get harder, for points. Looking inside costs a hint.",
            Mode::Blind => "No picture, no gauge, double points. Only lag, sound and the shackle.",
        }
    }
    fn picks_level(self) -> bool {
        matches!(self, Mode::Practice | Mode::Blind)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Play,
    /// The end of a Challenge.
    Summary,
    RealLocks,
    Doors,
}

/// What the mouse is holding, and where it was last frame.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Nothing,
    Pull,
    Wheel,
    Dial,
    Pin,
}

pub struct App {
    pub quit: bool,
    pub screen: Screen,
    pub help: bool,
    pub zoom: bool,
    pub session: Session,
    save: Save,
    audio: Audio,
    view: View,
    mode: Mode,
    bench: Bench,
    level: Level,
    see: bool,
    peeked: bool,
    zoom_seen: bool,
    grab: Grab,
    last_mouse: Vec2,
    /// How long the turn key has been held, and whether a click stopped it.
    held: f32,
    held_steps: f32,
    held_stopped: bool,
    hint: Option<String>,
    /// The last thing you felt, in words, and how long ago.
    caption: (&'static str, f32),
    last_creak: i32,
    /// Seconds since the lock opened or the lesson step was done.
    finished: Option<f32>,
    result: Option<Score>,
    new_best: bool,
    lesson: usize,
    challenge_index: usize,
    challenge_total: i32,
    pub doors: doors::Round,
}

impl App {
    pub fn new(audio: Audio) -> App {
        let save = Save::load();
        let level = Level::ALL[save.level as usize];
        let session = Session::new(Bench::Wheel, 1, Difficulty::of(level));
        App {
            quit: false,
            screen: Screen::Menu,
            help: false,
            zoom: false,
            view: View::new(&session),
            session,
            audio,
            // Someone new starts with the lessons.
            mode: if save.lessons.iter().all(|n| *n == 0) { Mode::Learn } else { Mode::Practice },
            save,
            bench: Bench::Wheel,
            level,
            see: true,
            peeked: false,
            zoom_seen: false,
            grab: Grab::Nothing,
            last_mouse: Vec2::ZERO,
            held: 0.0,
            held_steps: 0.0,
            held_stopped: false,
            hint: None,
            caption: ("", 9.0),
            last_creak: 0,
            finished: None,
            result: None,
            new_best: false,
            lesson: 0,
            challenge_index: 0,
            challenge_total: 0,
            doors: doors::Round::default(),
        }
    }

    // --------------------------------------------------- starting things ---

    pub fn start(&mut self, bench: Bench, mode: Mode, level: Level, seed: u64) {
        self.bench = bench;
        self.mode = mode;
        self.level = level;
        self.challenge_index = 0;
        self.challenge_total = 0;
        self.see = matches!(mode, Mode::Learn | Mode::Practice);
        self.screen = Screen::Play;
        self.save.level = level as u32;
        if mode == Mode::Learn {
            // Carry on where you stopped, or start over if you had finished.
            let n = tutorial::lessons(bench).len();
            let done = self.save.lessons[bench as usize] as usize;
            self.start_lesson(if done < n { done } else { 0 });
        } else {
            self.new_lock(seed);
        }
    }

    fn start_lesson(&mut self, step: usize) {
        self.lesson = step;
        self.see = !tutorial::lessons(self.bench)[step].blind;
        self.put_on_bench(tutorial::setup(self.bench, step));
    }

    fn difficulty(&self) -> Difficulty {
        if self.mode == Mode::Challenge {
            let i = self.challenge_index;
            let level = [Level::Easy, Level::Medium, Level::Hard][match i {
                0..=2 => 0,
                3..=5 => 1,
                _ => 2,
            }];
            Difficulty { level, tightness: i as f32 / (CHALLENGE_LOCKS - 1) as f32 }
        } else {
            Difficulty::of(self.level)
        }
    }

    fn new_lock(&mut self, seed: u64) {
        if self.mode == Mode::Challenge {
            self.see = false; // every lock starts closed; peeking costs a hint
        }
        self.put_on_bench(Session::new(self.bench, seed, self.difficulty()));
    }

    fn put_on_bench(&mut self, session: Session) {
        self.session = session;
        self.view = View::new(&self.session);
        self.zoom = false;
        self.zoom_seen = false;
        self.peeked = false;
        self.grab = Grab::Nothing;
        self.held = 0.0;
        self.hint = None;
        self.caption = ("", 9.0);
        self.last_creak = 0;
        self.finished = None;
        self.result = None;
        self.new_best = false;
    }

    fn back_to_menu(&mut self) {
        self.screen = Screen::Menu;
        self.zoom = false;
        self.save.store();
    }

    // ------------------------------------------------------- every frame ---

    pub fn frame(&mut self, dt: f32) {
        let ui = Ui::new();
        self.audio.volume = if self.save.muted { 0.0 } else { self.save.volume as f32 / 10.0 };
        if is_key_pressed(KeyCode::M) {
            self.save.muted = !self.save.muted;
            self.save.store();
        }
        let help_was_open = self.help;
        if is_key_pressed(KeyCode::F1) || (self.help && (is_key_pressed(KeyCode::Escape) || ui.pressed)) {
            self.help = !self.help;
        }
        ui.paper();
        // While help is open the screen behind it is only a picture.
        let live = !self.help && !help_was_open;
        let quiet = Ui { pressed: false, down: false, scroll: 0.0, ..Ui::new() };
        let page = if live { &ui } else { &quiet };
        let mut scraping = 0.0;
        match self.screen {
            Screen::Menu => self.menu(page, live),
            Screen::Play => scraping = self.play(page, live, dt),
            Screen::Summary => self.summary(page, live),
            Screen::RealLocks => self.real_locks(page, live),
            Screen::Doors => match self.doors.frame(page, live, self.save.best_doors) {
                doors::Outcome::Stay => {}
                doors::Outcome::Leave => self.back_to_menu(),
                doors::Outcome::Finished => {
                    self.save.best_doors = self.save.best_doors.max(self.doors.found);
                    self.save.store();
                }
            },
        }
        self.audio.scrape(scraping);
        if self.help {
            self.draw_help(&ui);
        }
    }

    // -------------------------------------------------------------- menu ---

    fn menu(&mut self, ui: &Ui, live: bool) {
        let cx = ui.w / 2.0;
        ui.center("LOCKSMITH PARADOXIA", cx, 66.0, 52.0, INK);
        ui.center("Learn how locks work, by feel", cx, 94.0, 22.0, DIM);

        if live {
            let step = |all: usize, now: usize, back: KeyCode, on: KeyCode| {
                (now + all + is_key_pressed(on) as usize - is_key_pressed(back) as usize) % all
            };
            self.bench = Bench::ALL[step(Bench::COUNT, self.bench as usize, KeyCode::Left, KeyCode::Right)];
            self.mode = Mode::ALL[step(4, self.mode as usize, KeyCode::Up, KeyCode::Down)];
            for (k, l) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3].into_iter().zip(Level::ALL) {
                if is_key_pressed(k) {
                    self.level = l;
                }
            }
        }

        // Two rows of four.
        let wide = (ui.w - 80.0).min(1080.0);
        let card = (wide - 36.0) / 4.0;
        let x0 = cx - wide / 2.0;
        for b in Bench::ALL {
            let i = b as usize;
            let r = Rect::new(x0 + (i % 4) as f32 * (card + 12.0), 108.0 + (i / 4) as f32 * 122.0, card, 114.0);
            if ui.button(r, "", self.bench == b) {
                self.bench = b;
            }
            let c = vec2(r.x + r.w / 2.0, r.y + 33.0);
            bench_picture(ui, b, c);
            ui.center(b.name(), c.x, r.y + 78.0, 21.0, INK);
            let n = tutorial::lessons(b).len();
            ui.center(&format!("Lessons {}/{n}", (self.save.lessons[i] as usize).min(n)), c.x, r.y + 93.0, 14.0, DIM);
            ui.center(&format!("Best {} / blind {}", self.save.best_challenge[i], self.save.best_blind[i]), c.x, r.y + 107.0, 14.0, DIM);
        }

        let w = card;
        for m in Mode::ALL {
            let r = Rect::new(x0 + m as usize as f32 * (w + 12.0), 362.0, w, 36.0);
            if ui.button(r, m.name(), self.mode == m) {
                self.mode = m;
            }
        }
        ui.center(self.mode.about(), cx, 420.0, 18.0, INK);

        if self.mode.picks_level() {
            for l in Level::ALL {
                let r = Rect::new(cx - 188.0 + l as usize as f32 * 128.0, 432.0, 120.0, 30.0);
                if ui.button(r, &format!("{} {}", l as usize + 1, l.name()), self.level == l) {
                    self.level = l;
                }
            }
        }
        let go = ui.button(Rect::new(cx - 110.0, 474.0, 220.0, 44.0), "Start (Enter)", false);
        if go || (live && is_key_pressed(KeyCode::Enter)) {
            self.start(self.bench, self.mode, self.level, fresh_seed());
            return;
        }

        let y = 534.0;
        if ui.button(Rect::new(x0, y, 34.0, 32.0), "-", false) {
            self.save.volume = self.save.volume.saturating_sub(1);
            self.save.store();
            self.audio.play(Sfx::Tup, 1.0);
        }
        if ui.button(Rect::new(x0 + 40.0, y, 34.0, 32.0), "+", false) {
            self.save.volume = (self.save.volume + 1).min(10);
            self.save.store();
            self.audio.play(Sfx::Tup, 1.0);
        }
        let sound = if self.save.muted { "Muted".into() } else { format!("Volume {}", self.save.volume) };
        if ui.button(Rect::new(x0 + 80.0, y, 120.0, 32.0), &sound, self.save.muted) {
            self.save.muted = !self.save.muted;
            self.save.store();
        }
        let right = x0 + wide;
        if ui.button(Rect::new(right - 90.0, y, 90.0, 32.0), "Quit", false) {
            self.save.store();
            self.quit = true;
        }
        if ui.button(Rect::new(right - 206.0, y, 106.0, 32.0), "Help (F1)", false) {
            self.help = true;
        }
        if ui.button(Rect::new(right - 336.0, y, 120.0, 32.0), "Real locks", false) {
            self.screen = Screen::RealLocks;
        }
        if ui.button(Rect::new(right - 486.0, y, 140.0, 32.0), "How doors fail", false) {
            self.doors = doors::Round::default();
            self.screen = Screen::Doors;
        }
        ui.center(&format!("Locks opened: {}   No-hint streak: {}", self.save.opened, self.save.streak), cx, 584.0, 16.0, DIM);
    }

    // -------------------------------------------------------------- play ---

    /// Returns how loudly something is scraping.
    fn play(&mut self, ui: &Ui, live: bool, dt: f32) -> f32 {
        let working = live && self.finished.is_none();
        if working {
            self.keys(dt);
            self.mouse(ui);
        }
        let before = self.session.shown[self.session.selected];
        if live {
            self.session.update(dt);
        }
        self.feel();
        self.view.update(&self.session, dt);
        self.caption.1 += dt;
        self.check_finished();

        self.draw_play(ui, live);
        if live {
            self.play_buttons(ui);
        }

        // Scraping needs both drag and movement.
        let p = self.session.selected;
        let moved = (self.session.shown[p.min(self.session.shown.len() - 1)] - before).abs() > 1e-4;
        let drag = self.session.lock.feedback().drag[p];
        if moved && live { drag } else { 0.0 }
    }

    fn keys(&mut self, dt: f32) {
        let k = is_key_down;
        let pull = self.session.lock.pull();
        if k(KeyCode::W) != k(KeyCode::S) {
            let d = if k(KeyCode::W) { 1.0 } else { -1.0 };
            self.session.set_pull((pull + d * PULL_KEY_SPEED * dt).clamp(0.0, 100.0));
        }
        if is_key_pressed(KeyCode::Space) {
            self.session.set_pull(0.0);
        }

        let dial = self.bench.is_dial();
        if !dial {
            let n = self.session.lock.parts();
            let step = is_key_pressed(KeyCode::Right) as usize + n - is_key_pressed(KeyCode::Left) as usize;
            if step != n {
                self.session.select((self.session.selected + step) % n);
            }
        }
        // On the dial Left and Right mean what they say.
        let (more, less) = if dial { (KeyCode::Left, KeyCode::Right) } else { (KeyCode::Up, KeyCode::Down) };
        let dir = k(more) as i32 - k(less) as i32;
        if is_key_pressed(more) || is_key_pressed(less) {
            self.session.tap(if is_key_pressed(more) { 1 } else { -1 });
            self.held = 0.0;
            self.held_steps = 0.0;
            self.held_stopped = false;
        } else if dir != 0 && !self.held_stopped {
            self.held += dt;
            if self.held > KEY_DELAY {
                self.held_steps += dt * KEY_SPEED[self.bench as usize];
                while self.held_steps >= 1.0 {
                    self.held_steps -= 1.0;
                    self.session.tap(dir);
                }
            }
        }

        if is_key_pressed(KeyCode::X) {
            self.toggle_see();
        }
        if is_key_pressed(KeyCode::Z) {
            self.toggle_zoom();
        }
        if is_key_pressed(KeyCode::H) {
            self.give_hint();
        }
        if is_key_pressed(KeyCode::U) && self.can_undo() {
            self.session.undo();
        }
    }

    fn mouse(&mut self, ui: &Ui) {
        let area = render::lock_area(ui);
        let m = ui.mouse;
        let parts = self.session.lock.parts();
        let on_pull = render::gauge_bar(ui).contains(m) || render::shackle_grip(area, self.bench).contains(m);
        let (dial, dial_r) = render::dial_spot(area, self.bench, self.see);
        // The zoom hides the parts, so there is nothing to grab there.
        let part = match self.bench {
            _ if self.zoom => None,
            Bench::Wheel | Bench::Disc => render::wheel_at(area, parts, m),
            Bench::Dial | Bench::Safe => (m.distance(dial) < dial_r * 1.15).then_some(0),
            _ => render::pin_at(area, parts, m).filter(|_| self.see),
        };

        if ui.pressed {
            self.last_mouse = m;
            self.grab = Grab::Nothing;
            if on_pull {
                self.grab = Grab::Pull;
            } else if let Some(p) = part {
                self.session.select(p);
                self.grab = match self.bench {
                    Bench::Wheel | Bench::Disc => Grab::Wheel,
                    b if b.is_dial() => Grab::Dial,
                    _ => Grab::Pin,
                };
            }
        }
        if ui.down && self.grab != Grab::Nothing {
            let d = m - self.last_mouse;
            match self.grab {
                Grab::Pull => {
                    let h = render::gauge_bar(ui).h;
                    let pull = self.session.lock.pull() - d.y / h * 100.0;
                    self.session.set_pull(pull.clamp(0.0, 100.0));
                }
                Grab::Wheel => self.session.push(-d.y / 26.0),
                Grab::Pin => self.session.push(-d.y / render::pin_unit(area, self.bench)),
                Grab::Dial => {
                    let (a, b) = (self.last_mouse - dial, m - dial);
                    // Near the middle a tiny move would be a huge turn.
                    if a.length() > 12.0 && b.length() > 12.0 {
                        let turn = a.angle_between(b) / std::f32::consts::TAU;
                        let marks = if self.bench == Bench::Safe { SAFE_MARKS } else { DIAL_MARKS };
                        self.session.push(-turn * marks as f32);
                    }
                }
                Grab::Nothing => {}
            }
            self.last_mouse = m;
        } else if self.grab != Grab::Nothing {
            self.grab = Grab::Nothing;
            self.session.rest();
        }

        if ui.scroll != 0.0 {
            if on_pull {
                self.session.set_pull((self.session.lock.pull() + ui.scroll * 4.0).clamp(0.0, 100.0));
            } else if let Some(p) = part {
                self.session.select(p);
                self.session.tap(ui.scroll as i32);
            }
        }
    }

    /// Turns what just happened into sound, a caption and a ring on the part.
    fn feel(&mut self) {
        for e in std::mem::take(&mut self.session.events) {
            self.audio.event(e);
            let words = match e {
                Event::Tick { .. } => "tick",
                Event::Click { depth, .. } if depth < 0.6 => "TAP - a shallow click",
                Event::Click { .. } => "TUP - a deep click",
                Event::Drop { .. } => "SLIP - it dropped back",
                Event::Overset { .. } => "THUD - too far, it is stuck",
                Event::Relock => "CLACK - one step round, and locked again",
                Event::Jam => "GROAN - jammed",
                Event::Open => "CLUNK - open!",
            };
            // An overset pin also slips; the thud is the part worth reading.
            if matches!(e, Event::Drop { .. }) && self.caption.0.starts_with("THUD") && self.caption.1 == 0.0 {
                continue;
            }
            // Ticks come in crowds; don't let one wipe out real news.
            if words != "tick" || self.caption.1 > 0.9 || self.caption.0 == "tick" {
                self.caption = (words, 0.0);
            }
            if matches!(e, Event::Click { .. } | Event::Overset { .. } | Event::Relock | Event::Open) {
                self.held_stopped = true;
            }
            if let Event::Click { part, .. } = e {
                let l = self.session.lock.load();
                let inner = match l.in_false {
                    Some((p, _)) => p,
                    None if self.bench.is_dial() => l.seated.saturating_sub(1),
                    None => part,
                };
                self.view.clicked(inner);
            }
            if e == Event::Open {
                self.lock_opened();
            }
        }
        // The creak: one short sound each time the pull passes a mark.
        let marks = [PULL_MIN, 25.0, 40.0, 55.0, 68.0, PULL_JAM];
        let now = marks.iter().filter(|m| self.session.lock.pull() >= **m).count() as i32;
        if now > self.last_creak {
            self.audio.play(Sfx::Creak((now - 1) as u8), 0.8);
        }
        self.last_creak = now;
    }

    fn lock_opened(&mut self) {
        self.finished = Some(0.0);
        self.zoom = false;
        if self.mode == Mode::Learn {
            return;
        }
        self.save.opened += 1;
        let i = self.bench as usize;
        if self.mode != Mode::Practice {
            let st = &self.session.stats;
            let blind = self.mode == Mode::Blind;
            let r = score::score(self.bench, self.session.difficulty.level, st, blind, self.save.streak);
            self.save.streak = if st.hints == 0 { self.save.streak + 1 } else { 0 };
            self.challenge_total += r.total;
            let points = r.total as u32;
            if blind && points > self.save.best_blind[i] {
                self.save.best_blind[i] = points;
                self.new_best = true;
            }
            self.result = Some(r);
        }
        self.save.store();
    }

    fn check_finished(&mut self) {
        if self.mode == Mode::Learn && self.finished.is_none() && tutorial::done(self.bench, self.lesson, &self.session, self.zoom_seen) {
            self.finished = Some(0.0);
        }
        let Some(t) = &mut self.finished else { return };
        let first = *t == 0.0;
        *t += get_frame_time().min(0.05);
        if first && self.mode == Mode::Learn {
            self.audio.play(Sfx::Good, 0.8);
            let done = &mut self.save.lessons[self.bench as usize];
            *done = (*done).max(self.lesson as u32 + 1);
            self.save.store();
        }
    }

    fn can_undo(&self) -> bool {
        matches!(self.mode, Mode::Learn | Mode::Practice)
    }
    fn can_see(&self) -> bool {
        self.mode != Mode::Blind && !(self.mode == Mode::Learn && tutorial::lessons(self.bench)[self.lesson].blind)
    }

    fn toggle_see(&mut self) {
        if !self.can_see() {
            return;
        }
        self.see = !self.see;
        self.pay_for_peek();
    }

    /// The safe doesn't bind, so there is no first part to zoom in on.
    fn can_zoom(&self) -> bool {
        self.can_see() && self.bench != Bench::Safe
    }

    fn toggle_zoom(&mut self) {
        if !self.can_zoom() {
            return;
        }
        self.zoom = !self.zoom;
        self.zoom_seen |= self.zoom;
        self.pay_for_peek();
    }

    fn pay_for_peek(&mut self) {
        if self.mode == Mode::Challenge && (self.see || self.zoom) && !self.peeked {
            self.peeked = true;
            self.session.stats.hints += 1;
        }
    }

    fn give_hint(&mut self) {
        let hint = self.session.lock.hint();
        // Asking twice about the same thing is free.
        if self.hint.as_ref() != Some(&hint) {
            self.session.stats.hints += 1;
            self.hint = Some(hint);
        }
    }

    fn draw_play(&mut self, ui: &Ui, live: bool) {
        let see = self.see || (self.finished.is_some() && self.session.lock.is_open() && self.mode != Mode::Learn);
        render::draw_lock(ui, &self.session, &self.view, see, self.zoom, self.can_see());
        render::draw_gauge(ui, &self.session, !self.can_see());

        // Title.
        let what = match self.mode {
            Mode::Learn => format!("Lesson {} of {}", self.lesson + 1, tutorial::lessons(self.bench).len()),
            Mode::Challenge => format!("Lock {} of {CHALLENGE_LOCKS}, {} points", self.challenge_index + 1, self.challenge_total),
            _ => format!("{}, {}", self.mode.name(), self.session.difficulty.level.name()),
        };
        ui.text(self.bench.name(), 24.0, 28.0, 26.0, INK);
        ui.text(&what, 24.0, 47.0, 17.0, DIM);

        // The side panel: what you did so far.
        let g = render::gauge_bar(ui);
        let y = if self.can_see() { g.y + g.h + 48.0 } else { g.y + 110.0 };
        ui.text(&format!("moves {}", self.session.stats.moves), g.x, y, 17.0, DIM);
        ui.text(&format!("hints {}", self.session.stats.hints), g.x, y + 18.0, 17.0, DIM);
        ui.text(&format!("lock #{}", self.session.seed), g.x, y + 36.0, 17.0, DIM);

        // The strip at the bottom.
        let r = Rect::new(24.0, ui.h - 106.0, ui.w - 48.0, 88.0);
        ui.fill(r, PAPER_DARK);
        ui.frame(r, 1.0, DIM);
        if self.caption.1 < 1.6 && !self.caption.0.is_empty() {
            let a = (1.6 - self.caption.1).min(1.0);
            let w = ui.width(self.caption.0, 20.0);
            let area = render::lock_area(ui);
            let tag = Rect::new(area.x + (area.w - w) / 2.0 - 10.0, r.y - 14.0, w + 20.0, 28.0);
            ui.fill(tag, fade(FAINT, a));
            ui.frame(tag, 1.2, fade(INK, a));
            ui.text(self.caption.0, tag.x + 10.0, tag.y + 20.0, 20.0, fade(INK, a));
        }
        let (tx, tw) = (r.x + 16.0, r.w - 32.0);
        if self.mode == Mode::Learn {
            let l = &tutorial::lessons(self.bench)[self.lesson];
            ui.text(l.title, tx, r.y + 24.0, 22.0, SEATED);
            ui.wrap(self.hint.as_deref().unwrap_or(l.text), tx, r.y + 46.0, tw - 210.0, 19.0, INK);
        } else if let Some(h) = &self.hint {
            ui.text("Hint", tx, r.y + 26.0, 20.0, LOAD);
            ui.wrap(h, tx, r.y + 50.0, tw, 20.0, INK);
        } else {
            let (a, b) = match self.bench {
                Bench::Wheel => ("Left/Right pick a wheel   Up/Down turn it   W/S pull   Space let go", "Or drag a wheel, and drag the shackle up."),
                Bench::Dial => ("Left/Right turn the dial   W/S pull   Space let go", "Or drag the dial round, and drag the shackle up."),
                Bench::Pin | Bench::Tube => ("Left/Right pick a pin   Up/Down lift it   W/S wrench   Space let go", "Or drag a pin up, and drag the gauge."),
                Bench::Wafer => ("Left/Right pick a wafer   Up/Down move it   W/S wrench   Space let go", "Some go up and some go down. You can drag them too."),
                Bench::Lever => ("Left/Right pick a lever   Up/Down lift it   W/S pressure   Space let go", "Or drag a lever up, and drag the gauge."),
                Bench::Disc => ("Left/Right pick a disc   Up/Down turn it   W/S pull   Space let go", "Discs stay where you leave them. You can drag them too."),
                Bench::Safe => ("Left/Right turn the dial   W/S rest the lever   Space let go", "Rest the lever while you turn, and look for peaks on the graph."),
            };
            ui.text(a, tx, r.y + 32.0, 19.0, INK);
            ui.text(b, tx, r.y + 58.0, 18.0, DIM);
        }
        self.draw_finish(ui, live);
    }

    fn play_buttons(&mut self, ui: &Ui) {
        let over = self.finished.is_some();
        let mut x = ui.w - 24.0;
        let mut button = |label: &str, w: f32, on: bool| {
            x -= w;
            let hit = ui.button(Rect::new(x, 12.0, w, 30.0), label, on);
            x -= 8.0;
            hit
        };
        let menu = button("Menu Esc", 92.0, false);
        let new = matches!(self.mode, Mode::Practice | Mode::Blind) && button("New R", 70.0, false);
        let undo = self.can_undo() && button("Undo U", 76.0, false);
        let hint = button("Hint H", 72.0, false);
        let zoom = self.can_zoom() && button("Zoom Z", 76.0, self.zoom);
        let see = self.can_see() && button("Inside X", 86.0, self.see);

        if menu || is_key_pressed(KeyCode::Escape) {
            self.back_to_menu();
            return;
        }
        if new || (is_key_pressed(KeyCode::R) && matches!(self.mode, Mode::Practice | Mode::Blind)) {
            self.new_lock(fresh_seed());
            return;
        }
        if over {
            return;
        }
        if undo {
            self.session.undo();
        }
        if hint {
            self.give_hint();
        }
        if zoom {
            self.toggle_zoom();
        }
        if see {
            self.toggle_see();
        }
        if self.mode == Mode::Learn {
            let y = ui.h - 62.0;
            if self.lesson > 0 && ui.button(Rect::new(ui.w - 222.0, y, 86.0, 32.0), "Back", false) {
                self.start_lesson(self.lesson - 1);
            } else if ui.button(Rect::new(ui.w - 128.0, y, 86.0, 32.0), "Skip", false) {
                self.next_lesson();
            }
        }
    }

    fn next_lesson(&mut self) {
        if self.lesson + 1 < tutorial::lessons(self.bench).len() {
            self.start_lesson(self.lesson + 1);
        } else {
            // Straight to an easy lock to try it out.
            self.mode = Mode::Practice;
            self.level = Level::Easy;
            self.see = true;
            self.new_lock(fresh_seed());
        }
    }

    /// Everything that appears once a lock is open or a lesson is done.
    fn draw_finish(&mut self, ui: &Ui, live: bool) {
        let Some(t) = self.finished else { return };
        let enter = live && is_key_pressed(KeyCode::Enter);
        if self.mode == Mode::Learn {
            if t < 0.5 {
                return;
            }
            let last = self.lesson + 1 == tutorial::lessons(self.bench).len();
            let r = Rect::new(ui.w / 2.0 - 190.0, ui.h / 2.0 - 70.0, 380.0, 120.0);
            ui.fill(r, PAPER_DARK);
            ui.frame(r, 2.0, SEATED);
            ui.center(if last { "All lessons done" } else { "Got it" }, ui.w / 2.0, r.y + 42.0, 30.0, SEATED);
            let label = if last { "Try a real one (Enter)" } else { "Next (Enter)" };
            if ui.button(Rect::new(ui.w / 2.0 - 120.0, r.y + 64.0, 240.0, 38.0), label, false) || enter {
                self.next_lesson();
            }
            return;
        }
        // Let the shackle pop first.
        if t < 1.1 {
            return;
        }
        let r = Rect::new(ui.w / 2.0 - 270.0, 64.0, 540.0, 452.0);
        ui.fill(r, fade(PAPER_DARK, 0.97));
        ui.frame(r, 2.0, SEATED);
        let (x, w) = (r.x + 28.0, r.w - 56.0);
        ui.center("OPEN", ui.w / 2.0, r.y + 42.0, 36.0, SEATED);
        let mut y = r.y + 74.0;
        let right = |s: &str, y: f32, size: f32, c: Color| ui.text(s, x + w - ui.width(s, size), y, size, c);
        if let Some(score) = &self.result {
            for (what, points) in &score.lines {
                ui.text(what, x, y, 19.0, INK);
                right(&format!("{points:+}"), y, 19.0, if *points < 0 { WARN } else { INK });
                y += 22.0;
            }
            ui.line(vec2(x, y - 12.0), vec2(x + w, y - 12.0), 1.0, DIM);
            ui.text(if self.new_best { "Total - a new best!" } else { "Total" }, x, y + 10.0, 24.0, SEATED);
            right(&score.total.to_string(), y + 10.0, 24.0, SEATED);
            y += 36.0;
        } else {
            ui.text(&format!("{} moves in {:.0} seconds. Practice isn't scored.", self.session.stats.moves, self.session.stats.seconds), x, y, 19.0, INK);
            y += 34.0;
        }

        // The binding order, played back one part at a time.
        let order = if self.bench == Bench::Safe { "You set the wheels in this order:" } else if self.bench == Bench::Tube { "On the last step, the load went in this order:" } else { "The load went through the lock in this order:" };
        ui.text(order, x, y, 18.0, DIM);
        y += 12.0;
        let names = render::order_names(&self.session.lock);
        let n = names.len();
        let gap = 18.0;
        let bw = (w - gap * (n as f32 - 1.0)) / n as f32;
        let at = ((t - 1.1) / 0.7) as usize % (n + 2);
        for (i, name) in names.iter().enumerate() {
            let b = Rect::new(x + i as f32 * (bw + gap), y, bw, 40.0);
            let on = i == at;
            ui.fill(b, if on { LOAD } else if i < at { FAINT } else { PAPER });
            ui.frame(b, if on { 2.4 } else { 1.0 }, INK);
            ui.center(name, b.x + b.w / 2.0, b.y + 26.0, 18.0, if on { PAPER_DARK } else { INK });
            if i + 1 < n {
                ui.arrow(vec2(b.x + b.w + 2.0, b.y + 20.0), vec2(b.x + b.w + gap - 2.0, b.y + 20.0), 2.5, INK);
            }
        }
        y += 68.0;
        ui.text("Tip", x, y, 18.0, LOAD);
        ui.wrap(score::tip(self.bench, self.session.difficulty.level, &self.session.stats), x, y + 21.0, w, 18.0, INK);

        let by = r.y + r.h - 56.0;
        let last = self.mode == Mode::Challenge && self.challenge_index + 1 == CHALLENGE_LOCKS;
        let label = if last { "Finish (Enter)" } else { "Next lock (Enter)" };
        if ui.button(Rect::new(x, by, 230.0, 38.0), label, false) || enter {
            if last {
                self.end_challenge();
            } else {
                self.challenge_index += 1;
                self.new_lock(fresh_seed());
            }
        } else if self.mode == Mode::Practice && ui.button(Rect::new(x + w - 230.0, by, 230.0, 38.0), "Same lock again", false) {
            self.new_lock(self.session.seed);
        }
    }

    fn end_challenge(&mut self) {
        let best = &mut self.save.best_challenge[self.bench as usize];
        self.new_best = self.challenge_total as u32 > *best;
        *best = (*best).max(self.challenge_total as u32);
        self.save.store();
        self.screen = Screen::Summary;
    }

    // ------------------------------------------------------- other pages ---

    fn summary(&mut self, ui: &Ui, live: bool) {
        let c = ui.w / 2.0;
        ui.center("Challenge complete", c, 150.0, 44.0, INK);
        ui.center(self.bench.name(), c, 186.0, 24.0, DIM);
        ui.center(&format!("{} points", self.challenge_total), c, 270.0, 56.0, SEATED);
        let best = self.save.best_challenge[self.bench as usize];
        let line = if self.new_best { "That is your best so far.".into() } else { format!("Your best is {best}.") };
        ui.center(&line, c, 316.0, 24.0, INK);
        let back = ui.button(Rect::new(c - 120.0, 380.0, 240.0, 44.0), "Menu (Enter)", false);
        if back || (live && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape))) {
            self.back_to_menu();
        }
    }

    fn real_locks(&mut self, ui: &Ui, live: bool) {
        let w = (ui.w - 120.0).min(860.0);
        let x = (ui.w - w) / 2.0;
        ui.text("Real locks", x, 74.0, 42.0, INK);
        let mut y = 116.0;
        for (head, text) in [
            ("This is a model.", "It is simplified so you can see one idea at a time. Real parts are rougher, and more than one can drag at once."),
            ("Real feedback is fainter.", "You feel it in your fingertips, not as a clear lag or click. Expect to need a lot of practice."),
            ("Some locks give you nothing.", "Better ones add features that hide or fake these clues. If yours stays quiet, that is normal and says nothing about you."),
            ("The dials are the most simplified.", "The slack is exactly one turn here, and the graph is clean. On a real safe this is specialist work that can take hours or days."),
            ("Only practise on spare locks you own.", "Never on a lock that is in use, because this can damage it, and never on someone else's without their clear permission."),
            ("Rules differ from place to place.", "Check your local law on owning lock tools, and on licences if you ever do this for a living."),
        ] {
            ui.text(head, x, y, 23.0, SEATED);
            y = ui.wrap(text, x, y + 23.0, w, 19.0, INK) + 14.0;
        }
        let back = ui.button(Rect::new(x, ui.h - 62.0, 180.0, 38.0), "Back (Esc)", false);
        if back || (live && is_key_pressed(KeyCode::Escape)) {
            self.screen = Screen::Menu;
        }
    }

    fn draw_help(&self, ui: &Ui) {
        ui.fill(Rect::new(0.0, 0.0, ui.w, ui.h), fade(PAPER_DARK, 0.96));
        let x = (ui.w - 760.0) / 2.0;
        ui.text("Help", x, 66.0, 40.0, INK);
        let mut y = 104.0;
        for (key, what) in [
            ("Left / Right", "pick a part; on the dials, turn it that way"),
            ("Up / Down", "turn it, or lift and lower it"),
            ("W / S", "pull harder or softer (on pins: the wrench)"),
            ("Space", "let go of the shackle or wrench"),
            ("1 / 2 / 3", "choose a level in the menu, or an answer at a door"),
            ("X", "look inside, or close the lock again"),
            ("Z", "tolerance zoom: why one part binds first"),
            ("H", "hint"),
            ("U", "undo a move (Learn and Practice)"),
            ("R", "new lock (Practice and Blind)"),
            ("M", "sound on or off"),
            ("Esc", "menu"),
            ("Mouse", "drag or scroll a wheel, pin or the dial; drag the shackle or gauge"),
        ] {
            ui.text(key, x, y, 20.0, LOAD);
            ui.text(what, x + 150.0, y, 20.0, INK);
            y += 25.0;
        }
        y += 8.0;
        ui.wrap("How to open one: pull lightly, find the part that drags, move it until it clicks, then find the next. If the same part still drags after a click, that was a false gate.", x, y, 760.0, 20.0, SEATED);
        ui.text("F1, Esc or a click closes this.", x, ui.h - 24.0, 18.0, DIM);
    }
}

fn bench_picture(ui: &Ui, b: Bench, c: Vec2) {
    let plate = |x: f32, y: f32, w: f32, h: f32| {
        let r = Rect::new(c.x + x, c.y + y, w, h);
        ui.fill(r, PAPER_LIGHT);
        ui.frame(r, 1.4, INK);
    };
    match b {
        Bench::Wheel => {
            for k in 0..4 {
                let x = -46.0 + k as f32 * 24.0;
                plate(x, -20.0, 20.0, 40.0);
                ui.center(["2", "7", "0", "4"][k], c.x + x + 10.0, c.y + 7.0, 22.0, INK);
            }
        }
        Bench::Dial | Bench::Safe => {
            ui.disc(c, 26.0, PAPER_LIGHT);
            ui.ring(c, 26.0, 1.6, INK);
            let ticks = if b == Bench::Safe { 40 } else { 20 };
            for k in 0..ticks {
                let d = Vec2::from_angle(k as f32 / ticks as f32 * std::f32::consts::TAU);
                ui.line(c + d * 25.0, c + d * if k % 5 == 0 { 17.0 } else { 21.0 }, 1.2, INK);
            }
            if b == Bench::Safe {
                // A safe's three-armed handle.
                for k in 0..3 {
                    let d = Vec2::from_angle(k as f32 / 3.0 * std::f32::consts::TAU - 0.5);
                    ui.line(c, c + d * 14.0, 3.0, INK);
                }
            } else {
                ui.ring(c, 12.0, 1.4, INK);
            }
        }
        Bench::Pin => {
            for k in 0..5usize {
                let up = [4.0, -6.0, 0.0, 7.0, -3.0][k];
                plate(-52.0 + k as f32 * 22.0, -22.0 + up, 13.0, 22.0);
                plate(-52.0 + k as f32 * 22.0, up, 13.0, 23.0 - up);
            }
            ui.dashed(c - vec2(62.0, 0.0), c + vec2(62.0, 0.0), SEATED);
        }
        Bench::Wafer => {
            for k in 0..5usize {
                plate(-52.0 + k as f32 * 22.0, -15.0 + [6.0, -6.0, 0.0, 5.0, -7.0][k], 13.0, 30.0);
            }
            for y in [-15.0, 15.0] {
                ui.dashed(c + vec2(-62.0, y), c + vec2(62.0, y), SEATED);
            }
        }
        Bench::Lever => {
            for k in 0..4usize {
                let (x, y) = (-50.0 + k as f32 * 28.0, [0.0, -6.0, 4.0, -3.0][k]);
                plate(x, -18.0 + y, 19.0, 36.0);
                ui.fill(Rect::new(c.x + x - 1.0, c.y - 4.0, 11.0, 7.0), INK);
            }
        }
        Bench::Disc => {
            for k in 0..5usize {
                let p = c + vec2(-56.0 + k as f32 * 28.0, 0.0);
                ui.disc(p, 12.5, PAPER_LIGHT);
                ui.ring(p, 12.5, 1.4, INK);
                let d = Vec2::from_angle([1.6, 0.4, 2.6, 1.6, 3.4][k]);
                ui.line(p + d * 6.0, p + d * 13.0, 4.0, INK);
            }
        }
        Bench::Tube => {
            ui.ring(c, 26.0, 1.6, INK);
            ui.ring(c, 9.0, 1.6, INK);
            for k in 0..7 {
                let p = c + Vec2::from_angle(k as f32 / 7.0 * std::f32::consts::TAU - 1.57) * 17.5;
                ui.disc(p, 4.0, INK);
            }
        }
    }
}
