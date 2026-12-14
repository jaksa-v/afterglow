//! Captures what this Mac is playing, whichever app plays it and whichever output it goes to.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{DeviceId, ErrorKind, Stream};
use rune::{AudioInputConfig, AudioInputFeeder, AudioInputStream};

use super::SAMPLE_RATE;

const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The sound arrives as [`SAMPLE_RATE`] mono, like a microphone's. Capture stops on drop.
pub struct SystemAudio {
    pub samples: AudioInputStream,
    failed: Arc<AtomicBool>,
    _running: Sender<()>,
}

impl SystemAudio {
    pub fn open() -> Option<Self> {
        let config = AudioInputConfig::new(SAMPLE_RATE, 1);
        let (samples, feeder) = AudioInputStream::open_synthetic(config).ok()?;
        let failed = Arc::new(AtomicBool::new(false));
        let (running, stopped) = mpsc::channel();

        // Opening a capture can take longer than a frame, so it never happens on the UI thread.
        let reports = failed.clone();
        std::thread::Builder::new()
            .name("system-audio".into())
            .spawn(move || {
                let mut capture: Option<Capture> = None;
                loop {
                    // A capture is tied to one output, so follow the Mac to its new one.
                    if capture.as_ref().is_none_or(Capture::is_outdated) {
                        drop(capture.take());
                        capture = Capture::open(&feeder)
                            .inspect_err(|error| eprintln!("afterglow: system audio: {error}"))
                            .ok();
                        reports.store(capture.is_none(), Ordering::Relaxed);
                    }
                    if stopped.recv_timeout(CHECK_EVERY) == Err(RecvTimeoutError::Disconnected) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            samples,
            failed,
            _running: running,
        })
    }

    /// Whether the current output can't be captured. It is tried again every second.
    pub fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

struct Capture {
    output: DeviceId,
    broken: Arc<AtomicBool>,
    _stream: Stream,
}

impl Capture {
    fn open(feeder: &AudioInputFeeder) -> Result<Self, cpal::Error> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(ErrorKind::DeviceNotAvailable)?;
        let output = device.id()?;
        // The output's own format: asking for another would change how the Mac plays sound.
        let config = device.default_output_config()?.config();

        let mut to_mono = ToMono::new(config.channels, config.sample_rate);
        let mut mono = Vec::with_capacity(8_192);
        let feeder = feeder.clone();
        let broken = Arc::new(AtomicBool::new(false));
        let breaks = broken.clone();
        let stream = device.build_loopback_stream::<f32, _, _>(
            config,
            move |samples, _| {
                mono.clear();
                to_mono.convert(samples, &mut mono);
                feeder.push_samples(&mono);
            },
            move |error| {
                if !matches!(error.kind(), ErrorKind::RealtimeDenied) {
                    breaks.store(true, Ordering::Relaxed);
                }
            },
            None,
        )?;
        stream.start()?;
        Ok(Self {
            output,
            broken,
            _stream: stream,
        })
    }

    fn is_outdated(&self) -> bool {
        let output = cpal::default_host()
            .default_output_device()
            .and_then(|device| device.id().ok());
        self.broken.load(Ordering::Relaxed) || output.as_ref() != Some(&self.output)
    }
}

/// Mixes interleaved channels down to one, and averages or repeats frames to reach
/// [`SAMPLE_RATE`]. That is plain for listening, but plenty for measuring levels.
struct ToMono {
    channels: usize,
    /// How much of an output sample one input frame covers.
    share: f64,
    filled: f64,
    sum: f64,
}

impl ToMono {
    fn new(channels: u16, rate: u32) -> Self {
        Self {
            channels: usize::from(channels.max(1)),
            share: f64::from(SAMPLE_RATE) / f64::from(rate.max(1)),
            filled: 0.0,
            sum: 0.0,
        }
    }

    fn convert(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        for frame in samples.chunks_exact(self.channels) {
            let value = f64::from(frame.iter().sum::<f32>()) / self.channels as f64;
            let mut left = self.share;
            while self.filled + left >= 1.0 {
                let used = 1.0 - self.filled;
                out.push((self.sum + value * used) as f32);
                left -= used;
                (self.filled, self.sum) = (0.0, 0.0);
            }
            self.filled += left;
            self.sum += value * left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analyzer::Analyzer;

    fn mono(channels: u16, rate: u32, samples: &[f32]) -> Vec<f32> {
        let mut to_mono = ToMono::new(channels, rate);
        let mut out = Vec::new();
        for block in samples.chunks(512 * usize::from(channels)) {
            to_mono.convert(block, &mut out);
        }
        out
    }

    #[test]
    fn channels_are_mixed_evenly() {
        assert_eq!(
            mono(2, SAMPLE_RATE, &[1.0, 0.0, 0.5, 0.5, -1.0, 1.0]),
            [0.5, 0.5, 0.0]
        );
    }

    #[test]
    fn every_output_rate_is_heard_at_the_right_pitch_and_length() {
        for rate in [16_000, 44_100, 48_000, 88_200, 96_000, 192_000] {
            for (band, hz) in [(0, 80.0), (1, 800.0), (2, 6_000.0)] {
                let stereo: Vec<f32> = (0..rate)
                    .flat_map(|i| {
                        let at = i as f32 / rate as f32;
                        [0.3 * (std::f32::consts::TAU * hz * at).sin(); 2]
                    })
                    .collect();
                let heard = mono(2, rate, &stereo);
                assert!(
                    heard.len().abs_diff(SAMPLE_RATE as usize) <= 1,
                    "{rate} Hz gave {} samples",
                    heard.len()
                );
                let mut analyzer = Analyzer::new(SAMPLE_RATE);
                analyzer.push(&heard);
                let signals = analyzer.signals();
                assert!(signals[band] > 0.9, "{hz} Hz at {rate} Hz: {signals:?}");
            }
        }
    }
}
