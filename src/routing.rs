//! Which sounds move which controls, and by how much.

use serde::{Deserialize, Serialize};

use crate::audio::analyzer::{SIGNALS, Signals, decay};
use crate::scenes::CONTROLS;

/// The slowest release the Smooth fader reaches, in seconds.
const LONGEST_RELEASE: f32 = 1.2;

/// One control of a scene: where the hand put it, and how the sound moves it from there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    /// The resting position, `0.0..=1.0`.
    pub base: f32,
    /// How far each signal pushes the control at full level, `-1.0..=1.0`.
    pub amounts: [f32; SIGNALS],
    /// How slowly the push fades, `0.0..=1.0`.
    pub smooth: f32,
}

impl Route {
    pub const fn new(base: f32, amounts: [f32; SIGNALS], smooth: f32) -> Self {
        Self {
            base,
            amounts,
            smooth,
        }
    }
}

pub type Patch = [Route; CONTROLS];

/// Follows the sound for each control. Only the push is smoothed, so a hand on the fader is
/// always immediate.
#[derive(Default)]
pub struct Router {
    push: [f32; CONTROLS],
}

impl Router {
    pub fn step(&mut self, patch: &Patch, signals: &Signals, dt: f32) -> [f32; CONTROLS] {
        std::array::from_fn(|i| {
            let route = &patch[i];
            let target: f32 = route
                .amounts
                .iter()
                .zip(signals)
                .map(|(amount, level)| amount * level)
                .sum();
            let release = route.smooth * route.smooth * LONGEST_RELEASE;
            let growing = target.abs() > self.push[i].abs();
            let tau = if growing { release * 0.15 } else { release };
            self.push[i] = target + (self.push[i] - target) * decay(dt, tau);
            (route.base + self.push[i]).clamp(0.0, 1.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 120.0;
    const SILENCE: Signals = [0.0; SIGNALS];
    const BASS: Signals = [1.0, 0.0, 0.0, 0.0];

    fn patch(route: Route) -> Patch {
        [route; CONTROLS]
    }

    #[test]
    fn a_hand_on_the_fader_is_immediate_however_smooth_the_route() {
        let mut router = Router::default();
        router.step(&patch(Route::new(0.1, [0.0; 4], 1.0)), &SILENCE, FRAME);
        let values = router.step(&patch(Route::new(0.9, [0.0; 4], 1.0)), &SILENCE, FRAME);
        assert_eq!(values[0], 0.9);
    }

    #[test]
    fn a_signal_pushes_up_or_down_and_stays_in_range() {
        let up = Router::default().step(
            &patch(Route::new(0.5, [0.3, 0.0, 0.0, 0.0], 0.0)),
            &BASS,
            FRAME,
        );
        assert!((up[0] - 0.8).abs() < 1e-5);
        let down = Router::default().step(
            &patch(Route::new(0.5, [-0.3, 0.0, 0.0, 0.0], 0.0)),
            &BASS,
            FRAME,
        );
        assert!((down[0] - 0.2).abs() < 1e-5);
        let over = Router::default().step(
            &patch(Route::new(0.9, [1.0, 0.0, 0.0, 0.0], 0.0)),
            &BASS,
            FRAME,
        );
        assert_eq!(over[0], 1.0);
    }

    #[test]
    fn smoothing_rises_faster_than_it_falls() {
        let patch = patch(Route::new(0.0, [1.0, 0.0, 0.0, 0.0], 0.5));
        let mut router = Router::default();
        let frames_until = |router: &mut Router, signals: &Signals, done: fn(f32) -> bool| {
            (1..1_000)
                .find(|_| done(router.step(&patch, signals, FRAME)[0]))
                .unwrap()
        };
        let rise = frames_until(&mut router, &BASS, |value| value > 0.9);
        let fall = frames_until(&mut router, &SILENCE, |value| value < 0.1);
        assert!(fall > 4 * rise, "rise {rise} frames, fall {fall} frames");
    }

    #[test]
    fn smoothing_feels_the_same_at_any_frame_rate() {
        let patch = patch(Route::new(0.0, [1.0, 0.0, 0.0, 0.0], 0.7));
        let after_a_fifth = |fps: usize| {
            let mut router = Router::default();
            (0..fps / 5)
                .map(|_| router.step(&patch, &BASS, 1.0 / fps as f32)[0])
                .last()
                .unwrap()
        };
        assert!((after_a_fifth(60) - after_a_fifth(120)).abs() < 1e-3);
    }
}
