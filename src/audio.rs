//! Every sound, made from sines and noise when the game starts. No files.
//!
//! The sounds follow `Event`, which only says what a hand would feel. A false
//! gate on a tight lock is nearly as deep as a true one, so it also sounds
//! nearly the same. The sound never gives away more than the lock does.
use crate::feedback::Event;
use macroquad::audio::*;
use std::f32::consts::TAU;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Tick,
    /// A shallow click.
    Tap,
    /// A deep, duller click.
    Tup,
    Drop,
    Overset,
    Jam,
    Open,
    Good,
    /// Rises in pitch with the pull. Six steps.
    Creak(u8),
    /// Loops while something drags.
    Scrape,
}

const ALL: [Sfx; 15] = [
    Sfx::Tick, Sfx::Tap, Sfx::Tup, Sfx::Drop, Sfx::Overset, Sfx::Jam, Sfx::Open, Sfx::Good, Sfx::Scrape,
    Sfx::Creak(0), Sfx::Creak(1), Sfx::Creak(2), Sfx::Creak(3), Sfx::Creak(4), Sfx::Creak(5),
];

/// Noise from a tiny shift register: sound doesn't need good randomness.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// A knock: a tone that dies away in `tail` seconds plus a burst of noise.
fn knock(t: f32, hz: f32, tail: f32, noise: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    ((t * hz * TAU).sin() * 0.7 + noise * (-t / 0.004).exp()) * (-t / tail).exp()
}

fn synth(sfx: Sfx) -> Vec<f32> {
    let mut nz = Noise(0x2545_F491);
    let mut low = 0.0f32;
    let seconds = match sfx {
        Sfx::Tick => 0.03,
        Sfx::Tap | Sfx::Tup => 0.16,
        Sfx::Creak(_) => 0.14,
        Sfx::Scrape => 0.6,
        Sfx::Open => 0.7,
        _ => 0.35,
    };
    let n = (seconds * RATE as f32) as usize;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let noise = nz.next();
            low += (noise - low) * 0.12; // a one-line low-pass filter
            match sfx {
                Sfx::Tick => knock(t, 2600.0, 0.006, noise) * 0.35,
                Sfx::Tap => knock(t, 950.0, 0.018, noise) * 0.55,
                Sfx::Tup => (knock(t, 210.0, 0.05, noise * 0.5) + low * 1.5 * (-t / 0.02).exp()) * 0.9,
                Sfx::Drop => knock(t, 420.0 - 700.0 * t, 0.06, noise * 0.3) * 0.6,
                Sfx::Overset => (knock(t, 130.0, 0.08, noise * 0.3) + low * (-t / 0.05).exp()) * 0.8,
                Sfx::Jam => ((t * 95.0 * TAU).sin().signum() * 0.25 + low) * (-t / 0.12).exp(),
                Sfx::Open => {
                    let second = t - 0.09;
                    (knock(t, 180.0, 0.07, noise) + knock(second, 110.0, 0.16, noise) + knock(second, 1480.0, 0.2, 0.0) * 0.2) * 0.8
                }
                Sfx::Good => {
                    let hz = if t < 0.12 { 660.0 } else { 990.0 };
                    (t * hz * TAU).sin() * 0.3 * (1.0 - t / 0.35)
                }
                Sfx::Creak(k) => {
                    // Stick and slip: a fast row of tiny knocks.
                    let hz = 240.0 * 1.22f32.powi(k as i32);
                    let grain = (t * hz * 0.22) % 1.0;
                    (t * hz * TAU).sin() * (1.0 - grain) * (t / 0.02).min(1.0) * (1.0 - t / 0.14) * 0.3
                }
                Sfx::Scrape => low * (0.6 + 0.4 * (t * 5.0 / 0.6 * TAU).sin()) * 0.9,
            }
        })
        .collect();
    if sfx == Sfx::Scrape {
        // Cross-fade the end into the start so the loop has no seam.
        let f = n / 6;
        let tail: Vec<f32> = out.split_off(n - f);
        for (i, t) in tail.iter().enumerate() {
            let k = i as f32 / f as f32;
            out[i] = out[i] * k + t * (1.0 - k);
        }
    } else {
        let end = out.len();
        for i in 0..end.min(200) {
            out[end - 1 - i] *= i as f32 / 200.0; // no click at the end
        }
    }
    out
}

/// A complete mono 16-bit WAV file, in memory.
fn wav(samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + size as usize);
    b.extend(b"RIFF");
    b.extend((36 + size).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes()); // size of the format block
    b.extend(1u16.to_le_bytes()); // plain PCM
    b.extend(1u16.to_le_bytes()); // one channel
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes()); // bytes per second
    b.extend(2u16.to_le_bytes()); // bytes per sample
    b.extend(16u16.to_le_bytes()); // bits per sample
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for s in samples {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

pub struct Audio {
    /// Same order as `ALL`. None if the sound couldn't be made.
    sounds: Vec<Option<Sound>>,
    pub volume: f32,
    scrape: f32,
}

impl Audio {
    pub async fn new() -> Audio {
        let mut sounds = Vec::new();
        for sfx in ALL {
            sounds.push(load_sound_from_bytes(&wav(&synth(sfx))).await.ok());
        }
        let a = Audio { sounds, volume: 0.7, scrape: 0.0 };
        if let Some(s) = a.get(Sfx::Scrape) {
            play_sound(s, PlaySoundParams { looped: true, volume: 0.0 });
        }
        a
    }

    fn get(&self, sfx: Sfx) -> Option<&Sound> {
        self.sounds[ALL.iter().position(|s| *s == sfx)?].as_ref()
    }

    pub fn play(&self, sfx: Sfx, loudness: f32) {
        if let (Some(s), true) = (self.get(sfx), self.volume > 0.0) {
            play_sound(s, PlaySoundParams { looped: false, volume: loudness * self.volume });
        }
    }

    pub fn event(&self, e: Event) {
        match e {
            Event::Tick { .. } => self.play(Sfx::Tick, 1.0),
            Event::Click { depth, .. } if depth < 0.6 => self.play(Sfx::Tap, 1.0),
            Event::Click { .. } => self.play(Sfx::Tup, 1.0),
            Event::Drop { .. } => self.play(Sfx::Drop, 0.8),
            Event::Overset { .. } => self.play(Sfx::Overset, 1.0),
            Event::Relock => self.play(Sfx::Open, 0.6),
            Event::Jam => self.play(Sfx::Jam, 0.9),
            Event::Open => self.play(Sfx::Open, 1.0),
        }
    }

    /// 0 = silent, 1 = as loud as it gets. Call it every frame.
    pub fn scrape(&mut self, loudness: f32) {
        let want = loudness.clamp(0.0, 1.0) * self.volume;
        if (want - self.scrape).abs() < 0.002 {
            return; // nothing new to tell the sound thread
        }
        self.scrape += (want - self.scrape) * 0.25;
        if let Some(s) = self.get(Sfx::Scrape) {
            set_sound_volume(s, self.scrape);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_and_not_clipped() {
        for sfx in ALL {
            let s = synth(sfx);
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak < 1.8, "{peak}");
            assert!(s.iter().all(|x| x.is_finite()));
            assert_eq!(wav(&s).len(), 44 + s.len() * 2);
        }
    }
}
