// Seeds: points of light laid out like a sunflower, opening from the centre.
// Controls: Grow (phase), Size, Ripple, Glow.

const GOLDEN: f32 = 2.39996322973;
const PHI: f32 = 1.61803398875;
// How many seeds are born per phase loop.
const BORN: f32 = 233.0;
const SPACING: f32 = 0.062;

// An angle as the nearest way round to 0.
fn wrapped(angle: f32) -> f32 {
    return angle - TAU * round(angle / TAU);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) / SPACING;
    let size = control(1u);
    let ripple = control(2u);
    let glow = control(3u);

    // Seed `n` sits at radius sqrt(n + age). As `age` grows the head opens, and the slow turn
    // lands every seed exactly on a later one when the phase wraps.
    let age = steps(BORN);
    let drift = GOLDEN - TAU * round(BORN * GOLDEN / TAU) / BORN;
    let turned = age * drift;
    let square = dot(p, p);
    let angle = atan2(p.y, p.x) - turned;

    // Neighbours on a sunflower are Fibonacci numbers apart, so the two that suit this radius
    // give a small grid to look the nearest seeds up in.
    let k = max(2.0, floor(log(sqrt(5.6 * square + 1.0) * 2.236) / log(PHI)));
    let f0 = round(pow(PHI, k) / 2.236);
    let f1 = round(pow(PHI, k + 1.0) / 2.236);
    let d0 = wrapped(f0 * GOLDEN);
    let d1 = wrapped(f1 * GOLDEN);
    let det = f0 * d1 - f1 * d0;
    let n = square - age;
    let corner = floor(vec2<f32>(n * d1 - f1 * angle, f0 * angle - n * d0) / det);

    var light = vec3<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let at = corner + vec2<f32>(f32(i % 3), f32(i / 3));
        let seed = at.x * f0 + at.y * f1;
        let grown = seed + age;
        if grown < 0.0 {
            continue;
        }
        let radius = sqrt(grown);
        let d = length(p - radius * circle(seed * GOLDEN + turned));

        let wave = 0.5 + 0.5 * sin(radius * 0.75 - turn(24.0));
        let swell = mix(0.55, wave * wave * 1.35, 0.25 + 0.75 * ripple);
        let dot_size = (0.1 + 0.42 * size) * swell * smoothstep(0.0, 2.0, grown);
        let far = radius * SPACING;
        let gold = vec3<f32>(1.0, 0.42, 0.04);
        let magenta = vec3<f32>(0.95, 0.04, 0.32);
        let violet = vec3<f32>(0.22, 0.06, 0.9);
        let tint = mix(mix(gold, magenta, smoothstep(0.1, 0.65, far)), violet, smoothstep(0.65, 1.5, far));
        let core = 1.0 - smoothstep(dot_size * 0.72, dot_size + 0.06, d);
        let haze = exp(-d * (4.2 - 1.6 * glow)) * (0.02 + 0.34 * glow);
        light += tint * (core * (0.22 + 1.5 * glow) + haze) * (0.3 + 0.9 * swell);
    }
    let edge = length(centered(in.uv));
    light *= 1.0 - 0.75 * smoothstep(0.7, 2.0, edge);
    return finish(light + vec3<f32>(0.0016, 0.0005, 0.0012), in.pos.xy);
}
