//! The scenes: a shader each, the names of its controls, and a starting patch.

use std::sync::LazyLock;

use rune::ShaderSpec;

use crate::routing::{Patch, Route};

pub const CONTROLS: usize = 4;
pub const SCENES: usize = 6;

/// Phase wraps after this many turns of a circle. Shaders only use it in whole turns, so the
/// wrap is invisible and the number never grows large enough to lose precision.
const PHASE_TURNS: f32 = 20.0;
pub const PHASE_LOOP: f32 = std::f32::consts::TAU * PHASE_TURNS;

pub struct Scene {
    pub name: &'static str,
    /// The first control is always the speed: it moves the phase instead of reaching the shader
    /// directly, so a change of speed never makes the picture jump.
    pub controls: [&'static str; CONTROLS],
    pub patch: Patch,
    /// Phase per second when the speed is at 0 and at 1.
    speed: (f32, f32),
    /// Whether the shader reads what was heard over the last seconds, with `heard`.
    pub remembers: bool,
    source: &'static str,
}

impl Scene {
    pub fn speed(&self, control: f32) -> f32 {
        self.speed.0 + (self.speed.1 - self.speed.0) * control * control
    }
}

pub static ALL: [Scene; SCENES] = [
    Scene {
        name: "Strings",
        controls: ["Flow", "Pluck", "Twist", "Glow"],
        patch: [
            Route::new(0.42, [0.0, 0.1, 0.0, 0.0], 0.9),
            Route::new(0.5, [0.1, 0.0, 0.0, 0.0], 0.8),
            Route::new(0.35, [0.0, 0.2, 0.0, 0.0], 1.0),
            Route::new(0.3, [0.0, 0.1, 0.0, 0.1], 0.6),
        ],
        speed: (0.3, 2.8),
        remembers: true,
        source: include_str!("scenes/strings.wgsl"),
    },
    Scene {
        name: "Halo",
        controls: ["Spin", "Size", "Ripple", "Glow"],
        patch: [
            Route::new(0.3, [0.0, 0.3, 0.0, 0.0], 0.7),
            Route::new(0.45, [0.35, 0.0, 0.0, 0.0], 0.35),
            Route::new(0.15, [0.0, 0.5, 0.2, 0.0], 0.45),
            Route::new(0.2, [0.0, 0.0, 0.0, 0.6], 0.35),
        ],
        speed: (0.1, 6.0),
        remembers: false,
        source: include_str!("scenes/halo.wgsl"),
    },
    Scene {
        name: "Tunnel",
        controls: ["Speed", "Twist", "Lights", "Glow"],
        patch: [
            Route::new(0.4, [0.3, 0.0, 0.0, 0.0], 0.5),
            Route::new(0.55, [0.0, 0.3, 0.0, 0.0], 0.85),
            Route::new(0.15, [0.0, 0.0, 0.3, 0.45], 0.3),
            Route::new(0.2, [0.15, 0.0, 0.0, 0.45], 0.35),
        ],
        speed: (0.0, 5.0),
        remembers: false,
        source: include_str!("scenes/tunnel.wgsl"),
    },
    Scene {
        name: "Ridge",
        controls: ["Drift", "Height", "Width", "Glow"],
        patch: [
            Route::new(0.42, [0.0, 0.1, 0.0, 0.0], 0.9),
            Route::new(0.5, [0.1, 0.0, 0.0, 0.0], 0.8),
            Route::new(0.5, [0.0, 0.1, 0.0, 0.0], 1.0),
            Route::new(0.3, [0.0, 0.1, 0.0, 0.1], 0.6),
        ],
        speed: (0.3, 2.8),
        remembers: true,
        source: include_str!("scenes/ridge.wgsl"),
    },
    Scene {
        name: "Seeds",
        controls: ["Grow", "Size", "Petals", "Glow"],
        patch: [
            Route::new(0.42, [0.0, 0.1, 0.0, 0.0], 0.9),
            Route::new(0.5, [0.1, 0.0, 0.0, 0.0], 0.8),
            Route::new(0.6, [0.0, 0.2, 0.0, 0.0], 1.0),
            Route::new(0.3, [0.0, 0.1, 0.0, 0.1], 0.6),
        ],
        speed: (0.3, 2.8),
        remembers: true,
        source: include_str!("scenes/seeds.wgsl"),
    },
    Scene {
        name: "Rain",
        controls: ["Fall", "Length", "Drops", "Glow"],
        patch: [
            Route::new(0.55, [0.1, 0.0, 0.0, 0.0], 0.9),
            Route::new(0.4, [0.0, 0.1, 0.0, 0.0], 0.9),
            Route::new(0.5, [0.0, 0.0, 0.15, 0.0], 0.8),
            Route::new(0.3, [0.0, 0.1, 0.0, 0.1], 0.6),
        ],
        speed: (0.3, 2.8),
        remembers: true,
        source: include_str!("scenes/rain.wgsl"),
    },
];

static SHADERS: LazyLock<[ShaderSpec; SCENES]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        ShaderSpec::new([include_str!("scenes/common.wgsl"), ALL[i].source].join("\n"))
    })
});

pub fn shader(scene: usize) -> &'static ShaderSpec {
    &SHADERS[scene]
}

pub fn shaders() -> [ShaderSpec; SCENES] {
    SHADERS.clone()
}
