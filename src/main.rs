#![forbid(unsafe_code)]

mod ambient;
mod app;
mod audio;
mod controls;
mod routing;
mod scenes;
#[cfg(test)]
mod tests;
mod view;

use app::{Look, State};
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

fn demo(s: &mut State, scene: usize, look: Look) {
    s.choose_look(look);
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
            ("ink", |s| demo(s, 0, Look::Live)),
            ("halo", |s| demo(s, 1, Look::Live)),
            ("tunnel", |s| demo(s, 2, Look::Live)),
            ("show", |s| {
                demo(s, 1, Look::Live);
                s.controls_shown = false;
            }),
            ("ambient", |s| demo(s, 0, Look::Ambient)),
        ],
        ..AppSpec::new("Afterglow", (1280.0, 780.0), init, view::view)
    })
    // Compiled up front, so the first switch to a scene is as quick as the rest.
    .prewarm_shaders(scenes::shaders())
    // The projector must not go to sleep in the middle of a set.
    .keep_awake(true)
    .on_quit(|s: &mut State, _| s.save())
    .run();
}
