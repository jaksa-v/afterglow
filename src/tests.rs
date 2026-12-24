//! The app from the outside: what a performer does, and what the stage shows.

use rune::prefs::Prefs;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::{self, State};
use crate::audio::{Problem, Source};
use crate::scenes::{self, SCENES};
use crate::view::view;

const SIZE: (f32, f32) = (1280.0, 780.0);
const FRAME: f64 = 1.0 / 60.0;

fn open_with(prefs: Prefs) -> Runtime<State> {
    let mut rt = Runtime::new(State::new(prefs), view, SIZE, Env::new(true, 1.0));
    rt.poll = Some(app::poll);
    rt.on_key = Some(app::on_key);
    rt.frame(0.0);
    rt
}

fn open() -> Runtime<State> {
    open_with(Prefs::memory())
}

fn play_demo(rt: &mut Runtime<State>, seconds: f64) {
    rt.update(|s, _| s.choose_source(Source::DemoBeat));
    run(rt, seconds);
}

fn run(rt: &mut Runtime<State>, seconds: f64) {
    for _ in 0..(seconds / FRAME) as usize {
        rt.frame(FRAME);
    }
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(FRAME);
}

fn type_key(rt: &mut Runtime<State>, key: &str) {
    press(rt, Key::Text(key.into()));
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

fn drag(rt: &mut Runtime<State>, key: &str, dx: f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    rt.pointer_move(x + dx, y);
    rt.frame(FRAME);
    rt.pointer_up(x + dx, y);
    rt.frame(FRAME);
}

#[test]
fn the_number_keys_and_the_buttons_change_scene() {
    let mut rt = open();
    type_key(&mut rt, "3");
    assert_eq!(rt.state.scene, 2);
    click(&mut rt, "scene-1");
    assert_eq!(rt.state.scene, 1);
    type_key(&mut rt, "9");
    assert_eq!(rt.state.scene, 1);
}

#[test]
fn number_keys_still_work_after_using_a_fader() {
    let mut rt = open();
    drag(&mut rt, "base-0", 20.0);
    type_key(&mut rt, "2");
    assert_eq!(rt.state.scene, 1);
}

#[test]
fn the_controls_hide_and_come_back() {
    let mut rt = open();
    type_key(&mut rt, "h");
    run(&mut rt, 1.0);
    assert!(rt.find("panel").is_none());
    assert!(rt.find("stage").is_some());
    press(&mut rt, Key::Escape);
    assert!(rt.find("panel").is_some());
}

#[test]
fn only_the_first_launch_shows_the_controls() {
    let path = std::env::temp_dir().join(format!("afterglow-first-{}.json", std::process::id()));
    let mut rt = open_with(Prefs::at(&path));
    assert!(rt.find("panel").is_some());
    rt.state.save();

    let mut rt = open_with(Prefs::at(&path));
    std::fs::remove_file(&path).ok();
    assert!(rt.find("panel").is_none());
    assert!(rt.find("hint").is_none());
    type_key(&mut rt, "h");
    assert!(rt.find("panel").is_some());
}

#[test]
fn a_hint_explains_a_still_picture_until_there_was_sound() {
    let mut rt = open();
    // Tests open no real input, so keep the poll from clearing the problem.
    rt.poll = None;
    rt.update(|s, _| {
        s.controls_shown = false;
        s.problem = Some(Problem::NothingPlaying);
    });
    rt.frame(FRAME);
    assert!(rt.find("hint").is_some());
    rt.update(|s, _| s.since_sound = Some(0.0));
    rt.frame(FRAME);
    assert!(rt.find("hint").is_none());
}

#[test]
fn the_screen_stays_on_only_while_there_is_music() {
    let mut rt = open();
    run(&mut rt, 1.0);
    assert!(!rt.state.awake);
    play_demo(&mut rt, 2.0);
    assert!(rt.state.awake);
    rt.update(|s, _| s.choose_source(Source::Microphone));
    run(&mut rt, 30.0);
    assert!(rt.state.awake);
    run(&mut rt, 35.0);
    assert!(!rt.state.awake);
}

#[test]
fn dragging_a_cell_routes_a_sound_to_a_control() {
    let mut rt = open();
    assert_eq!(rt.state.patch()[0].amounts[0], 0.0);
    drag(&mut rt, "amount-0-0", 18.0);
    let routed = rt.state.patch()[0].amounts[0];
    assert!((routed - 0.5).abs() < 0.05, "{routed}");
    drag(&mut rt, "amount-0-0", -500.0);
    assert_eq!(rt.state.patch()[0].amounts[0], -1.0);
}

#[test]
fn double_clicking_a_cell_clears_it() {
    let mut rt = open();
    assert!(rt.state.patch()[3].amounts[3] > 0.0);
    click(&mut rt, "amount-3-3");
    click(&mut rt, "amount-3-3");
    assert_eq!(rt.state.patch()[3].amounts[3], 0.0);
}

#[test]
fn escape_cancels_a_drag() {
    let mut rt = open();
    let before = rt.state.patch()[1].base;
    let (x, y) = rt.find("base-1").unwrap();
    rt.pointer_down(x + 100.0, y);
    rt.frame(FRAME);
    rt.pointer_move(x + 140.0, y);
    rt.frame(FRAME);
    assert_ne!(rt.state.patch()[1].base, before);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.patch()[1].base, before);
}

