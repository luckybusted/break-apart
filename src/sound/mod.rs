//! Sound: what can be heard, and playing it.
//!
//! The simulation only notes down what makes a noise (`Noises::add`), so it
//! doesn't need to know about loudspeakers, and the tests stay silent. The
//! main loop hands these notes to the `Speaker`, which plays them: quieter
//! the further away they are, and more to the left or right.
//!
//! There are no sound files: `synth.rs` works out every sound at startup.

mod synth;

use std::time::Duration;

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::{AudioManager, AudioManagerSettings, Decibels, Panning, PlaybackRate, Tween};
use macroquad::prelude::{Vec2, get_time};
use macroquad::rand::gen_range;

/// Sounds are half as loud at this distance (in cells) from the middle of
/// the screen.
const HALF_LOUD_DISTANCE: f32 = 170.0;
/// This far to the side, a sound comes (almost) only from that side.
const SIDE_DISTANCE: f32 = 450.0;
/// Anything quieter than this isn't played at all.
const QUIETEST: f32 = 0.01;
/// The volume of everything together.
const MASTER_VOLUME: f32 = 0.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    // These play once:
    Shot,
    Explosion,
    Throw,
    Bounce,
    HitStone,
    HitSoft,
    HitWood,
    /// A piece breaks off.
    Crack,
    /// Something heavy lands, or something wooden.
    Thud,
    Knock,
    /// Something hits metal, or metal lands.
    Clang,
    Splash,
    /// The player lands on their feet.
    Land,
    // These go on for as long as they're added in every step:
    Fire,
    Flamethrower,
    WaterHose,
    Jetpack,
}

impl Sound {
    pub const ALL: [Sound; 17] = [
        Sound::Shot,
        Sound::Explosion,
        Sound::Throw,
        Sound::Bounce,
        Sound::HitStone,
        Sound::HitSoft,
        Sound::HitWood,
        Sound::Crack,
        Sound::Thud,
        Sound::Knock,
        Sound::Clang,
        Sound::Splash,
        Sound::Land,
        Sound::Fire,
        Sound::Flamethrower,
        Sound::WaterHose,
        Sound::Jetpack,
    ];

    /// True for sounds that go on, like a crackling fire.
    pub fn is_loop(self) -> bool {
        matches!(
            self,
            Sound::Fire | Sound::Flamethrower | Sound::WaterHose | Sound::Jetpack
        )
    }

    /// How loud it is at full strength, compared to the others (0 to 1).
    fn volume(self) -> f32 {
        match self {
            Sound::Explosion => 1.0,
            Sound::Crack | Sound::Thud => 0.7,
            Sound::Knock | Sound::Clang | Sound::Splash => 0.55,
            Sound::Shot | Sound::Fire => 0.4,
            Sound::HitStone | Sound::HitSoft | Sound::HitWood => 0.3,
            Sound::Land | Sound::Flamethrower => 0.3,
            Sound::Throw | Sound::Bounce => 0.25,
            Sound::WaterHose | Sound::Jetpack => 0.2,
        }
    }

    /// The least time (in seconds) between two of the same kind, so many at
    /// once don't turn into a buzz.
    fn shortest_gap(self) -> f64 {
        match self {
            Sound::Splash | Sound::Crack => 0.09,
            _ => 0.045,
        }
    }
}

/// Everything of one kind that made a noise since the last time we listened.
struct Noise {
    sound: Sound,
    /// The strengths, squared and added up. (Two equal noises together are
    /// about 1.4 times as loud as one, not twice.)
    power: f32,
    /// The positions, added up with their power as weight.
    weighted_pos: Vec2,
}

/// What made a noise since the last time we listened: at most one entry per
/// kind of sound, however many cells burn or splash.
#[derive(Default)]
pub struct Noises {
    list: Vec<Noise>,
}

