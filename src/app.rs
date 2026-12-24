//! The app's state, and the loop that turns sound into movement once per frame.

use rune::prefs::Prefs;
use rune::{AudioInputDevice, Key, KeyEvent, Live, Tx, list_audio_input_devices};
use rune_kit::SelectState;
use serde::{Deserialize, Serialize};

use crate::ambient::Ambient;
use crate::audio::analyzer::{Analyzer, SIGNALS};
use crate::audio::{Input, Problem, SAMPLE_RATE, Source};
use crate::routing::{Patch, Route, Router};
use crate::scenes::{self, CONTROLS, PHASE_LOOP, SCENES};

pub const APP_ID: &str = "dev.afterglow.app";
const SETUP: &str = "setup";
const SAVE_AFTER: f32 = 0.5;
/// After a stall or a hidden window, carry on from here instead of racing to catch up.
const LONGEST_STEP: f64 = 0.1;
const SILENT_WITHOUT_SAMPLES: f32 = 1.0;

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

/// How the sound moves the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// Slow swells that follow the song, for a screen beside your work.
    #[default]
    Ambient,
    /// Every hit lands, for playing to an audience.
    Live,
}

/// What is kept between launches.
#[derive(Serialize, Deserialize)]
struct Setup {
    scene: usize,
    patches: [Patch; SCENES],
    source: Source,
    /// Missing from setups saved before there was a choice.
    #[serde(default)]
    look: Look,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            scene: 0,
            patches: std::array::from_fn(|i| scenes::ALL[i].patch),
            source: Source::default(),
            look: Look::default(),
        }
    }
}

pub struct State {
    pub scene: usize,
    pub patches: [Patch; SCENES],
    pub look: Look,
    pub controls_shown: bool,
    pub problem: Option<Problem>,
    pub devices: Vec<AudioInputDevice>,
    pub source_menu: SelectState,
    pub stage: Stage,
    input: Input,
    analyzer: Analyzer,
    unheard_for: f32,
    ambient: Ambient,
    router: Router,
    phase: f32,
    last_frame: Option<f64>,
    prefs: Prefs,
    save_in: Option<f32>,
}

impl State {
    pub fn new(prefs: Prefs) -> Self {
        let setup = prefs.get::<Setup>(SETUP).unwrap_or_default();
        Self {
            scene: setup.scene.min(SCENES - 1),
            patches: setup.patches,
            look: setup.look,
            controls_shown: true,
            problem: None,
            devices: Vec::new(),
            source_menu: SelectState::default(),
            stage: Stage::default(),
            input: Input::new(setup.source),
            analyzer: Analyzer::new(SAMPLE_RATE),
            unheard_for: 0.0,
            ambient: Ambient::default(),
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

    pub fn choose_look(&mut self, look: Look) {
        self.look = look;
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
            scene: self.scene,
            patches: self.patches,
            source: self.input.source().clone(),
            look: self.look,
        };
        if let Err(error) = self.prefs.set(SETUP, &setup) {
            eprintln!("afterglow: could not save the setup: {error:?}");
        }
    }

    /// The analyzer only moves on with new samples, so an input that went away would otherwise
    /// leave the picture running.
    fn energy(&self) -> f32 {
        if self.unheard_for > SILENT_WITHOUT_SAMPLES {
            0.0
        } else {
            self.analyzer.energy()
        }
    }

    fn step(&mut self, dt: f32) {
        let samples = self.input.read(dt);
        self.unheard_for = if samples.is_empty() {
            self.unheard_for + dt
        } else {
            0.0
        };
        self.analyzer.push(samples);
        let signals = self.analyzer.signals();
        // Kept up to date in both looks, so that switching never starts from silence.
        let swells = self.ambient.step(&signals, self.energy(), dt);
        let (moving, pace) = match self.look {
            Look::Ambient => (swells, self.ambient.pace()),
            Look::Live => (signals, 1.0),
        };
        let values = self.router.step(&self.patches[self.scene], &moving, dt);
        let speed = scenes::ALL[self.scene].speed(values[0]) * pace;
        self.phase = (self.phase + speed * dt) % PHASE_LOOP;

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

/// Runs at the start of every frame. Only a change of problem needs the view rebuilt.
pub fn poll(s: &mut State, now: f64, _: &mut Tx) -> bool {
    let elapsed = s.last_frame.replace(now).map_or(0.0, |last| now - last);
    s.step(elapsed.clamp(0.0, LONGEST_STEP) as f32);
    let problem = s.input.problem();
    let changed = problem != s.problem;
    s.problem = problem;
    changed
}

pub fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    match &event.key {
        Key::Text(typed) => match typed.to_lowercase().as_str() {
            "h" => s.controls_shown = !s.controls_shown,
            "a" => s.choose_look(match s.look {
                Look::Ambient => Look::Live,
                Look::Live => Look::Ambient,
            }),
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
