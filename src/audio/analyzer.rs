//! Turns mono samples into the four signals that drive the visuals.

use std::sync::Arc;

use crate::ambient::Loudness;
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};

pub const SIGNALS: usize = 4;
pub const SIGNAL_NAMES: [&str; SIGNALS] = ["Bass", "Mids", "Highs", "Beat"];

/// Bass, mids, highs and beat, each `0.0..=1.0`.
pub type Signals = [f32; SIGNALS];

/// About 21 ms at 48 kHz: short enough to feel immediate, long enough to separate the bass.
const WINDOW: usize = 1024;
const HOP: usize = 256;

const BANDS_HZ: [(f32, f32); 3] = [(35.0, 170.0), (250.0, 2_000.0), (4_000.0, 12_000.0)];

/// How much each band counts towards the loudness. Highs measure low but sound loud, and they
/// are often what a chorus adds.
const LOUDNESS: [f32; 3] = [0.5, 1.0, 3.0];

/// Amplitudes under the gate are room noise.
const GATE: f32 = 0.001;
/// Automatic gain never amplifies a quiet room up to full level.
const QUIETEST_PEAK: f32 = 0.006;
const PEAK_HALF_LIFE: f32 = 5.0;
const LEVEL_RELEASE: f32 = 0.06;

const BEAT_RELEASE: f32 = 0.16;
const BEAT_GAP: f32 = 0.2;
/// Consecutive windows overlap, so a hit takes a few hops to show its full rise.
const RISE_HOPS: usize = 3;

pub struct Analyzer {
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    taper: Vec<f32>,
    recent: Vec<f32>,
    write: usize,
    until_hop: usize,
    windowed: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    peaks: [f32; 3],
    beat: BeatDetector,
    signals: Signals,
    loudness: Loudness,
}

impl Analyzer {
    pub fn new(sample_rate: u32) -> Self {
        let fft = RealFftPlanner::new().plan_fft_forward(WINDOW);
        let taper = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos())
            .collect();
        Self {
            sample_rate: sample_rate as f32,
            taper,
            recent: vec![0.0; WINDOW],
            write: 0,
            until_hop: HOP,
            windowed: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            peaks: [QUIETEST_PEAK; 3],
            beat: BeatDetector::default(),
            signals: [0.0; SIGNALS],
            loudness: Loudness::default(),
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

    pub fn signals(&self) -> Signals {
        self.signals
    }

    /// How intense the song is right now, `0.0..=1.0`, and 0 in silence.
    pub fn energy(&self) -> f32 {
        self.loudness.energy()
    }

    fn analyze(&mut self) {
        for (i, out) in self.windowed.iter_mut().enumerate() {
            *out = self.recent[(self.write + i) % WINDOW] * self.taper[i];
        }
        self.fft
            .process_with_scratch(&mut self.windowed, &mut self.spectrum, &mut self.scratch)
            .expect("the buffers come from the same plan");

        let dt = HOP as f32 / self.sample_rate;
        let mut bass = 0.0;
        let mut loudness = 0.0;
        for (band, &range) in BANDS_HZ.iter().enumerate() {
            let amplitude = (self.amplitude(range) - GATE).max(0.0);
            loudness += LOUDNESS[band] * amplitude;
            self.peaks[band] = (self.peaks[band] * 0.5_f32.powf(dt / PEAK_HALF_LIFE))
                .max(amplitude)
                .max(QUIETEST_PEAK);
            // The curve widens the gap between loud and quiet, so hits read as hits.
            let level = (amplitude / self.peaks[band]).powf(1.4);
            self.signals[band] = level.max(self.signals[band] * decay(dt, LEVEL_RELEASE));
            if band == 0 {
                bass = amplitude;
            }
        }
        self.signals[3] = self.beat.step(bass, self.peaks[0], dt);
        self.loudness.step(loudness, dt);
    }

    /// The level of a frequency range, where a full-scale sine is about 1.
    fn amplitude(&self, (low, high): (f32, f32)) -> f32 {
        let bin_hz = self.sample_rate / WINDOW as f32;
        let first = ((low / bin_hz).round() as usize).max(1);
        let last = ((high / bin_hz).round() as usize).min(self.spectrum.len() - 1);
        if first > last {
            return 0.0;
        }
        let energy: f32 = self.spectrum[first..=last]
            .iter()
            .map(Complex::norm_sqr)
            .sum();
        energy.sqrt() * 4.0 / WINDOW as f32
    }
}

/// Jumps to 1 when the bass rises sharply, then fades.
#[derive(Default)]
struct BeatDetector {
    earlier: [f32; RISE_HOPS],
    usual_rise: f32,
    since_beat: f32,
    level: f32,
}

impl BeatDetector {
    fn step(&mut self, bass: f32, peak: f32, dt: f32) -> f32 {
        let rise = (bass - self.earlier[0]).max(0.0);
        self.earlier.rotate_left(1);
        self.earlier[RISE_HOPS - 1] = bass;

        self.since_beat += dt;
        self.level *= decay(dt, BEAT_RELEASE);
        if rise > 0.3 * peak && rise > 2.0 * self.usual_rise && self.since_beat > BEAT_GAP {
            self.since_beat = 0.0;
            self.level = 1.0;
        }
        self.usual_rise += (rise - self.usual_rise) * (1.0 - decay(dt, 0.5));
        self.level
    }
}

/// How much of a value is left after `dt` when it fades with the time constant `tau`.
pub fn decay(dt: f32, tau: f32) -> f32 {
    if tau <= 0.0 { 0.0 } else { (-dt / tau).exp() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| amplitude * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin())
            .collect()
    }

