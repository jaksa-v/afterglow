// Shared by every scene. A scene reads only `turn`, `steps`, `control` and `heard`, so the same
// sound always draws the same picture.

const TAU: f32 = 6.28318530718;
// Must match PHASE_TURNS in scenes.rs.
const PHASE_TURNS: f32 = 20.0;

// An angle that goes round `n` times per phase loop. Whole numbers only: the phase wraps, and
// anything else would jump when it does.
fn turn(n: f32) -> f32 {
    return rune_param(0u) * n / PHASE_TURNS;
}

// A distance that grows by `n` per phase loop. Wrap it with period `n` (or a divisor of it).
fn steps(n: f32) -> f32 {
    return rune_param(0u) / (TAU * PHASE_TURNS) * n;
}

fn control(i: u32) -> f32 {
    return rune_param(1u + i);
}

// How many columns of sound pass per phase loop, as in history.rs. At the usual speeds that is
// about 60 a second.
const COLUMNS: f32 = 7560.0;
const REMEMBERED: f32 = 256.0;
const BANDS: f32 = 32.0;

// One stored value of the history. Rune's own `rune_tex0` works too, but does several times the
// work per read, and these scenes read a lot. The texture decodes sRGB, which `plain` undoes.
fn stored(column: f32, row: f32) -> vec3<f32> {
    let last = vec2<f32>(REMEMBERED, BANDS) - 1.0;
    let at = clamp(vec2<f32>(column, row), vec2<f32>(0.0), last);
    return textureLoad(t_tex0, vec2<i32>(u_rune.tex[0].atlas_uv.xy + at), 0).rgb;
}

fn plain(value: vec3<f32>) -> vec3<f32> {
    return rune_linear_to_srgb(value);
}

// What was heard `age` columns ago in one band, from 0 for the lowest to 1 for the highest:
// how loud it was, how sharply it had just risen, and the loudness without corners.
fn heard(age: f32, band: f32) -> vec3<f32> {
    let at = vec2<f32>(max(age - rune_param(5u), 0.0), clamp(band, 0.0, 1.0) * (BANDS - 1.0));
    let first = floor(at);
    let between = at - first;
    let low = mix(stored(first.x, first.y), stored(first.x + 1.0, first.y), between.x);
    let high = mix(stored(first.x, first.y + 1.0), stored(first.x + 1.0, first.y + 1.0), between.x);
    return plain(mix(low, high, between.y));
}

// 1 for what was just heard, down to 0 for what is about to be forgotten.
fn memory(age: f32) -> f32 {
    return 1.0 - smoothstep(0.55 * REMEMBERED, REMEMBERED - 2.0, age);
}

// The centre is 0, and the shorter side of the window runs from -1 to 1.
fn centered(uv: vec2<f32>) -> vec2<f32> {
    let size = max(u_rune.size, vec2<f32>(1.0));
    return (uv * 2.0 - 1.0) * size / min(size.x, size.y);
}

fn circle(angle: f32) -> vec2<f32> {
    return vec2<f32>(cos(angle), sin(angle));
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), s.x);
    let bottom = mix(hash(cell + vec2<f32>(0.0, 1.0)), hash(cell + vec2<f32>(1.0, 1.0)), s.x);
    return mix(top, bottom, s.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * noise(q);
        // Turning each octave hides the noise grid.
        q = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * q + 17.3;
        amplitude *= 0.5;
    }
    return sum;
}

// Rolls bright light off softly instead of clipping it, and dithers away banding.
fn finish(light: vec3<f32>, pixel: vec2<f32>) -> vec4<f32> {
    let film = 1.0 - exp(-max(light, vec3<f32>(0.0)));
    let dither = (hash(pixel) - 0.5) / 255.0;
    return rune_from_srgb(vec4<f32>(pow(film, vec3<f32>(1.0 / 2.2)) + dither, 1.0));
}
