//! Splits the sound into narrow bands from low to high, for scenes that show where in the
//! range the music is.

use std::sync::Arc;

use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};

use super::analyzer::decay;

pub const BANDS: usize = 32;

/// One band of the sound. Every value is `0.0..=1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    /// How loud it is.
    pub level: f32,
    /// How sharply it just rose.
    pub hit: f32,
    /// The level without corners, for shapes that should bend and not break.
    pub swell: f32,
}

/// About 43 ms at 48 kHz: long enough to tell low notes apart.
const WINDOW: usize = 2048;
const HOP: usize = 512;

const LOWEST_HZ: f32 = 50.0;
const HIGHEST_HZ: f32 = 10_000.0;
/// Music gets weaker as it gets higher. This evens it out, per doubling of frequency.
const TILT: f32 = 0.5;

const QUIETEST_PEAK: f32 = 0.006;
const PEAK_HALF_LIFE: f32 = 6.0;
/// A band is measured against at least this share of the loudest one, so that an empty band
/// doesn't show its noise.
const SHARE_OF_LOUDEST: f32 = 0.35;

const ATTACK: f32 = 0.012;
const RELEASE: f32 = 0.2;
const SWELL_ATTACK: f32 = 0.04;
const SWELL_RELEASE: f32 = 0.3;
const USUAL: f32 = 0.12;
const HIT_RELEASE: f32 = 0.09;

struct Filter {
    first: usize,
    weights: Vec<f32>,
    gain: f32,
}

impl Filter {
    fn new(band: usize, bin_hz: f32) -> Self {
        let step = (HIGHEST_HZ / LOWEST_HZ).powf(1.0 / (BANDS - 1) as f32);
        let center = LOWEST_HZ * step.powi(band as i32);
        // Low bands are narrower than a bin, so they share the bins around them.
        let reach = (center * (step - 1.0)).max(1.2 * bin_hz);
        let first = (((center - reach) / bin_hz).ceil() as usize).max(1);
        let last = (((center + reach) / bin_hz).floor() as usize).max(first);
        Self {
            first,
            weights: (first..=last)
                .map(|bin| (1.0 - (bin as f32 * bin_hz - center).abs() / reach).max(0.0))
                .collect(),
            gain: (center / LOWEST_HZ).powf(TILT) * 4.0 / WINDOW as f32,
        }
    }

    fn amplitude(&self, spectrum: &[Complex<f32>]) -> f32 {
        let energy: f32 = self
            .weights
            .iter()
            .zip(&spectrum[self.first.min(spectrum.len())..])
            .map(|(weight, bin)| weight * bin.norm_sqr())
            .sum();
        energy.sqrt() * self.gain
    }
}

pub struct BandAnalyzer {
    hop_seconds: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    filters: Vec<Filter>,
    taper: Vec<f32>,
    recent: Vec<f32>,
    write: usize,
    until_hop: usize,
    windowed: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    peaks: [f32; BANDS],
    usual: [f32; BANDS],
    bends: [f32; BANDS],
    bands: [Band; BANDS],
}

impl BandAnalyzer {
    pub fn new(sample_rate: u32) -> Self {
        let fft = RealFftPlanner::new().plan_fft_forward(WINDOW);
        let bin_hz = sample_rate as f32 / WINDOW as f32;
        Self {
            hop_seconds: HOP as f32 / sample_rate as f32,
            filters: (0..BANDS).map(|band| Filter::new(band, bin_hz)).collect(),
            taper: (0..WINDOW)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos())
                .collect(),
            recent: vec![0.0; WINDOW],
            write: 0,
            until_hop: HOP,
            windowed: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            peaks: [QUIETEST_PEAK; BANDS],
            usual: [0.0; BANDS],
            bends: [0.0; BANDS],
            bands: [Band::default(); BANDS],
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        for &sample in samples {
            self.recent[self.write] = if sample.is_finite() { sample } else { 0.0 };
            self.write = (self.write + 1) % WINDOW;
            self.until_hop -= 1;
            if self.until_hop == 0 {
                self.until_hop = HOP;
                self.analyze();
            }
        }
    }

    /// From the lowest band to the highest.
    pub fn bands(&self) -> &[Band; BANDS] {
        &self.bands
    }

    fn analyze(&mut self) {
        for (i, out) in self.windowed.iter_mut().enumerate() {
            *out = self.recent[(self.write + i) % WINDOW] * self.taper[i];
        }
        self.fft
            .process_with_scratch(&mut self.windowed, &mut self.spectrum, &mut self.scratch)
            .expect("the buffers come from the same plan");

        let dt = self.hop_seconds;
        let amplitudes: [f32; BANDS] =
            std::array::from_fn(|i| self.filters[i].amplitude(&self.spectrum));
        for (peak, amplitude) in self.peaks.iter_mut().zip(amplitudes) {
            *peak = (*peak * 0.5_f32.powf(dt / PEAK_HALF_LIFE))
                .max(amplitude)
                .max(QUIETEST_PEAK);
        }
        let loudest = self.peaks.iter().copied().fold(0.0, f32::max);
        for (i, band) in self.bands.iter_mut().enumerate() {
            let heard = amplitudes[i] / self.peaks[i].max(SHARE_OF_LOUDEST * loudest);
            let tau = if heard > band.level { ATTACK } else { RELEASE };
            band.level = heard + (band.level - heard) * decay(dt, tau);
            let bend = &mut self.bends[i];
            let tau = if band.level > *bend {
                SWELL_ATTACK
            } else {
                SWELL_RELEASE
            };
            *bend = band.level + (*bend - band.level) * decay(dt, tau);
            // Following twice is what rounds off the start of the rise.
            band.swell = *bend + (band.swell - *bend) * decay(dt, SWELL_ATTACK);
            let rise = (1.5 * (heard - self.usual[i]) - 0.15).clamp(0.0, 1.0);
            band.hit = rise.max(band.hit * decay(dt, HIT_RELEASE));
            self.usual[i] = heard + (self.usual[i] - heard) * decay(dt, USUAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| 0.3 * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin())
            .collect()
    }

    fn loudest(bands: &[Band; BANDS]) -> usize {
        (0..BANDS)
            .max_by(|&a, &b| bands[a].level.total_cmp(&bands[b].level))
            .unwrap()
    }

    #[test]
    fn higher_notes_land_in_higher_bands() {
        let found = [60.0, 220.0, 440.0, 880.0, 3_000.0, 9_000.0].map(|hz| {
            let mut analyzer = BandAnalyzer::new(RATE);
            analyzer.push(&sine(hz, 0.4));
            loudest(analyzer.bands())
        });
        assert!(found.is_sorted_by(|a, b| a < b), "{found:?}");
    }

    #[test]
    fn a_held_note_stays_loud_but_hits_only_once() {
        let mut analyzer = BandAnalyzer::new(RATE);
        analyzer.push(&vec![0.0; RATE as usize / 10]);
        let note = sine(440.0, 1.5);
        let (start, rest) = note.split_at(RATE as usize / 20);
        analyzer.push(start);
        let band = loudest(analyzer.bands());
        assert!(analyzer.bands()[band].hit > 0.5);
        analyzer.push(rest);
        let held = analyzer.bands()[band];
        assert!(held.level > 0.8 && held.hit < 0.05, "{held:?}");
    }

    #[test]
    fn silence_is_empty() {
        let mut analyzer = BandAnalyzer::new(RATE);
        analyzer.push(&sine(440.0, 0.5));
        analyzer.push(&vec![0.0; 3 * RATE as usize]);
        assert!(analyzer.bands().iter().all(|band| band.level < 0.01));
    }
}
