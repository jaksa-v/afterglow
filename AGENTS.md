# Afterglow

Live visuals for macOS that react to sound: a Rust app built with [Rune](https://github.com/anomalyco/rune), a GPU-rendered UI framework, with one WGSL shader per scene. The README explains how to play it, how a frame works, and how to add a scene.

## Layout

- `src/app.rs`: the state, the per-frame loop (`poll`) and the keyboard shortcuts.
- `src/audio.rs`, `src/audio/`: system audio, microphone and demo beat input, and the analyzer that turns samples into bass, mids, highs and beat.
- `src/history.rs`: the last few seconds of sound in 32 bands (from `src/audio/bands.rs`), which shaders read with `heard`.
- `src/routing.rs`: how those four signals move a scene's four controls.
- `src/scenes.rs`, `src/scenes/*.wgsl`: the scenes and their shaders. `common.wgsl` is prepended to each.
- `src/view.rs`, `src/controls.rs`: the window, the panel, and its faders, cells and buttons.
- `src/tests.rs`: tests that use the app as a performer would. Pure logic is tested beside its code.

## Check your work

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run -- --scene halo --snap target/halo.png --at 4
```

After changing a shader or the panel, take a snapshot and look at it. The scenes are `strings`, `halo`, `tunnel`, `ridge`, `seeds`, `rain` and `show` (Halo without the panel). For motion, use `--video target/show.mp4 --frames 600`. Neither captures real sound.

This needs macOS 14.6 or later, so build and test on the Mac. Tests and snapshots can't show whether live audio capture works: say so, and ask for a check by ear.

## Rules

- The same sound always draws the same picture. A shader reads only `turn`, `steps`, `control` and `heard`, never the time or a random seed.
- Pass whole numbers to `turn` and `steps`, or the picture jumps when the phase wraps. `PHASE_TURNS` has the same value in `scenes.rs` and `common.wgsl`.
- A scene's first control is its speed, and only moves the phase. Shaders use `turn` and `steps` for motion and never read `control(0u)`.
- Live values go to the shader through `Stage`. Don't rebuild the panel every frame to move the picture.
- `Setup` is saved on people's Macs. When it changes, older saved setups must still load, with a test for it.
- Tests and snapshots use the demo beat and in-memory preferences. They must never record sound or touch saved settings.
- The app never records or sends sound. `rune.toml` promises this in the macOS permission prompts.
- Controls work from the keyboard and with a screen reader. Keep that true for new ones.

## Dependencies

- `rune`, `rune-kit` and every `[patch.crates-io]` entry use the same Rune revision. Change them together.
- For Rune's API, read the source and docs of the pinned revision in `~/.cargo/git/checkouts/rune-*/` instead of guessing.
