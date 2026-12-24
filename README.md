# Afterglow

Live visuals you play like an instrument. Sound moves part of the picture, your hands move the rest.

![The Ink, Halo and Tunnel scenes moving to a beat, with the control panel on the right](docs/afterglow.webp)

Built with [Rune](https://github.com/anomalyco/rune), a GPU-rendered UI framework for Rust.

## Run it

```sh
cargo run --release
```

Then play something, in Spotify or any other app. Afterglow reacts to whatever the Mac plays, and
follows it when you switch to headphones or another output. This needs macOS 14.6 or later.

macOS asks for permission the first time: to record system audio, or to use the microphone if you
choose one as the input. When you start the app from a terminal, the permission belongs to the
terminal. To give Afterglow its own, build the app:

```sh
rune bundle   # cargo install --git https://github.com/anomalyco/rune --rev <rev in Cargo.toml> rune-cli
open target/bundle/Afterglow.app
```

If you refused the prompt, macOS sends silence. Allow Afterglow in System Settings under Privacy &
Security, Screen & System Audio Recording, and reopen it.

**Demo beat** needs no permission and plays nothing aloud.

## Play it

**Ambient** is the look for a screen beside your work, and the one Afterglow starts with. The
picture swells slowly instead of hitting every beat, grows livelier when the song builds, calms
down when it drops, and stands still when the music stops. **Live** makes every hit land, for
playing to an audience. Both use the same patches.

The four meters are what Afterglow hears: **bass**, **mids**, **highs** and the **beat**. Each
scene has four controls, and the cells under a control line up with the meters.

- Drag a **fader** to set where a control rests. The bar shows where the sound has pushed it.
- Drag a **cell** sideways to set how far that sound pushes the control, up or down. Double-click to clear it.
- **Smooth** sets how slowly the push fades.

| Key | |
|---|---|
| `1` `2` `3` | Change scene |
| `A` | Switch between Ambient and Live |
| `H` | Hide or show the controls and the pointer (`Esc` also brings them back) |
| `F` | Full screen |

Your patches, scene, look and input are saved as you go.

In the Live look, bright scenes with a strong beat can flash. Warn your audience if anyone may be sensitive to that.

## How it works

Once per frame, `app::poll` runs the whole chain:

1. `audio` collects new samples from the Mac or a microphone, or from the demo beat.
2. `audio/analyzer` turns them into four levels, with automatic gain for quiet rooms.
3. `ambient` slows them down and follows how the song builds and drops, unless the look is Live.
4. `routing` mixes them into the controls, using the patch on the panel.
5. The results go to the shader as live values, so the panel is not rebuilt.

A scene sees only its controls and a phase that the first control speeds up, so the same sound
always draws the same picture.

### Add a scene

1. Write `src/scenes/<name>.wgsl` with an `fs_main`. `common.wgsl` is prepended to it.
2. Add it to `ALL` in `src/scenes.rs` with its controls and a starting patch, and raise `SCENES`.

Give `turn` and `steps` whole numbers only, or the picture jumps when the phase wraps.

## Check it

```sh
cargo test
cargo run -- --scene halo --snap halo.png --at 4     # ink, halo, tunnel, show, ambient
cargo run -- --scene show --video show.mp4 --frames 600
```

These never capture real sound.

## License

[MIT](LICENSE)
