//! Where sound comes from: this Mac, a microphone or audio interface, or the built-in demo beat.

pub mod analyzer;
pub mod bands;
mod demo;
mod system;

use demo::DemoBeat;
use rune::{AudioInputConfig, AudioInputStream, MicPermission, Recorder};
use serde::{Deserialize, Serialize};
use system::SystemAudio;

pub const SAMPLE_RATE: u32 = 48_000;

const RETRY_EVERY: f32 = 1.0;
/// Digital silence for this long means nothing is reaching us, not a pause in the music.
const SILENT_AFTER: f32 = 3.0;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// Setups saved before this existed named the default `DefaultInput`.
    #[default]
    #[serde(alias = "DefaultInput")]
    SystemAudio,
    Microphone,
    Device {
        id: String,
        name: String,
    },
    DemoBeat,
}

/// Why no sound is arriving, when that needs the performer's attention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    PermissionDenied,
    Unavailable(String),
    Silent,
    /// macOS gives silence, not an error, when it withholds the Mac's sound.
    NothingPlaying,
}

/// Reads samples from the chosen [`Source`], and reopens a device that went away.
pub struct Input {
    source: Source,
    feed: Feed,
    asked: bool,
    until_retry: f32,
    silent_for: f32,
    /// Whether this source ever gave sound, which proves that macOS allows it.
    heard: bool,
    buffer: Vec<f32>,
}

enum Feed {
    Waiting(Option<Problem>),
    Live(AudioInputStream),
    System(SystemAudio),
    Demo(DemoBeat),
}

impl Input {
    pub fn new(source: Source) -> Self {
        let feed = match source {
            Source::DemoBeat => Feed::Demo(DemoBeat::default()),
            _ => Feed::Waiting(None),
        };
        Self {
            source,
            feed,
            asked: false,
            until_retry: 0.0,
            silent_for: 0.0,
            heard: false,
            buffer: Vec::new(),
        }
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    pub fn problem(&self) -> Option<Problem> {
        match &self.feed {
            Feed::Waiting(problem) => problem.clone(),
            Feed::System(system) if system.has_failed() => Some(self.unavailable()),
            Feed::System(_) if !self.heard && self.silent_for > SILENT_AFTER => {
                Some(Problem::NothingPlaying)
            }
            Feed::Live(_) if self.silent_for > SILENT_AFTER => Some(Problem::Silent),
            _ => None,
        }
    }

    /// The samples that arrived since the last call, `dt` seconds ago.
    pub fn read(&mut self, dt: f32) -> &[f32] {
        self.buffer.clear();
        if let Feed::Live(stream) = &self.feed
            && !stream.is_running()
        {
            self.feed = Feed::Waiting(Some(self.unavailable()));
            self.until_retry = RETRY_EVERY;
        }
        match &mut self.feed {
            Feed::Demo(demo) => demo.advance(dt, &mut self.buffer),
            Feed::Live(stream)
            | Feed::System(SystemAudio {
                samples: stream, ..
            }) => {
                self.buffer.resize(stream.available_samples(), 0.0);
                let read = stream.try_read_samples(&mut self.buffer);
                self.buffer.truncate(read);
                let heard = self.buffer.iter().any(|&sample| sample != 0.0);
                self.silent_for = if heard { 0.0 } else { self.silent_for + dt };
                self.heard |= heard;
            }
            Feed::Waiting(_) => {
                self.until_retry -= dt;
                if self.until_retry <= 0.0 {
                    self.until_retry = RETRY_EVERY;
                    self.open();
                }
            }
        }
        &self.buffer
    }

    fn open(&mut self) {
        // Tests and snapshots must never capture real sound.
        if cfg!(test) || rune::is_headless() {
            return;
        }
        if self.source == Source::SystemAudio {
            self.silent_for = 0.0;
            self.feed = match SystemAudio::open() {
                Some(system) => Feed::System(system),
                None => Feed::Waiting(Some(self.unavailable())),
            };
            return;
        }
        match Recorder::permission() {
            MicPermission::Granted => {}
            MicPermission::Undetermined => {
                if !self.asked {
                    self.asked = true;
                    Recorder::request_permission(|_| {});
                }
                return;
            }
            _ => {
                self.feed = Feed::Waiting(Some(Problem::PermissionDenied));
                return;
            }
        }
        let mut config = AudioInputConfig::new(SAMPLE_RATE, 1);
        if let Source::Device { id, .. } = &self.source {
            config = config.device_id(id);
        }
        self.silent_for = 0.0;
        self.feed = match AudioInputStream::open(config) {
            Ok(stream) => Feed::Live(stream),
            Err(_) => Feed::Waiting(Some(self.unavailable())),
        };
    }

    fn unavailable(&self) -> Problem {
        Problem::Unavailable(match &self.source {
            Source::Device { name, .. } => name.clone(),
            Source::SystemAudio => "This Mac's sound".into(),
            _ => "The default microphone".into(),
        })
    }
}
