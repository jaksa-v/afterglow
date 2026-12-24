// Strings: a sheet of threads, low notes at the bottom and high ones at the top. A note plucks
// its own threads in the middle of the screen, and the wave runs out along them to the sides.
// Controls: Flow (phase), Pluck, Twist, Glow.

const THREADS: i32 = 20;
// Columns of sound per unit of width.
const REACH: f32 = 62.0;

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * vec2<f32>(1.0, -1.0);
    let pluck = 0.1 + 0.9 * control(1u);
    let twist = control(2u);
    let glow = control(3u);
    let blue = vec3<f32>(0.1, 0.32, 1.0);
    let rose = vec3<f32>(1.0, 0.1, 0.3);

    // Rounded at the middle, so the two halves of a wave meet without a crease.
    let away = sqrt(p.x * p.x + 0.01);
    let age = (away - 0.1) * REACH;
    let outward = p.x / away;
    let kept = memory(age) * exp(-0.35 * away);

    var light = vec3<f32>(0.0);
    for (var n = 0; n < THREADS; n++) {
        let band = f32(n) / f32(THREADS - 1);
        let t = band - 0.5;
        // The sheet itself only drifts, whatever is playing.
        let a = 1.0 * p.x + turn(3.0) + 1.2 * t * twist;
        let c = 0.7 * p.x - turn(2.0) + 1.5 * t * twist;
        let fan = 1.0 - 0.75 * twist * (0.5 + 0.5 * sin(c));
        let rest = 0.13 * sin(a) + t * fan;
        let rest_slope = 0.13 * cos(a) - t * 0.75 * twist * 0.35 * cos(c);

        // A thread is thin and swings only so far, so most of them can't be seen from here.
        let widest = pluck * mix(0.42, 0.14, band) * kept;
        if abs(p.y - rest) > widest + 0.16 {
            continue;
        }
        let sound = heard(age, band);
        // Low threads swing wide and slow, high ones tight and quick. The wave moves outward with
        // the sound that made it.
        let waves = round(mix(110.0, 400.0, band));
        let ride = turn(waves) - TAU * waves / COLUMNS * age;
        let swing = widest * sound.z;
        let y = rest + swing * sin(ride);
        let slope = rest_slope - swing * cos(ride) * TAU * waves / COLUMNS * REACH * outward;
        let d = abs(p.y - y) / sqrt(1.0 + slope * slope);

        // Squared, so that the light of so many threads doesn't add up to a fog between them.
        let near = 0.0034 / (d + 0.003) * (1.0 - smoothstep(0.08, 0.16, d));
        let lit = mix(sound.x, sound.z, 0.7) * kept;
        let core = near * near * (0.12 + 0.25 * glow + (0.7 + 1.8 * glow) * lit);
        let haze = exp(-d * 26.0) * (1.0 - smoothstep(0.08, 0.16, d)) * (0.002 + (0.03 + 0.16 * glow) * sound.z * sound.z * kept);
        light += mix(blue, rose, band) * (core + haze);
    }
    return finish(light + vec3<f32>(0.0006, 0.0006, 0.002), in.pos.xy);
}
