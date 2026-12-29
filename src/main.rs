#![forbid(unsafe_code)]

mod app;
mod audio;
mod controls;
mod history;
mod routing;
mod scenes;
#[cfg(test)]
mod tests;
mod view;

use app::State;
use audio::Source;
use rune::prefs::Prefs;
use rune::{App, AppSpec};

fn init() -> State {
    State::new(if rune::is_headless() {
        Prefs::memory()
    } else {
        Prefs::open(app::APP_ID)
    })
}

fn demo(s: &mut State, scene: usize) {
    s.choose_source(Source::DemoBeat);
    s.choose_scene(scene);
}

fn main() {
    rune::set_app_id(app::APP_ID);
    App::new(AppSpec::<State> {
        min_size: Some((760.0, 700.0)),
        poll: Some(app::poll),
        on_key: Some(app::on_key),
        // Named states for `--snap`, `--video` and the other headless flags.
        scenes: &[
            ("strings", |s| demo(s, 0)),
            ("halo", |s| demo(s, 1)),
            ("tunnel", |s| demo(s, 2)),
            ("ridge", |s| demo(s, 3)),
            ("seeds", |s| demo(s, 4)),
            ("rain", |s| demo(s, 5)),
            ("show", |s| {
                demo(s, 1);
                s.controls_shown = false;
            }),
        ],
        ..AppSpec::new("Afterglow", (1280.0, 780.0), init, view::view)
    })
    // Compiled up front, so the first switch to a scene is as quick as the rest.
    .prewarm_shaders(scenes::shaders())
    .on_quit(|s: &mut State, _| s.save())
    .run();
}
