// Seeds: points of light laid out like a sunflower. Sound starts at the centre and spreads
// outward through the seeds, low notes along some directions and high ones along others.
// Controls: Grow (phase), Size, Petals, Glow.

const GOLDEN: f32 = 2.39996322973;
const PHI: f32 = 1.61803398875;
// How many seeds are born per phase loop.
const BORN: f32 = 233.0;
const SPACING: f32 = 0.055;
// Columns of sound per unit of distance.
const REACH: f32 = 62.0;

// An angle as the nearest way round to 0.
fn wrapped(angle: f32) -> f32 {
    return angle - TAU * round(angle / TAU);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) / SPACING;
    let size = control(1u);
    let petals = control(2u);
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

    var nearest = 1e9;
    var at_seed = vec2<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let at = corner + vec2<f32>(f32(i % 3), f32(i / 3));
        let seed = at.x * f0 + at.y * f1;
        if seed + age < 0.0 {
            continue;
        }
        let place = sqrt(seed + age) * circle(seed * GOLDEN + turned);
        let d = length(p - place);
        if d < nearest {
            nearest = d;
            at_seed = place;
        }
    }

    // One petal goes from the lowest band up to the highest and back.
    let far = length(at_seed) * SPACING;
    let around = atan2(at_seed.y, at_seed.x) - turn(1.0) + 0.5 * far;
    let petal = 0.5 - 0.5 * cos(3.0 * around);
    // Near the centre every direction is close together, so there they all hear the same notes.
    let band = mix(0.25, petal * (0.25 + 0.75 * petals), smoothstep(0.05, 0.4, far));
    let sound = heard(far * REACH, band);
    let level = min(mix(sound.z, sound.x, 0.5) * (0.62 + 0.7 * sound.y), 1.0) * memory(far * REACH) * (1.0 - 0.25 * min(far, 2.0));

    let born = smoothstep(0.0, 2.0, length(at_seed) * length(at_seed));
    let swell = level * level * (3.0 - 2.0 * level);
    let dot_size = (0.07 + (0.14 + 0.62 * size) * swell) * born;
    let gold = vec3<f32>(1.0, 0.42, 0.04);
    let magenta = vec3<f32>(0.95, 0.04, 0.32);
    let violet = vec3<f32>(0.22, 0.06, 0.9);
    let tint = mix(mix(gold, magenta, smoothstep(0.0, 0.45, band)), violet, smoothstep(0.45, 1.0, band));
    let core = 1.0 - smoothstep(dot_size * 0.75, dot_size + 0.07, nearest);
    // Gone by the point where the next seed is as near.
    let reach = max(1.0 - nearest / 1.05, 0.0);
    let haze = reach * reach * (0.01 + (0.1 + 0.7 * glow) * swell);
    var light = tint * (core * (0.1 + 0.25 * glow + (0.7 + 1.6 * glow) * swell) + haze);
    let edge = length(centered(in.uv));
    light *= 1.0 - 0.5 * smoothstep(0.9, 2.2, edge);
    return finish(light + vec3<f32>(0.0016, 0.0005, 0.0012), in.pos.xy);
}
