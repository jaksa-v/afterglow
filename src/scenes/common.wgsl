// Shared by every scene. A scene reads only `turn`, `steps` and `control`, so the same sound
// always draws the same picture.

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
