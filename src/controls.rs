//! The controls on the panel. Both are sliders to the keyboard and to screen readers.

use rune::tok::{TextStyle, type_};
use rune::{Color, Cursor, Drag, El, Live, Phase, Tx, el, row, text};

use crate::app::State;

pub const INK: u32 = 0xF1EFEA;
pub const MUTED: u32 = 0x9A9B9F;
pub const PANEL: u32 = 0x121315;
pub const WELL: u32 = 0x24262A;
pub const RAISED: u32 = 0x3A3D43;
pub const FOCUS: u32 = 0x7CB8FF;

/// Bass, mids, highs and beat keep their colour everywhere they appear.
pub const SIGNAL_COLORS: [u32; 4] = [0xFF6F4E, 0xF0B93A, 0x4FC3E6, 0xE9E4D8];

const NUMBER: TextStyle = TextStyle::new(11.0, 500.0).features("'tnum' 1");
const STEP: f32 = 0.05;

pub fn rgb(hex: u32) -> Color {
    Color::srgb(hex)
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round())
}

/// A `0..=1` fader that follows the pointer. With `live`, the fill shows where the sound has
/// pushed the control and the knob stays where the hand left it.
pub fn fader(
    key: String,
    label: String,
    width: f32,
    value: f32,
    live: Option<&Live<f32>>,
    change: impl Fn(&mut State, f32) + Clone + 'static,
) -> El {
    const KNOB: f32 = 12.0;
    const TRACK: f32 = 6.0;
    const HEIGHT: f32 = 18.0;
    let travel = width - KNOB;

    let filled = el()
        .h(TRACK)
        .radius(TRACK / 2.0)
        .absolute(0.0, (HEIGHT - TRACK) / 2.0);
    let filled = match live {
        Some(live) => filled
            .w(width)
            .fill(rgb(INK).alpha(0.55))
            .origin(0.0, 0.5)
            .live_w_frac(live),
        None => filled
            .w(value * travel + KNOB / 2.0)
            .fill(rgb(INK).alpha(0.35)),
    };
    let (drag, step, limit) = (change.clone(), change.clone(), change);
    el().key(key)
        .role("slider")
        .label(label)
        .range_value(f64::from(value), 0.0, 1.0)
        .a11y_value(percent(value))
        .focus_ring(2.0, 2.0, rgb(FOCUS))
        .radius(4.0)
        .size(width, HEIGHT)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _: &mut Tx| {
            if d.phase == Phase::Down {
                d.data = value;
            }
            let at_pointer = ((d.x - KNOB / 2.0) / travel).clamp(0.0, 1.0);
            drag(s, if d.cancelled() { d.data } else { at_pointer });
        })
        .on_step(move |s: &mut State, steps, _| {
            step(s, (value + steps as f32 * STEP).clamp(0.0, 1.0))
        })
        .on_step_limit(move |s: &mut State, to_max, _| limit(s, if to_max { 1.0 } else { 0.0 }))
        .child(
            el().size(width, TRACK)
                .radius(TRACK / 2.0)
                .fill(rgb(WELL))
                .absolute(0.0, (HEIGHT - TRACK) / 2.0),
        )
        .child(filled)
        .child(
            el().size(KNOB, KNOB)
                .radius(KNOB / 2.0)
                .fill(rgb(INK))
                .absolute(value * travel, (HEIGHT - KNOB) / 2.0),
        )
}

/// How far one signal pushes one control, `-1..=1`. Drag sideways; double-click to clear.
pub fn amount(
    key: String,
    label: String,
    width: f32,
    value: f32,
    color: u32,
    change: impl Fn(&mut State, f32) + Clone + 'static,
) -> El {
    const HEIGHT: f32 = 24.0;
    let half = width / 2.0;
    let idle = value.abs() < 0.005;
    let number = if idle {
        "0".into()
    } else {
        format!("{:+}", (value * 100.0).round())
    };

    let (drag, step, limit) = (change.clone(), change.clone(), change);
    el().key(key)
        .role("slider")
        .label(label)
        .range_value(f64::from(value), -1.0, 1.0)
        .a11y_value(percent(value))
        .focus_ring(2.0, 1.0, rgb(FOCUS))
        .size(width, HEIGHT)
        .radius(5.0)
        .fill(rgb(WELL))
        .clip_rounded(5.0)
        .cursor(Cursor::ResizeEw)
        .on_drag(move |s: &mut State, d: &mut Drag, _: &mut Tx| {
            if d.phase == Phase::Down {
                d.data = value;
            }
            if d.cancelled() {
                drag(s, d.data);
            } else if d.clicks == 2 {
                drag(s, 0.0);
            } else {
                drag(s, (d.data + d.dx / half).clamp(-1.0, 1.0));
            }
        })
        .on_step(move |s: &mut State, steps, _| {
            step(s, (value + steps as f32 * STEP).clamp(-1.0, 1.0))
        })
        .on_step_limit(move |s: &mut State, to_max, _| limit(s, if to_max { 1.0 } else { -1.0 }))
        .child(
            el().size(value.abs() * half, HEIGHT)
                .fill(rgb(color).alpha(0.42))
                .absolute(half + value.min(0.0) * half, 0.0),
        )
        .child(row().size(width, HEIGHT).center().absolute(0.0, 0.0).child(
            text(number).font(NUMBER).color(if idle {
                rgb(MUTED).alpha(0.7)
            } else {
                rgb(INK)
            }),
        ))
}

/// A button, with the key that does the same thing.
pub fn button(key: String, label: &str, shortcut: Option<String>, selected: bool) -> El {
    let button = row()
        .key(key)
        .label(label)
        .focusable(true)
        .focus_ring(2.0, 1.0, rgb(FOCUS))
        .h(30.0)
        .px(10.0)
        .gap(7.0)
        .radius(7.0)
        .center()
        .cursor(Cursor::Pointer)
        .fill(rgb(if selected { RAISED } else { WELL }))
        .hover_fill(rgb(RAISED))
        .child(text(label).font(type_::LABEL).color(rgb(INK)));
    match shortcut {
        Some(shortcut) => button.child(text(shortcut).font(NUMBER).color(rgb(MUTED))),
        None => button,
    }
}
