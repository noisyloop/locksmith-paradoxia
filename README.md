# Locksmith Paradoxia

A workshop trainer that shows how locks work and lets you open them by feel. No story, just
eight benches:

| Bench | What it teaches |
|---|---|
| **Four Wheel** | No two parts are exactly the same size, so one binds first. Find it, seat it, find the next. |
| **Round Dial** | One dial sets three hidden discs. That is why you turn right, left, right. |
| **Pin Tumbler** | The same binding idea with a tension wrench, springs, and pins you can push too far. Harder ones have spool, mushroom and serrated pins. |
| **Wafer** | One-piece plates. Some must go up and some down, until all are flush. |
| **Lever** | The bolt moves only when every lever's slot lines up with it. |
| **Disc Detainer** | Discs that turn, have no springs, and are full of false gates. |
| **Tubular** | Pins in a ring. It locks again after each step, so you pick it more than once. |
| **Safe Dial** | No clicks at all. You take readings, draw a graph and work out whose peak is whose. |

There is also **How doors fail**, a short round of seven doors where the lock isn't the problem.
Spot the weak point and learn the fix.

![A wheel caught in a false gate](docs/wheel_seat.png)
![The dial with two of its three discs set](docs/dial_two.png)
![A mushroom pin in a false set](docs/pin_false.png)
![The safe dial and its graph](docs/safe.png)

## Play (nothing to install)

Download
[locksmith-paradoxia-0.2.0-linux-x64.zip](download/locksmith-paradoxia-0.2.0-linux-x64.zip),
unpack it and open `locksmith-paradoxia`. Some file managers won't start a program on a
double-click; then run `./locksmith-paradoxia` in a terminal once. The game adds itself to your
applications menu when it starts, so after that you can open it from there.
(`LOCKSMITH_NO_SHORTCUT=1` turns that off.)

It is made for Arch and CachyOS with X11, or Wayland through `xorg-xwayland`. It needs
`alsa-lib`, `libx11`, `libxi`, `libxkbcommon` and `libglvnd`, which a desktop normally has.

To remove it, delete the program, `~/.local/share/locksmith-paradoxia`,
`~/.local/share/applications/locksmith-paradoxia.desktop` and
`~/.local/share/icons/hicolor/scalable/apps/locksmith-paradoxia.svg`.

## Controls

| Key | |
|---|---|
| Left / Right | pick a wheel, pin, wafer, lever or disc; on the dials, turn it that way |
| Up / Down | turn it, or lift and lower it |
| 1 / 2 / 3 | choose a level in the menu, or an answer at a door |
| W / S | pull harder or softer (on pins: the wrench) |
| Space | let go |
| X / Z | look inside / tolerance zoom |
| H / U / R | hint / undo / new lock |
| M / F1 / Esc | sound / help / menu |

With the mouse: drag or scroll a wheel, a pin or the dial, and drag the shackle or the gauge.

## Modes

- **Learn**: short lessons that move on when you do the thing yourself.
- **Practice**: any level, every aid, undo, no score.
- **Challenge**: ten locks that get harder. Looking inside costs a hint.
- **Blind**: no picture and no gauge, for double points.

Points: 100 / 200 / 350 for easy / medium / hard, minus 2 for each move over par, 25 per hint and
10 per jam or overset pin, but never below 10. Blind doubles it. Each lock in a row without a
hint adds 10%, up to 50%.

## Build it

```
cargo run --release     # play
cargo test              # check the locks
cargo clippy --all-targets -- -D warnings
```

You need Rust (`sudo pacman -S rust`) and `alsa-lib`. The only dependency is
[macroquad](https://crates.io/crates/macroquad).

## How the simulation works

1. Every lock is made from a **seed**, so the same seed always gives the same lock.
2. Each part gets a random size. Sorting by size gives the **binding order**.
3. When you pull, the first part in that order that isn't seated carries the load. Only that one
   drags. Pull harder than the sweet spot and the next one drags too, so the clues blur.
4. When the binding part reaches its **true gate** it seats, the shackle rises a step and the load
   moves on. A **false gate** also clicks, but the same part goes on binding. On hard locks both
   clicks feel nearly the same, so the real clue is whether a *different* part starts to drag.
5. `feedback.rs` holds everything a hand could feel. The sounds, Blind mode and the test solver
   use only that. The solver opens 1,000 random locks per bench and level, which shows the clues
   are always enough.
6. The **safe** works differently. Nothing binds, so there is no drag to follow. The only clue is
   how far the lever drops at each number, and which wheels are moving when it does.

| File | |
|---|---|
| `src/config.rs` | every number you can tweak |
| `src/locks/` | the locks, with no graphics or sound: `common.rs` first, then `wheel.rs`, `dial.rs`, `pin.rs` (also tubular), `slide.rs` (wafer, lever, disc), `safe.rs` |
| `src/session.rs` | turns a moving hand into steps; this is where drag is felt |
| `src/render.rs`, `src/ui.rs` | drawing |
| `src/app.rs` | screens, modes, controls |
| `src/doors.rs` | the seven doors |
| `src/audio.rs` | every sound, made from sines and noise |
| `src/tutorial.rs`, `src/score.rs`, `src/save.rs` | lessons, points, the save file |
| `src/solver.rs` | the test player |

## Five small changes to try, easiest first

1. **Make drag stronger.** In `config.rs`, change `DRAG_SLOWDOWN` from 9 to 20.
2. **Repaint it.** In `ui.rs`, change `PAPER` and `INK`. Try black on white.
3. **Retune the true gate.** In `audio.rs`, find `Sfx::Tup =>` and change `210.0` (its pitch in Hz).
4. **Write a new tip.** In `score.rs`, add an `else if` to `tip`, for example for opening a lock in
   under 20 seconds (`s.seconds`).
5. **Build a five-wheel lock.** In `config.rs`, set `WHEELS` to 5. Then run `cargo test`: some
   tests are written for four wheels. Work out from the messages which ones, and why.

## Real locks

This is a simplified model. Real feedback is much fainter, and some locks are built to give none.
Only practise on spare locks you own, never on one that is in use, and check your local law on
lock tools and licences.
