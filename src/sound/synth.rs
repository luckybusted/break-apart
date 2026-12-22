//! Makes the sounds: works out the wave of each one, sample by sample.
//!
//! Three things are mixed together, like in old game consoles:
//! - *tones*: waves that go up and down evenly. More often per second
//!   (a higher frequency) = a higher note.
//! - *noise*: random values. New values less often = a rougher, deeper hiss.
//! - *fading*: most sounds start loud and die down quickly. `(-t * 30.0).exp()`
//!   starts at 1 and shrinks toward 0; a bigger number fades faster.

use std::f32::consts::{PI, TAU};

use super::Sound;
use crate::noise::hash;

/// Samples (values of the wave) per second.
pub const SAMPLE_RATE: u32 = 44_100;

/// Every sound is made as loud as this at its loudest point (1 = the most
/// that's possible).
const PEAK: f32 = 0.9;
/// Ongoing sounds: their end is blended into their start for this long (in
/// seconds), so you can't hear where they start over.
const BLEND: f32 = 0.25;

/// A source of tones and noise. It remembers where in the wave it is, so
/// the frequency can change while it plays.
struct Wave {
    position: f32,
    seed: u32,
}

impl Wave {
    fn new(seed: u32) -> Wave {
        Wave {
            position: 0.0,
            seed,
        }
    }

    /// A smooth, soft tone.
    fn tone(&mut self, frequency: f32) -> f32 {
        self.position += frequency / SAMPLE_RATE as f32;
        (self.position * TAU).sin()
    }

    /// A buzzing tone, typical for old games.
    fn buzz(&mut self, frequency: f32) -> f32 {
        self.position += frequency / SAMPLE_RATE as f32;
        if self.position.fract() < 0.5 {
            1.0
        } else {
            -1.0
        }
    }

    /// Noise: `rate` random values per second.
    fn noise(&mut self, rate: f32) -> f32 {
        self.position += rate / SAMPLE_RATE as f32;
        hash(self.position as i32, 0, self.seed) * 2.0 - 1.0
    }
}

/// Makes a sound duller: it lets frequencies below `cutoff` through and
/// weakens those above (a low-pass filter).
#[derive(Default)]
struct Muffler {
    value: f32,
}

impl Muffler {
    fn muffle(&mut self, input: f32, cutoff: f32) -> f32 {
        let share = 1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp();
        self.value += (input - self.value) * share;
        self.value
    }
}

/// The finished wave of a sound: values from -1 to 1.
pub fn samples(sound: Sound) -> Vec<f32> {
    let mut a = Wave::new(301);
    let mut b = Wave::new(302);
    let mut muffler = Muffler::default();
    let fade = |t: f32, speed: f32| (-t * speed).exp();

    // Each `make` gets a function from the time `t` (in seconds) to the
    // wave's value at that time.
    let mut wave = match sound {
        Sound::Shot => make(0.22, |t| {
            let bang = a.noise(1500.0 + 9000.0 * fade(t, 25.0)) * fade(t, 24.0);
            let punch = b.buzz(70.0 + 380.0 * fade(t, 40.0)) * fade(t, 30.0);
            bang + 0.5 * punch
        }),
        Sound::Explosion => make(1.8, |t| {
            let noise = a.noise(500.0 + 9000.0 * fade(t, 3.0));
            let rumble = muffler.muffle(noise, 110.0 + 3000.0 * fade(t, 4.0)) * fade(t, 2.6);
            let punch = b.tone(32.0 + 60.0 * fade(t, 6.0)) * fade(t, 4.0);
            2.0 * rumble + 0.8 * punch
        }),
        Sound::Throw => make(0.22, |t| {
            let swell = (t / 0.22 * PI).sin();
            muffler.muffle(a.noise(9000.0), 500.0 + 1500.0 * swell) * swell
        }),
        Sound::Bounce => make(0.12, |t| {
            a.tone(700.0) * fade(t, 45.0) + 0.5 * b.tone(1130.0) * fade(t, 60.0)
        }),
        Sound::HitStone => make(0.12, |t| {
            a.noise(12000.0) * fade(t, 60.0) + 0.5 * b.tone(1500.0) * fade(t, 70.0)
        }),
        Sound::HitSoft => make(0.14, |t| {
            muffler.muffle(a.noise(5000.0), 900.0) * fade(t, 35.0)
        }),
        Sound::HitWood => make(0.14, |t| {
            0.7 * b.tone(200.0 + 120.0 * fade(t, 60.0)) * fade(t, 40.0)
                + 0.6 * a.noise(5000.0) * fade(t, 80.0)
        }),
        // Several snaps, one after another.
        Sound::Crack => make(0.45, |t| {
            let snaps = [(0.0, 1.0), (0.05, 0.6), (0.09, 0.9), (0.17, 0.5)];
            let loudness: f32 = snaps
                .iter()
                .filter(|(start, _)| t >= *start)
                .map(|(start, strength)| strength * fade(t - start, 45.0))
                .sum();
            (a.noise(6500.0) + 0.6 * b.tone(170.0)) * loudness
        }),
        Sound::Thud => make(0.4, |t| {
            b.tone(48.0 + 70.0 * fade(t, 25.0)) * fade(t, 12.0)
                + 1.2 * muffler.muffle(a.noise(3000.0), 500.0) * fade(t, 22.0)
        }),
        Sound::Knock => make(0.25, |t| {
            b.tone(130.0 + 90.0 * fade(t, 40.0)) * fade(t, 22.0)
                + 0.5 * muffler.muffle(a.noise(5000.0), 1500.0) * fade(t, 45.0)
        }),
        // Two tones that don't fit together sound like metal.
        Sound::Clang => make(0.5, |t| {
            a.tone(415.0) * fade(t, 9.0)
                + 0.7 * b.tone(1103.0) * fade(t, 14.0)
                + 0.3 * muffler.muffle(b.noise(9000.0), 3000.0) * fade(t, 60.0)
        }),
        Sound::Splash => make(0.5, |t| {
            let swell = (t / 0.03).min(1.0) * fade(t, 9.0);
            muffler.muffle(a.noise(14000.0), 500.0 + 2500.0 * fade(t, 8.0)) * swell
        }),
        Sound::Land => make(0.12, |t| {
            b.tone(80.0) * fade(t, 35.0)
                + 0.8 * muffler.muffle(a.noise(4000.0), 700.0) * fade(t, 40.0)
        }),
        // A low rumble with crackles at random moments.
        Sound::Fire => make_loop(3.0, |t| {
            let moment = t * 28.0; // 28 chances per second for a crackle
            let crackles = hash(moment as i32, 0, 303) < 0.45;
            let strength = hash(moment as i32, 1, 303);
            let crackle = if crackles {
                b.noise(9000.0) * strength * fade(moment.fract() / 28.0, 220.0)
            } else {
                0.0
            };
            2.0 * muffler.muffle(a.noise(6000.0), 260.0) + 0.9 * crackle
        }),
        Sound::Flamethrower => make_loop(2.0, |t| {
            let flutter = 0.8 + 0.2 * (t * TAU * 11.0).sin();
            muffler.muffle(a.noise(12000.0), 1100.0) * flutter
        }),
        Sound::WaterHose => make_loop(2.0, |_| {
            let noise = a.noise(22000.0);
            noise - muffler.muffle(noise, 1800.0) // only the high part: hissing
        }),
        Sound::Jetpack => make_loop(2.0, |_| {
            2.0 * muffler.muffle(a.noise(9000.0), 550.0) + 0.12 * b.buzz(62.0)
        }),
    };

    let loudest = wave.iter().fold(0.0, |max: f32, s| max.max(s.abs()));
    for sample in &mut wave {
        *sample *= PEAK / loudest;
    }
    wave
}

