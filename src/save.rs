//! What the game remembers between sessions, in a small text file you can read:
//! `~/.local/share/locksmith-paradoxia/save.txt`, one `name=number` per line.
//!
//! Lines that are missing or make no sense are skipped, so a damaged file can
//! never stop the game. `LOCKSMITH_SAVE=/some/file` uses another file.
use crate::locks::Bench;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    /// 0-10.
    pub volume: u32,
    pub muted: bool,
    /// 0 easy, 1 medium, 2 hard.
    pub level: u32,
    pub opened: u32,
    /// Locks in a row without a hint.
    pub streak: u32,
    /// For each bench: how many lessons are finished, best Challenge total and
    /// best single Blind lock.
    pub lessons: [u32; Bench::COUNT],
    pub best_challenge: [u32; Bench::COUNT],
    pub best_blind: [u32; Bench::COUNT],
    /// Most weak doors spotted in one round.
    pub best_doors: u32,
}

impl Default for Save {
    fn default() -> Save {
        Save {
            volume: 7,
            muted: false,
            level: 0,
            opened: 0,
            streak: 0,
            lessons: [0; Bench::COUNT],
            best_challenge: [0; Bench::COUNT],
            best_blind: [0; Bench::COUNT],
            best_doors: 0,
        }
    }
}

/// In `Bench` order. The names are in people's save files, so never rename one.
const BENCHES: [&str; Bench::COUNT] = ["wheel", "dial", "pin", "wafer", "lever", "disc", "tube", "safe"];

impl Save {
    pub fn parse(text: &str) -> Save {
        let mut s = Save::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let Ok(v) = value.trim().parse::<u32>() else { continue };
            let name = name.trim();
            match name {
                "volume" => s.volume = v.min(10),
                "muted" => s.muted = v != 0,
                "level" => s.level = v.min(2),
                "opened" => s.opened = v,
                "streak" => s.streak = v,
                "best_doors" => s.best_doors = v,
                _ => {
                    for (i, b) in BENCHES.iter().enumerate() {
                        match name.strip_suffix(b) {
                            Some("lessons_") => s.lessons[i] = v,
                            Some("best_challenge_") => s.best_challenge[i] = v,
                            Some("best_blind_") => s.best_blind[i] = v,
                            _ => {}
                        }
                    }
                }
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let mut t = format!(
            "volume={}\nmuted={}\nlevel={}\nopened={}\nstreak={}\nbest_doors={}\n",
            self.volume, self.muted as u32, self.level, self.opened, self.streak, self.best_doors
        );
        for (i, b) in BENCHES.iter().enumerate() {
            t += &format!(
                "lessons_{b}={}\nbest_challenge_{b}={}\nbest_blind_{b}={}\n",
                self.lessons[i], self.best_challenge[i], self.best_blind[i]
            );
        }
        t
    }

    pub fn load() -> Save {
        // Bytes, not a String: a file of random junk isn't valid text.
        let bytes = path().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        Save::parse(&String::from_utf8_lossy(&bytes))
    }

    /// Failing to save is a pity, not a reason to crash.
    pub fn store(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Write a second file and swap it in, so losing power halfway through
        // leaves the old save rather than half a new one.
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, self.to_text()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LOCKSMITH_SAVE") {
        return Some(PathBuf::from(p));
    }
    Some(data_dir()?.join("locksmith-paradoxia").join("save.txt"))
}

/// `$XDG_DATA_HOME`, or `~/.local/share`.
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_out() {
        let s = Save {
            volume: 3,
            muted: true,
            level: 2,
            opened: 41,
            streak: 5,
            lessons: [8, 1, 0, 4, 5, 6, 7, 2],
            best_challenge: [900, 0, 12, 1, 2, 3, 4, 5],
            best_blind: [1, 2, 3, 4, 5, 6, 7, 8],
            best_doors: 6,
        };
        assert_eq!(Save::parse(&s.to_text()), s);
    }

    #[test]
    fn junk_is_ignored() {
        assert_eq!(Save::parse(""), Save::default());
        assert_eq!(Save::parse("volume=loud\n=\n===\nlevel\nlessons_=4\n\u{fffd}\u{0}"), Save::default());
        let s = Save::parse("volume=9999\nlevel=77\nopened=-3");
        assert_eq!((s.volume, s.level, s.opened), (10, 2, 0));
    }
}
