//! The app's state, and the loop that turns sound into movement once per frame.

use std::collections::BTreeMap;

use rune::prefs::Prefs;
use rune::{AudioInputDevice, Key, KeyEvent, Live, Tx, list_audio_input_devices};
use rune_kit::SelectState;
use serde::{Deserialize, Serialize};

use crate::audio::analyzer::{Analyzer, SIGNALS};
use crate::audio::bands::BandAnalyzer;
use crate::audio::{Input, Problem, SAMPLE_RATE, Source};
use crate::history::History;
use crate::routing::{Patch, Route, Router};
use crate::scenes::{self, CONTROLS, PHASE_LOOP, SCENES};

pub const APP_ID: &str = "dev.afterglow.app";
const SETUP: &str = "setup";
const SAVE_AFTER: f32 = 0.5;
/// After a stall or a hidden window, carry on from here instead of racing to catch up.
const LONGEST_STEP: f64 = 0.1;
/// A signal over this is music, not the noise of a quiet room.
const HEARD: f32 = 0.1;
/// The screen stays on this long after the music, so a gap between songs doesn't turn it off.
const AWAKE_AFTER_SOUND: f32 = 60.0;

/// Values that change every frame. The view binds to them once and is not rebuilt.
pub struct Stage {
    pub signals: [Live<f32>; SIGNALS],
    pub values: [Live<f32>; CONTROLS],
    pub phase: Live<f32>,
    pub controls: Live<[f32; CONTROLS]>,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            signals: std::array::from_fn(|_| Live::new(0.0)),
            values: std::array::from_fn(|_| Live::new(0.0)),
            phase: Live::new(0.0),
            controls: Live::new([0.0; CONTROLS]),
        }
    }
}

/// What is kept between launches. Scenes go by name, so patches stay with their scenes when the
/// list changes.
#[derive(Default, Serialize, Deserialize)]
struct Setup {
    scene: String,
    patches: BTreeMap<String, Patch>,
    source: Source,
}

/// Setups were saved this way when there were three scenes, kept by position.
#[derive(Deserialize)]
struct NumberedSetup {
    scene: usize,
    patches: [Patch; 3],
    source: Source,
}

impl From<NumberedSetup> for Setup {
    fn from(old: NumberedSetup) -> Self {
        const NAMES: [&str; 3] = ["Ink", "Halo", "Tunnel"];
        Self {
            scene: NAMES.get(old.scene).copied().unwrap_or_default().into(),
            patches: NAMES
                .map(String::from)
                .into_iter()
                .zip(old.patches)
                .collect(),
            source: old.source,
        }
    }
}

impl Setup {
    fn load(prefs: &Prefs) -> Option<Self> {
        prefs
            .get::<Self>(SETUP)
            .or_else(|| prefs.get::<NumberedSetup>(SETUP).map(Self::from))
    }
}

pub struct State {
    pub scene: usize,
    pub patches: [Patch; SCENES],
    pub controls_shown: bool,
    pub problem: Option<Problem>,
    /// How long ago there was sound, if there was any since the launch.
    pub since_sound: Option<f32>,
    pub awake: bool,
    pub devices: Vec<AudioInputDevice>,
    pub source_menu: SelectState,
    pub stage: Stage,
    pub history: History,
    input: Input,
    analyzer: Analyzer,
    bands: BandAnalyzer,
    router: Router,
    phase: f32,
    last_frame: Option<f64>,
    prefs: Prefs,
    save_in: Option<f32>,
}

impl State {
    pub fn new(prefs: Prefs) -> Self {
        let saved = Setup::load(&prefs);
        // Only a first launch needs to show what there is to play with.
        let controls_shown = saved.is_none();
        let setup = saved.unwrap_or_default();
        Self {
            scene: scenes::ALL
                .iter()
                .position(|scene| scene.name == setup.scene)
                .unwrap_or(0),
            patches: std::array::from_fn(|i| {
                let scene = &scenes::ALL[i];
                setup
                    .patches
                    .get(scene.name)
                    .copied()
                    .unwrap_or(scene.patch)
            }),
            controls_shown,
            problem: None,
            since_sound: None,
            awake: false,
            devices: Vec::new(),
            source_menu: SelectState::default(),
            stage: Stage::default(),
            history: History::default(),
            input: Input::new(setup.source),
            analyzer: Analyzer::new(SAMPLE_RATE),
            bands: BandAnalyzer::new(SAMPLE_RATE),
            router: Router::default(),
            phase: 0.0,
            last_frame: None,
            prefs,
            save_in: None,
        }
    }

