//! The window: the stage fills it, and the panel floats on top so that hiding the controls
//! never moves the picture.

use rune::tok::{TextStyle, type_};
use rune::{Color, Cursor, Cx, El, ElementShader, Transition, col, el, row, spacer, text};
use rune_kit::{Kit, Select, SelectAppearance, SelectOption};

use crate::app::{Look, State};
use crate::audio::analyzer::SIGNAL_NAMES;
use crate::audio::{Problem, Source};
use crate::controls::{INK, MUTED, PANEL, SIGNAL_COLORS, WELL, amount, button, fader, rgb};
use crate::scenes::{self, CONTROLS};

const PANEL_WIDTH: f32 = 344.0;
const PADDING: f32 = 16.0;
const WIDTH: f32 = PANEL_WIDTH - 2.0 * PADDING;
const GAP: f32 = 8.0;
const COLUMN: f32 = (WIDTH - 3.0 * GAP) / 4.0;

const SYSTEM_AUDIO: &str = "system-audio";
const MICROPHONE: &str = "microphone";
const DEMO_BEAT: &str = "demo-beat";

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let mut layer = Vec::new();
    let mut root = el().w_full().h_full().fill(Color::BLACK).child(stage(s));
    if s.controls_shown {
        root = root.child(panel(s, &mut layer));
    }
    layer.into_iter().fold(root, El::child)
}

fn stage(s: &State) -> El {
    let shader = ElementShader::new(scenes::shader(s.scene))
        .with_clock()
        .live_f32(&s.stage.phase)
        .live_vec4(&s.stage.controls);
    el().key("stage")
        .role("img")
        .label(scenes::ALL[s.scene].name)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK)
        .cursor(if s.controls_shown {
            Cursor::Default
        } else {
            Cursor::Hidden
        })
        .shader(shader)
}

fn panel(s: &State, layer: &mut Vec<El>) -> El {
    let mut panel = col()
        .key("panel")
        .pin(None, Some(12.0), Some(12.0), None)
        .w(PANEL_WIDTH)
        .padding(PADDING)
        .gap(18.0)
        .radius(14.0)
        .fill(rgb(PANEL).alpha(0.94))
        .border(1.0, rgb(INK).alpha(0.08))
        .transition(Transition::opacity())
        .child(source(s, layer))
        .child(scene_picker(s))
        .child(look_picker(s))
        .child(meters(s));
    for control in 0..CONTROLS {
        panel = panel.child(route(s, control));
    }
    panel.child(footer())
}

fn source(s: &State, layer: &mut Vec<El>) -> El {
    let mut options = vec![
        SelectOption::new(SYSTEM_AUDIO, "This Mac's sound"),
        SelectOption::new(MICROPHONE, "Default microphone"),
    ];
    options.extend(
        s.devices
            .iter()
            .map(|device| SelectOption::new(device.id(), device.name())),
    );
    // Keep the chosen device in the list while it is unplugged or not looked up yet.
    if let Source::Device { id, name } = s.source()
        && s.devices.iter().all(|device| device.id() != id)
    {
        options.push(SelectOption::new(id, name));
    }
    options.push(SelectOption::new(DEMO_BEAT, "Demo beat (silent)"));

    let current = match s.source() {
        Source::SystemAudio => SYSTEM_AUDIO,
        Source::Microphone => MICROPHONE,
        Source::Device { id, .. } => id,
        Source::DemoBeat => DEMO_BEAT,
    };
    let select = Select::options("source", &options)
        .label("Sound input")
        .appearance(SelectAppearance::Field)
        .fill()
        .current(Some(current))
        .open_state(&s.source_menu, |s: &mut State| &mut s.source_menu)
        .on_toggle(|s: &mut State| s.refresh_devices())
        .on_choose(|s: &mut State, id, _| {
            let source = match id {
                SYSTEM_AUDIO => Source::SystemAudio,
                MICROPHONE => Source::Microphone,
                DEMO_BEAT => Source::DemoBeat,
                id => match s.devices.iter().find(|device| device.id() == id) {
                    Some(device) => Source::Device {
                        id: id.into(),
                        name: device.name().into(),
                    },
                    None => return,
                },
            };
            s.choose_source(source);
        })
        .build(&Kit::neutral(true), layer);

    let block = col().w(WIDTH).gap(8.0).child(select);
    match &s.problem {
        Some(problem) => block.child(
            text(explain(problem))
                .key("problem")
                .role("alert")
                .w(WIDTH)
                .wrap()
                .font(type_::LABEL)
                .color(rgb(SIGNAL_COLORS[1])),
        ),
        None => block,
    }
}