impl Noises {
    /// Something at `pos` (in cells) made a noise. `strength` goes from 0
    /// (silent) to 1 (as loud as this sound gets).
    pub fn add(&mut self, sound: Sound, pos: Vec2, strength: f32) {
        let power = strength * strength;
        if power <= 0.0 {
            return;
        }
        match self.list.iter_mut().find(|n| n.sound == sound) {
            Some(noise) => {
                noise.power += power;
                noise.weighted_pos += pos * power;
            }
            None => self.list.push(Noise {
                sound,
                power,
                weighted_pos: pos * power,
            }),
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// The strength (0 to 1) of `sound`, and where it comes from.
    fn get(&self, sound: Sound) -> Option<(f32, Vec2)> {
        self.list
            .iter()
            .find(|n| n.sound == sound)
            .map(|n| (n.power.sqrt().min(1.0), n.weighted_pos / n.power))
    }

    #[cfg(test)]
    pub fn contains(&self, sound: Sound) -> bool {
        self.get(sound).is_some()
    }
}

/// Plays the sounds.
pub struct Speaker {
    /// The connection to the Mac's sound output. `None` if there isn't any:
    /// then the game is silent, but works.
    output: Option<AudioManager>,
    /// The sounds that play once, and when each was last played.
    once: Vec<(Sound, StaticSoundData, f64)>,
    /// The sounds that go on. They always run; when there's nothing to hear,
    /// their volume is 0.
    loops: Vec<(Sound, StaticSoundHandle)>,
    muted: bool,
}

impl Speaker {
    pub fn new() -> Speaker {
        // `.ok()` turns a `Result` (a value or an error) into an `Option`.
        let mut output = AudioManager::new(AudioManagerSettings::default()).ok();
        let mut once = Vec::new();
        let mut loops = Vec::new();
        for sound in Sound::ALL {
            let data = StaticSoundData {
                sample_rate: synth::SAMPLE_RATE,
                frames: synth::samples(sound)
                    .into_iter()
                    .map(kira::Frame::from_mono)
                    .collect(),
                settings: StaticSoundSettings::default(),
                slice: None,
            };
            if !sound.is_loop() {
                once.push((sound, data, 0.0));
            } else if let Some(output) = &mut output
                && let Ok(handle) = output.play(data.loop_region(..).volume(Decibels::SILENCE))
            {
                loops.push((sound, handle));
            }
        }
        let mut speaker = Speaker {
            output,
            once,
            loops,
            muted: false,
        };
        speaker.set_master_volume();
        speaker
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.set_master_volume();
    }

    fn set_master_volume(&mut self) {
        let volume = if self.muted { 0.0 } else { MASTER_VOLUME };
        if let Some(output) = &mut self.output {
            output
                .main_track()
                .set_volume(decibels(volume), Tween::default());
        }
    }

    /// Plays what made a noise, as heard from `ear` (a position in the
    /// world), and forgets it. Ongoing sounds that weren't added again fade
    /// out.
    pub fn play(&mut self, noises: &mut Noises, ear: Vec2) {
        let Some(output) = &mut self.output else {
            noises.clear();
            return;
        };
        let now = get_time();
        for (sound, data, last_played) in &mut self.once {
            let Some((volume, side)) = heard(noises, *sound, ear) else {
                continue;
            };
            if volume < QUIETEST || now - *last_played < sound.shortest_gap() {
                continue;
            }
            *last_played = now;
            // A slightly different pitch each time sounds less like a machine.
            let pitch = PlaybackRate(gen_range(0.9, 1.1));
            // An error means too many sounds are playing: skip this one.
            let _ = output.play(
                data.volume(decibels(volume))
                    .panning(Panning(side))
                    .playback_rate(pitch),
            );
        }
        // Change ongoing sounds gradually; a jump in volume would click.
        let gradually = Tween {
            duration: Duration::from_millis(80),
            ..Default::default()
        };
        for (sound, handle) in &mut self.loops {
            let (volume, side) = heard(noises, *sound, ear).unwrap_or((0.0, 0.0));
            handle.set_volume(decibels(volume), gradually);
            handle.set_panning(Panning(side), gradually);
        }
        noises.clear();
    }
}

/// How `sound` arrives at `ear`: its volume (0 to 1), and the side it comes
/// from (-1 = left, 1 = right).
fn heard(noises: &Noises, sound: Sound, ear: Vec2) -> Option<(f32, f32)> {
    let (strength, pos) = noises.get(sound)?;
    let distance = pos.distance(ear) / HALF_LOUD_DISTANCE;
    let volume = strength * sound.volume() / (1.0 + distance * distance);
    let side = ((pos.x - ear.x) / SIDE_DISTANCE).clamp(-0.8, 0.8);
    Some((volume, side))
}

/// Turns a volume from 0 to 1 into decibels, the unit kira uses.
fn decibels(volume: f32) -> Decibels {
    if volume < 0.001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * volume.log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;

    #[test]
    fn many_noises_of_one_kind_become_one() {
        let mut noises = Noises::default();
        for _ in 0..4 {
            noises.add(Sound::Fire, vec2(10.0, 0.0), 0.1);
            noises.add(Sound::Fire, vec2(30.0, 0.0), 0.1);
        }
        let (strength, pos) = noises.get(Sound::Fire).unwrap();
        assert!((strength - 0.283).abs() < 0.01, "{strength}");
        assert!((pos.x - 20.0).abs() < 0.01, "{pos}");
        for _ in 0..1000 {
            noises.add(Sound::Fire, vec2(10.0, 0.0), 0.5);
        }
        assert_eq!(noises.get(Sound::Fire).unwrap().0, 1.0, "never above 1");
    }

    #[test]
    fn far_away_is_quieter_and_from_the_side() {
        let mut noises = Noises::default();
        noises.add(Sound::Explosion, vec2(500.0, 100.0), 1.0);
        let (near, middle) = heard(&noises, Sound::Explosion, vec2(500.0, 100.0)).unwrap();
        let (far, side) = heard(&noises, Sound::Explosion, vec2(100.0, 100.0)).unwrap();
        assert!(near > 3.0 * far, "{near} {far}");
        assert_eq!(middle, 0.0);
        assert!(side > 0.5, "it's on the right: {side}");
    }
}