    pub fn source(&self) -> &Source {
        self.input.source()
    }

    pub fn patch(&self) -> &Patch {
        &self.patches[self.scene]
    }

    pub fn edit(&mut self, control: usize, change: impl FnOnce(&mut Route)) {
        change(&mut self.patches[self.scene][control]);
        self.save_soon();
    }

    pub fn choose_scene(&mut self, scene: usize) {
        self.scene = scene;
        self.save_soon();
    }

    pub fn reset_scene(&mut self) {
        self.patches[self.scene] = scenes::ALL[self.scene].patch;
        self.save_soon();
    }

    pub fn choose_source(&mut self, source: Source) {
        if source != *self.input.source() {
            self.input = Input::new(source);
            self.analyzer = Analyzer::new(SAMPLE_RATE);
            self.bands = BandAnalyzer::new(SAMPLE_RATE);
            self.save_soon();
        }
    }

    pub fn refresh_devices(&mut self) {
        self.devices = list_audio_input_devices();
    }

    fn save_soon(&mut self) {
        self.save_in = Some(SAVE_AFTER);
    }

    pub fn save(&mut self) {
        self.save_in = None;
        let setup = Setup {
            scene: scenes::ALL[self.scene].name.into(),
            patches: scenes::ALL
                .iter()
                .map(|scene| scene.name.into())
                .zip(self.patches)
                .collect(),
            source: self.input.source().clone(),
        };
        if let Err(error) = self.prefs.set(SETUP, &setup) {
            eprintln!("afterglow: could not save the setup: {error:?}");
        }
    }

    fn step(&mut self, dt: f32) {
        let samples = self.input.read(dt);
        // The signals only move on with new samples, so without any they say nothing.
        let listening = !samples.is_empty();
        self.analyzer.push(samples);
        self.bands.push(samples);
        let signals = self.analyzer.signals();
        if listening && signals.iter().any(|&level| level > HEARD) {
            self.since_sound = Some(0.0);
        } else if let Some(since) = &mut self.since_sound {
            *since += dt;
        }
        let values = self.router.step(&self.patches[self.scene], &signals, dt);
        self.phase = (self.phase + scenes::ALL[self.scene].speed(values[0]) * dt) % PHASE_LOOP;

        if scenes::ALL[self.scene].remembers {
            self.history.step(self.phase, self.bands.bands());
        }

        for (live, level) in self.stage.signals.iter().zip(signals) {
            live.set(level);
        }
        for (live, value) in self.stage.values.iter().zip(values) {
            live.set(value);
        }
        self.stage.phase.set(self.phase);
        self.stage.controls.set(values);

        if let Some(left) = &mut self.save_in {
            *left -= dt;
            if *left <= 0.0 {
                self.save();
            }
        }
    }
}

/// Runs at the start of every frame. Only a change of problem, or the first sound, needs the
/// view rebuilt.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let heard = s.since_sound.is_some();
    let elapsed = s.last_frame.replace(now).map_or(0.0, |last| now - last);
    s.step(elapsed.clamp(0.0, LONGEST_STEP) as f32);
    // The screen must not go dark in the middle of a set, but may when the music is over.
    let awake = s.since_sound.is_some_and(|since| since < AWAKE_AFTER_SOUND);
    if awake != s.awake {
        s.awake = awake;
        tx.set_keep_awake(awake);
    }
    let problem = s.input.problem();
    let changed = problem != s.problem || heard != s.since_sound.is_some();
    s.problem = problem;
    changed
}

pub fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    match &event.key {
        Key::Text(typed) => match typed.to_lowercase().as_str() {
            "h" => s.controls_shown = !s.controls_shown,
            "f" => tx.toggle_full_screen(),
            typed => match typed.parse::<usize>() {
                Ok(number) if (1..=SCENES).contains(&number) => s.choose_scene(number - 1),
                _ => return false,
            },
        },
        Key::Escape if !s.controls_shown => s.controls_shown = true,
        _ => return false,
    }
    true
}
