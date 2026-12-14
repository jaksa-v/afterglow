//! A silent stand-in for a band: a kick, an offbeat hat and a slow chord at 120 BPM. It lets
//! you try scenes without a microphone, and makes tests and snapshots repeatable.

use std::f32::consts::TAU;

use super::SAMPLE_RATE;

const BEAT: f32 = 0.5;
const CHORDS: [[f32; 3]; 4] = [
    [220.0, 261.6, 329.6],
    [174.6, 220.0, 261.6],
    [261.6, 329.6, 392.0],
    [196.0, 246.9, 293.7],
];

#[derive(Default)]
pub struct DemoBeat {
    sample: u64,
    owed: f32,
    previous_noise: f32,
    seed: u32,
}

impl DemoBeat {
    /// Writes the samples that belong to the next `dt` seconds.
    pub fn advance(&mut self, dt: f32, out: &mut Vec<f32>) {
        self.owed += dt * SAMPLE_RATE as f32;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            out.push(self.next_sample());
        }
    }

    fn next_sample(&mut self) -> f32 {
        // Every chord repeats after 8 seconds, so the clock can too without losing precision.
        let t = (self.sample % (8 * u64::from(SAMPLE_RATE))) as f32 / SAMPLE_RATE as f32;
        self.sample += 1;

        let since_kick = t % BEAT;
        let pitch_sweep = 0.9 * (1.0 - (-since_kick / 0.03).exp());
        let kick = (TAU * 50.0 * since_kick + pitch_sweep * TAU).sin() * (-since_kick / 0.11).exp();

        let since_hat = (t + BEAT / 2.0) % BEAT;
        let noise = self.noise();
        let hiss = noise - self.previous_noise;
        self.previous_noise = noise;
        let hat = hiss * (-since_hat / 0.035).exp();

        let bar = t / (4.0 * BEAT);
        let swell = (std::f32::consts::PI * bar.fract()).sin();
        let chord: f32 = CHORDS[bar as usize % CHORDS.len()]
            .iter()
            .map(|hz| (TAU * hz * t).sin() + 0.5 * (TAU * 2.0 * hz * t).sin())
            .sum();

        0.6 * kick + 0.12 * hat + 0.05 * swell * chord
    }

    fn noise(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::analyzer::Analyzer;
    use super::*;

    #[test]
    fn it_exercises_all_four_signals() {
        let (mut demo, mut analyzer) = (DemoBeat::default(), Analyzer::new(SAMPLE_RATE));
        let (mut lowest, mut highest) = ([1.0_f32; 4], [0.0_f32; 4]);
        let mut samples = Vec::new();
        for frame in 0..600 {
            samples.clear();
            demo.advance(1.0 / 120.0, &mut samples);
            analyzer.push(&samples);
            if frame > 240 {
                for (i, level) in analyzer.signals().into_iter().enumerate() {
                    lowest[i] = lowest[i].min(level);
                    highest[i] = highest[i].max(level);
                }
            }
        }
        for i in 0..4 {
            assert!(
                highest[i] > 0.7 && lowest[i] < 0.25,
                "signal {i}: {lowest:?} to {highest:?}"
            );
        }
    }
}