    /// The times a beat starts, reading the signal every 10 ms.
    fn beats(samples: &[f32]) -> Vec<f32> {
        let mut analyzer = Analyzer::new(RATE);
        let mut previous = 0.0;
        let mut found = Vec::new();
        for (i, chunk) in samples.chunks(480).enumerate() {
            analyzer.push(chunk);
            let beat = analyzer.signals()[3];
            if beat > previous + 0.3 {
                found.push(i as f32 * 0.01);
            }
            previous = beat;
        }
        found
    }

    #[test]
    fn each_band_hears_its_own_frequencies() {
        for (band, hz) in [(0, 80.0), (1, 800.0), (2, 8_000.0)] {
            let mut analyzer = Analyzer::new(RATE);
            analyzer.push(&sine(hz, 0.3, 0.5));
            let signals = analyzer.signals();
            assert!(signals[band] > 0.9, "{hz} Hz: {signals:?}");
            for other in (0..3).filter(|&other| other != band) {
                assert!(signals[other] < 0.1, "{hz} Hz leaks: {signals:?}");
            }
        }
    }

    #[test]
    fn quiet_music_reaches_the_same_level_as_loud_music() {
        let level = |amplitude| {
            let mut analyzer = Analyzer::new(RATE);
            analyzer.push(&sine(800.0, amplitude, 0.5));
            analyzer.signals()[1]
        };
        assert!((level(0.02) - level(0.8)).abs() < 0.05);
    }

    #[test]
    fn silence_and_room_noise_stay_dark() {
        let mut analyzer = Analyzer::new(RATE);
        analyzer.push(&vec![0.0; RATE as usize]);
        assert_eq!(analyzer.signals(), [0.0; SIGNALS]);
        analyzer.push(&sine(800.0, 0.0008, 0.5));
        assert!(analyzer.signals().iter().all(|&level| level < 0.05));
    }

    #[test]
    fn levels_fall_when_the_sound_stops() {
        let mut analyzer = Analyzer::new(RATE);
        analyzer.push(&sine(80.0, 0.5, 0.5));
        analyzer.push(&vec![0.0; RATE as usize / 2]);
        assert!(analyzer.signals().iter().all(|&level| level < 0.01));
    }

    #[test]
    fn every_kick_is_one_beat() {
        let kick = |samples: &mut Vec<f32>| {
            samples.extend(
                sine(60.0, 0.6, 0.5)
                    .iter()
                    .enumerate()
                    .map(|(i, s)| s * (-(i as f32) / RATE as f32 / 0.09).exp()),
            );
        };
        let mut samples = vec![0.0; RATE as usize / 2];
        (0..6).for_each(|_| kick(&mut samples));

        let found = beats(&samples);
        assert_eq!(found.len(), 6, "{found:?}");
        for (i, at) in found.iter().enumerate() {
            let played = 0.5 + i as f32 * 0.5;
            assert!(
                (at - played).abs() < 0.04,
                "kick at {played} s seen at {at} s"
            );
        }
    }

    #[test]
    fn a_held_bass_note_is_not_a_stream_of_beats() {
        assert!(beats(&sine(60.0, 0.5, 3.0)).len() <= 1);
    }

    #[test]
    fn broken_samples_do_not_stick() {
        let mut analyzer = Analyzer::new(RATE);
        analyzer.push(&[f32::NAN, f32::INFINITY, 0.1]);
        analyzer.push(&sine(80.0, 0.3, 0.5));
        assert!(analyzer.signals().iter().all(|level| level.is_finite()));
        assert!(analyzer.signals()[0] > 0.9);
    }
}