fn explain(problem: &Problem) -> String {
    match problem {
        Problem::PermissionDenied => {
            "Afterglow can't use the microphone. Allow it in System Settings \
            under Privacy & Security, Microphone, then reopen Afterglow."
                .into()
        }
        Problem::Unavailable(name) => format!("{name} isn't available. Trying again."),
        Problem::Silent => "No sound is arriving. Check the input's level and cable.".into(),
        Problem::NothingPlaying => {
            "Play something on this Mac. If it's already playing, allow Afterglow in System \
            Settings under Privacy & Security, Screen & System Audio Recording, then reopen it."
                .into()
        }
    }
}

fn scene_picker(s: &State) -> El {
    let each = (WIDTH - GAP * (scenes::SCENES - 1) as f32) / scenes::SCENES as f32;
    (0..scenes::SCENES).fold(
        row().role("radiogroup").label("Scene").gap(GAP),
        |picker, i| {
            let name = scenes::ALL[i].name;
            picker.child(
                button(
                    format!("scene-{i}"),
                    name,
                    Some((i + 1).to_string()),
                    s.scene == i,
                )
                .role("radio")
                .checked(s.scene == i)
                .w(each)
                .on_press(move |s: &mut State| s.choose_scene(i)),
            )
        },
    )
}

fn look_picker(s: &State) -> El {
    [("Ambient", Look::Ambient), ("Live", Look::Live)]
        .into_iter()
        .fold(
            row().role("radiogroup").label("Look").gap(GAP),
            |picker, (name, look)| {
                let selected = s.look == look;
                // The key switches, so it is shown on the look it would switch to.
                let shortcut = (!selected).then(|| "A".to_string());
                picker.child(
                    button(format!("look-{name}"), name, shortcut, selected)
                        .role("radio")
                        .checked(selected)
                        .w((WIDTH - GAP) / 2.0)
                        .on_press(move |s: &mut State| s.choose_look(look)),
                )
            },
        )
}

/// The meters head the columns: what is under a meter is driven by it.
fn meters(s: &State) -> El {
    const HEIGHT: f32 = 44.0;
    (0..SIGNAL_NAMES.len()).fold(row().gap(GAP), |meters, i| {
        let level = el()
            .size(COLUMN, HEIGHT)
            .fill(rgb(SIGNAL_COLORS[i]))
            .origin(0.5, 1.0)
            .live_h_frac(&s.stage.signals[i]);
        let meter = el()
            .key(format!("meter-{i}"))
            .role("meter")
            .label(SIGNAL_NAMES[i])
            .range_value(0.0, 0.0, 1.0)
            .live_range_value(&s.stage.signals[i])
            .size(COLUMN, HEIGHT)
            .radius(5.0)
            .clip_rounded(5.0)
            .fill(rgb(WELL))
            .child(level);
        meters.child(
            col()
                .gap(6.0)
                .items_center()
                .child(meter)
                .child(text(SIGNAL_NAMES[i]).font(type_::LABEL).color(rgb(MUTED))),
        )
    })
}

fn route(s: &State, control: usize) -> El {
    let name = scenes::ALL[s.scene].controls[control];
    let route = s.patch()[control];
    let heading = row()
        .w(WIDTH)
        .center_y()
        .child(text(name).font(TextStyle::new(13.0, 600.0)).color(rgb(INK)))
        .child(spacer())
        .child(text("Smooth").font(type_::LABEL).color(rgb(MUTED)))
        .child(el().w(8.0))
        .child(fader(
            format!("smooth-{control}"),
            format!("{name} smoothing"),
            COLUMN,
            route.smooth,
            None,
            move |s, value| s.edit(control, |route| route.smooth = value),
        ));
    let base = fader(
        format!("base-{control}"),
        name.into(),
        WIDTH,
        route.base,
        Some(&s.stage.values[control]),
        move |s, value| s.edit(control, |route| route.base = value),
    );
    let amounts = (0..SIGNAL_NAMES.len()).fold(row().gap(GAP), |amounts, signal| {
        amounts.child(amount(
            format!("amount-{control}-{signal}"),
            format!("{} to {name}", SIGNAL_NAMES[signal]),
            COLUMN,
            route.amounts[signal],
            SIGNAL_COLORS[signal],
            move |s, value| s.edit(control, |route| route.amounts[signal] = value),
        ))
    });
    col().gap(5.0).child(heading).child(base).child(amounts)
}

fn footer() -> El {
    row()
        .w(WIDTH)
        .gap(GAP)
        .child(
            button("reset".into(), "Reset scene", None, false)
                .on_press(|s: &mut State| s.reset_scene()),
        )
        .child(spacer())
        .child(
            button("hide".into(), "Hide", Some("H".into()), false)
                .on_press(|s: &mut State| s.controls_shown = false),
        )
        .child(
            button("full-screen".into(), "Full screen", Some("F".into()), false)
                .on_press(|_: &mut State, tx: &mut rune::Tx| tx.toggle_full_screen()),
        )
}
