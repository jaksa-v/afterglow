//! The ambient look: the same sound and patches, calm enough to sit beside your work.
//!
//! [`Loudness`] follows how the song builds and drops. [`Ambient`] uses it to pace the picture,
//! and turns the quick signals into slow swells.

use crate::audio::analyzer::{SIGNALS, Signals, decay};

/// Loudness under this is a pause in the music.
const PAUSE: f32 = 0.0015;
/// Pauses shorter than this belong to the music.
const LONGEST_REST: f32 = 0.8;
/// How long the loudness of a passage is averaged, and that of the song.
const PASSAGE: f32 = 2.0;
const SONG: f32 = 40.0;
/// A passage this much louder or quieter than the song reaches the top or bottom.
const REACH_DB: f32 = 7.0;

/// How intense this passage is next to the rest of the song. Comparing with the song, not with
/// a fixed level, makes the volume and the mastering matter little.
#[derive(Default)]
pub struct Loudness {
    passage: f32,
    passage_for: f32,
    song_db: f32,
    song_for: f32,
    paused_for: f32,
}

impl Loudness {
    pub fn step(&mut self, loudness: f32, dt: f32) {
        if loudness < PAUSE {
            self.paused_for += dt;
            return;
        }
        // After a long pause, start from the new sound rather than from the end of the old one.
        if self.paused_for > LONGEST_REST {
            self.passage_for = 0.0;
        }
        self.paused_for = 0.0;
        // Until enough was heard, average all of it, so the first note doesn't stand for the song.
        self.passage_for += dt;
        self.passage +=
            (loudness * loudness - self.passage) * (1.0 - decay(dt, self.passage_for.min(PASSAGE)));
        self.song_for += dt;
        self.song_db +=
            (self.passage_db() - self.song_db) * (1.0 - decay(dt, self.song_for.min(SONG)));
    }

    fn passage_db(&self) -> f32 {
        10.0 * self.passage.max(1e-9).log10()
    }

    /// 0 in silence, about 0.5 for a steady song, and up to 1 when it builds.
    pub fn energy(&self) -> f32 {
        if self.song_for == 0.0 || self.paused_for > LONGEST_REST {
            return 0.0;
        }
        let above = self.passage_db() - self.song_db;
        (0.5 + 0.5 * above / REACH_DB).clamp(0.1, 1.0)
    }
}

/// How slowly each signal rises and fades, in seconds. The beat stays the quickest, so the
/// picture still breathes in time.
const RISE: Signals = [0.5, 0.7, 0.7, 0.35];
const FADE: Signals = [1.4, 1.8, 1.8, 0.8];
const ENERGY_RISE: f32 = 1.2;
const ENERGY_FADE: f32 = 2.5;
/// How much of the swells a song at full energy lets through. A steady one gets half of it, so
/// there is room to build.
const FULL_SWELL: f32 = 1.2;
/// The picture moves at most this fast, next to the live look.
const TOP_SPEED: f32 = 0.7;

#[derive(Default)]
pub struct Ambient {
    signals: Signals,
    energy: f32,
}

impl Ambient {
    /// The signals to route instead of the quick ones.
    pub fn step(&mut self, signals: &Signals, energy: f32, dt: f32) -> Signals {
        self.energy = follow(self.energy, energy, ENERGY_RISE, ENERGY_FADE, dt);
        for i in 0..SIGNALS {
            self.signals[i] = follow(self.signals[i], signals[i], RISE[i], FADE[i], dt);
        }
        self.signals
            .map(|level| (level * FULL_SWELL * self.energy).min(1.0))
    }

    /// What to multiply the scene's speed by. The picture stands still in silence.
    pub fn pace(&self) -> f32 {
        // Easing never quite arrives, and a picture that only seems still is never idle.
        if self.energy < 0.005 {
            0.0
        } else {
            TOP_SPEED * self.energy
        }
    }
}

fn follow(from: f32, to: f32, rise: f32, fade: f32, dt: f32) -> f32 {
    to + (from - to) * decay(dt, if to > from { rise } else { fade })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn play(song: &mut Loudness, loudness: f32, seconds: f32) -> f32 {
        for _ in 0..(seconds / FRAME) as usize {
            song.step(loudness, FRAME);
        }
        song.energy()
    }

    #[test]
    fn a_chorus_is_livelier_than_the_verse_even_after_a_while() {
        let mut song = Loudness::default();
        let verse = play(&mut song, 0.1, 30.0);
        let chorus = play(&mut song, 0.2, 20.0);
        let breakdown = play(&mut song, 0.05, 15.0);
        assert!((verse - 0.5).abs() < 0.05, "{verse}");
        assert!(chorus > verse + 0.15, "{verse} to {chorus}");
        assert!(breakdown < verse - 0.2, "{verse} to {breakdown}");
    }

    #[test]
    fn a_steady_beat_is_neither_calm_nor_lively() {
        let mut song = Loudness::default();
        for frame in 0..(20.0 / FRAME) as usize {
            // Fades in from nothing, then kicks every half second.
            let kick = decay((frame % 30) as f32 * FRAME, 0.1) * (frame as f32 / 60.0).min(1.0);
            song.step(0.02 + 0.4 * kick, FRAME);
            if frame as f32 * FRAME > 6.0 {
                assert!((0.35..0.7).contains(&song.energy()), "{}", song.energy());
            }
        }
    }

    #[test]
    fn a_song_looks_the_same_at_any_volume() {
        let at = |volume: f32| {
            let mut song = Loudness::default();
            play(&mut song, 0.1 * volume, 20.0);
            play(&mut song, 0.2 * volume, 5.0)
        };
        assert!((at(1.0) - at(0.1)).abs() < 1e-3);
    }

    #[test]
    fn a_short_rest_is_part_of_the_song_and_a_long_one_is_silence() {
        let mut song = Loudness::default();
        play(&mut song, 0.1, 10.0);
        assert!(play(&mut song, 0.0, 0.5) > 0.4);
        assert_eq!(play(&mut song, 0.0, 0.5), 0.0);
    }

    #[test]
    fn a_beat_swells_instead_of_flashing() {
        let mut ambient = Ambient::default();
        let mut previous = 0.0;
        let mut quickest = 0.0_f32;
        for frame in 0..600 {
            // Full on every half second, like the detector's.
            let beat = decay((frame % 30) as f32 * FRAME, 0.16);
            let now = ambient.step(&[0.0, 0.0, 0.0, beat], 0.5, FRAME)[3];
            quickest = quickest.max(now - previous);
            previous = now;
        }
        assert!(quickest < 0.08, "{quickest} in one frame");
        assert!(previous > 0.1, "{previous}");
    }

    #[test]
    fn the_picture_comes_to_a_complete_stop() {
        let mut ambient = Ambient::default();
        for _ in 0..300 {
            ambient.step(&[1.0; SIGNALS], 0.5, FRAME);
        }
        assert!(ambient.pace() > 0.2);
        for _ in 0..(20.0 / FRAME) as usize {
            ambient.step(&[0.0; SIGNALS], 0.0, FRAME);
        }
        assert_eq!(ambient.pace(), 0.0);
    }
}
