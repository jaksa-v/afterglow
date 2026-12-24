//! What was heard over the last few seconds, as a picture the shaders can read. It lets a sound
//! enter a scene in one place and travel through it, instead of moving everything at once.

use rune::{Live, Pixels};

use crate::audio::bands::{BANDS, Band};
use crate::scenes::PHASE_LOOP;

/// How many columns pass per phase loop: 60 a second at a phase speed of 1. `common.wgsl` has the
/// same number.
const COLUMNS_PER_LOOP: f32 = 7560.0;
/// How many columns are kept.
const COLUMNS: usize = 256;
const CHANNELS: usize = 4;
const ROW: usize = COLUMNS * CHANNELS;

/// The newest column is on the left and the lowest band at the top. Red is a band's level,
/// green its hit and blue its swell.
pub struct History {
    pixels: Pixels,
    rgba: Vec<u8>,
    column: usize,
    latest: [Band; BANDS],
    /// How far the phase is past the newest column, `0.0..1.0`, so that travel is smooth.
    pub past: Live<f32>,
}

impl Default for History {
    fn default() -> Self {
        let rgba = [0, 0, 0, 255].repeat(COLUMNS * BANDS);
        Self {
            pixels: Pixels::from_rgba(COLUMNS as u32, BANDS as u32, rgba.clone()),
            rgba,
            column: 0,
            latest: [Band::default(); BANDS],
            past: Live::new(0.0),
        }
    }
}

impl History {
    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    /// Moves on to `phase`. The columns go by phase and not by time, so a scene's speed control
    /// also sets how fast sounds travel through it.
    pub fn step(&mut self, phase: f32, bands: &[Band; BANDS]) {
        let per_loop = COLUMNS_PER_LOOP as usize;
        let travelled = phase / PHASE_LOOP * COLUMNS_PER_LOOP;
        self.past.set(travelled.fract());
        let column = travelled as usize % per_loop;
        let new = ((column + per_loop - self.column) % per_loop).min(COLUMNS);
        self.column = column;
        if new == 0 {
            return;
        }
        let before = std::mem::replace(&mut self.latest, *bands);
        let rows = self.rgba.as_chunks_mut::<ROW>().0;
        for ((row, from), to) in rows.iter_mut().zip(before).zip(bands) {
            row.copy_within(..ROW - new * CHANNELS, new * CHANNELS);
            let columns = row[..new * CHANNELS].as_chunks_mut::<CHANNELS>().0;
            for (i, pixel) in columns.iter_mut().enumerate() {
                // A fast scene passes several columns per frame. Without a slope between them,
                // the shapes would come out as stairs.
                let t = i as f32 / new as f32;
                *pixel = [
                    byte(to.level + (from.level - to.level) * t),
                    byte(to.hit + (from.hit - to.hit) * t),
                    byte(to.swell + (from.swell - to.swell) * t),
                    255,
                ];
            }
        }
        self.pixels
            .set(COLUMNS as u32, BANDS as u32, self.rgba.clone());
    }

    #[cfg(test)]
    pub fn level(&self, column: usize, band: usize) -> u8 {
        self.rgba[band * ROW + column * CHANNELS]
    }
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN: f32 = PHASE_LOOP / COLUMNS_PER_LOOP;

    fn loud() -> [Band; BANDS] {
        [Band {
            level: 1.0,
            hit: 1.0,
            swell: 1.0,
        }; BANDS]
    }

    #[test]
    fn a_sound_moves_away_from_the_newest_column() {
        let mut history = History::default();
        history.step(1.5 * COLUMN, &loud());
        assert_eq!(history.level(0, 3), 255);
        history.step(11.5 * COLUMN, &[Band::default(); BANDS]);
        assert_eq!(history.level(0, 3), 0);
        // On the way there it fades from the one to the other.
        assert_eq!(history.level(5, 3), 128);
        assert_eq!(history.level(10, 3), 255);
        assert_eq!(history.level(11, 3), 0);
    }

    #[test]
    fn the_phase_can_wrap() {
        let mut history = History::default();
        history.step(PHASE_LOOP - 1.5 * COLUMN, &[Band::default(); BANDS]);
        history.step(1.5 * COLUMN, &loud());
        assert_eq!(history.level(0, 0), 255);
        assert_eq!(history.level(2, 0), 85);
        assert_eq!(history.level(3, 0), 0);
    }
}