/// A sound of `seconds` that plays once. The last bit fades to 0, because a
/// sudden end would click.
// `impl FnMut(f32) -> f32` = any function or closure that takes and returns
// an f32. `mut` because our closures change things (the waves' positions).
fn make(seconds: f32, mut wave_at: impl FnMut(f32) -> f32) -> Vec<f32> {
    const FADE_OUT: f32 = 0.02;
    let count = (seconds * SAMPLE_RATE as f32) as usize;
    (0..count)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            wave_at(t) * ((seconds - t) / FADE_OUT).min(1.0)
        })
        .collect()
}

/// A sound of `seconds` that can be repeated without a gap or a click: it's
/// made a bit too long, and the extra end is blended into the start.
fn make_loop(seconds: f32, mut wave_at: impl FnMut(f32) -> f32) -> Vec<f32> {
    let count = (seconds * SAMPLE_RATE as f32) as usize;
    let extra = (BLEND * SAMPLE_RATE as f32) as usize;
    let mut wave: Vec<f32> = (0..count + extra)
        .map(|i| wave_at(i as f32 / SAMPLE_RATE as f32))
        .collect();
    for i in 0..extra {
        let share = i as f32 / extra as f32;
        // Square roots keep the loudness even while two noises overlap.
        wave[i] = wave[i] * share.sqrt() + wave[count + i] * (1.0 - share).sqrt();
    }
    wave.truncate(count);
    wave
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_loud_enough_and_never_too_loud() {
        for sound in Sound::ALL {
            let wave = samples(sound);
            assert!(wave.iter().all(|s| s.is_finite()), "{sound:?}");
            let loudest = wave.iter().fold(0.0, |max: f32, s| max.max(s.abs()));
            assert!((loudest - PEAK).abs() < 0.001, "{sound:?}: {loudest}");
        }
    }

    #[test]
    fn sounds_end_silently_and_loops_have_no_gap() {
        for sound in Sound::ALL {
            let wave = samples(sound);
            let last = *wave.last().unwrap();
            if sound.is_loop() {
                // Going from the end to the start is no bigger jump than
                // the ones inside the sound.
                let biggest = wave
                    .windows(2)
                    .map(|w| (w[1] - w[0]).abs())
                    .fold(0.0, f32::max);
                assert!((wave[0] - last).abs() <= biggest, "{sound:?}");
            } else {
                assert!(last.abs() < 0.01, "{sound:?} ends at {last}");
            }
        }
    }
}
