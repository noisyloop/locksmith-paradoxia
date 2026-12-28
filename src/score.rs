//! Points, and one tip about what you did.
use crate::config::*;
use crate::locks::common::Level;
use crate::locks::Bench;
use crate::session::Stats;

/// The breakdown shown after each lock: what for, and how many points.
pub struct Score {
    pub lines: Vec<(String, i32)>,
    pub total: i32,
}

/// `streak` counts the locks before this one that were opened without a hint.
pub fn score(bench: Bench, level: Level, stats: &Stats, blind: bool, streak: u32) -> Score {
    let base = BASE_POINTS[level as usize];
    let mut lines = vec![(format!("{} lock", level.name()), base)];
    let mut total = base;

    let par = PAR[bench as usize][level as usize];
    let over = stats.moves.saturating_sub(par).div_ceil(PAR_UNIT[bench as usize]) as i32;
    for (what, points) in [
        (format!("{} moves ({par} are free)", stats.moves), -over * OVER_PAR_COST),
        (format!("Hints: {}", stats.hints), -(stats.hints as i32) * HINT_COST),
        (format!("Too much force: {}", stats.jams), -(stats.jams as i32) * JAM_COST),
    ] {
        lines.push((what, points));
        total += points;
    }
    if total < MIN_POINTS {
        lines.push(("You always earn a little".into(), MIN_POINTS - total));
        total = MIN_POINTS;
    }
    if blind {
        lines.push(("Blind: doubled".into(), total));
        total *= 2;
    }
    if stats.hints == 0 && streak > 0 {
        let percent = (streak as i32 * STREAK_STEP).min(STREAK_MAX);
        let bonus = total * percent / 100;
        lines.push((format!("No-hint streak: +{percent}%"), bonus));
        total += bonus;
    }
    Score { lines, total }
}

/// The most useful single thing to say. The first one that applies wins.
pub fn tip(bench: Bench, level: Level, s: &Stats) -> &'static str {
    let par = PAR[bench as usize][level as usize];
    if bench == Bench::Safe && s.moves <= par && s.hints == 0 && s.jams == 0 {
        "Lovely graph reading. Sweeping each wheel on its own is what saves you the guessing."
    } else if s.oversets > 0 {
        "You pushed a pin too far. Lift slowly and stop the moment it clicks."
    } else if s.jams > 0 {
        "You jammed it. If things get stiff, pull less, not more."
    } else if s.heavy_moves * 4 > s.moves {
        "You worked in the heavy zone a lot. With a lighter pull only one part drags, so it's easier to read."
    } else if !bench.is_dial() && s.light_moves * 2 > s.moves {
        "Many of your moves were made with no pull. Without pull nothing binds, so you learn nothing."
    } else if s.false_clicks > 2 {
        "Several false gates caught you. After each click, check whether a different part now drags."
    } else if s.moves > par * 3 / 2 && bench.is_dial() {
        "Three full turns are enough to pick up every disc. More doesn't help."
    } else if s.moves > par * 3 / 2 {
        "Nudge each part one step to find the stiff one before you turn anything far."
    } else if s.hints > 0 {
        "Nicely opened. Try the next one without a hint to start a streak."
    } else {
        "Clean work. Try a harder lock, or the same level in Blind mode."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(s: &Stats, blind: bool, streak: u32) -> i32 {
        let r = score(Bench::Wheel, Level::Easy, s, blind, streak);
        assert_eq!(r.lines.iter().map(|l| l.1).sum::<i32>(), r.total, "the lines must add up");
        r.total
    }

    #[test]
    fn points_follow_the_rules() {
        let clean = Stats::default();
        assert_eq!(total(&clean, false, 0), 100);
        assert_eq!(total(&clean, true, 0), 200);
        assert_eq!(total(&clean, false, 2), 120);
        assert_eq!(total(&clean, false, 99), 150);
        let over = Stats { moves: PAR[0][0] + 5, ..Stats::default() };
        assert_eq!(total(&over, false, 0), 90);
        let messy = Stats { hints: 1, jams: 2, ..Stats::default() };
        assert_eq!(total(&messy, false, 3), 55, "a hint also ends the streak bonus");
        let awful = Stats { hints: 50, ..Stats::default() };
        assert_eq!(total(&awful, false, 0), 10);
    }
}