#[test]
fn arrow_keys_move_a_focused_fader() {
    let mut rt = open();
    drag(&mut rt, "base-2", 0.0);
    let before = rt.state.patch()[2].base;
    press(&mut rt, Key::Right);
    assert!((rt.state.patch()[2].base - before - 0.05).abs() < 1e-5);
}

#[test]
fn reset_restores_only_the_current_scene() {
    let mut rt = open();
    drag(&mut rt, "base-0", 60.0);
    let ink = rt.state.patches[0];
    type_key(&mut rt, "2");
    drag(&mut rt, "base-0", 60.0);
    click(&mut rt, "reset");
    assert_eq!(rt.state.patches[1], scenes::ALL[1].patch);
    assert_eq!(rt.state.patches[0], ink);
}

#[test]
fn the_beat_reaches_the_stage() {
    let mut rt = open();
    type_key(&mut rt, "2");
    play_demo(&mut rt, 2.0);
    let (mut lowest, mut highest) = (1.0_f32, 0.0_f32);
    for _ in 0..60 {
        rt.frame(FRAME);
        let glow = rt.state.stage.controls.get()[3];
        (lowest, highest) = (lowest.min(glow), highest.max(glow));
    }
    assert!(
        highest - lowest > 0.3,
        "glow stayed within {lowest}..{highest}"
    );
}

#[test]
fn a_scene_that_remembers_hears_the_music() {
    let mut rt = open();
    assert!(scenes::ALL[rt.state.scene].remembers);
    play_demo(&mut rt, 2.0);
    let recent = (0..40).map(|column| rt.state.history.level(column, 0));
    assert!(recent.max() > Some(150));
}

#[test]
fn without_sound_the_controls_rest_where_the_hand_left_them() {
    let mut rt = open();
    run(&mut rt, 1.0);
    let controls = rt.state.stage.controls.get();
    for (value, route) in controls.iter().zip(rt.state.patch()) {
        assert_eq!(*value, route.base);
    }
}

#[test]
fn the_setup_survives_a_restart() {
    let path = std::env::temp_dir().join(format!("afterglow-test-{}.json", std::process::id()));
    let mut rt = open_with(Prefs::at(&path));
    rt.update(|s, _| s.choose_source(Source::DemoBeat));
    type_key(&mut rt, "3");
    drag(&mut rt, "amount-0-1", 18.0);
    run(&mut rt, 1.0);

    let restarted = State::new(Prefs::at(&path));
    std::fs::remove_file(&path).ok();
    assert_eq!(restarted.scene, 2);
    assert_eq!(restarted.patches, rt.state.patches);
    assert_eq!(*restarted.source(), Source::DemoBeat);
}

#[test]
fn a_new_setup_listens_to_the_mac() {
    assert_eq!(*open().state.source(), Source::SystemAudio);
}

#[test]
fn a_setup_from_before_the_new_scenes_keeps_its_patches() {
    let path = std::env::temp_dir().join(format!("afterglow-old-{}.json", std::process::id()));
    let mut old = scenes::ALL.each_ref().map(|scene| scene.patch);
    old[0][0].base = 0.9;
    old[1][0].base = 0.8;
    old[2][0].base = 0.7;
    // `DefaultInput` is what the oldest setups called the source.
    let setup = serde_json::json!({
        "scene": 2, "patches": &old[..3], "source": "DefaultInput",
    });
    let mut prefs = Prefs::at(&path);
    prefs.set("setup", &setup).unwrap();
    drop(prefs);

    let restarted = State::new(Prefs::at(&path));
    std::fs::remove_file(&path).ok();
    assert_eq!(*restarted.source(), Source::SystemAudio);
    assert!(!restarted.controls_shown);
    assert_eq!(restarted.scene, 2);
    assert_eq!(restarted.patches[1..3], old[1..3]);
    // The first scene is a different one now, so the patch made for the old one is not for it.
    assert_eq!(restarted.patches[0], scenes::ALL[0].patch);
}

#[test]
fn every_scene_has_a_starting_patch_in_range() {
    for scene in &scenes::ALL[..SCENES] {
        for route in scene.patch {
            assert!((0.0..=1.0).contains(&route.base) && (0.0..=1.0).contains(&route.smooth));
            assert!(
                route.amounts.iter().any(|&amount| amount != 0.0),
                "{}",
                scene.name
            );
        }
    }
}
