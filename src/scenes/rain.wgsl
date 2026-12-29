// Rain: every note lets go of drops at the top of the screen, low notes on the left and high
// ones on the right. They fall to the water, where the low notes also spread as ripples.
// Controls: Fall (phase), Length, Drops, Glow.

const WATER: f32 = -0.56;

// The top of the window and its half width.
fn corner() -> vec2<f32> {
    return u_rune.size / min(u_rune.size.x, u_rune.size.y);
}

// One sheet of rain, `columns` to a unit.
fn sheet(p: vec2<f32>, columns: f32, seed: f32, fall: f32, blur: f32) -> vec3<f32> {
    let drops = control(2u);
    let glow = control(3u);
    let edge = corner();

    let column = floor(p.x * columns);
    let dice = hash(vec2<f32>(column, seed));
    let band = 0.5 + 0.5 * (column + 0.5) / (columns * edge.x) + 0.05 * (hash(vec2<f32>(seed, column)) - 0.5);
    // Columns of sound since this height was the top. A few apart, so a chord isn't a flat row.
    let age = (edge.y - p.y) * fall * (0.85 + 0.4 * dice) + 9.0 * hash(vec2<f32>(column, seed + 5.0));
    let sound = heard(age, band);

    // Some columns wait for louder notes than others.
    let need = mix(0.75, 0.1, drops) * (0.35 + 0.65 * hash(vec2<f32>(column + 7.0, seed)));
    let chosen = smoothstep(need, need + 0.25, sound.x) * (0.25 + 0.75 * dice);
    // Mostly the start of a note, so a held one thins out instead of drawing a solid bar.
    let drop = chosen * (0.22 * sound.x * sound.x + 1.1 * sound.y);
    let tip = chosen * smoothstep(0.35, 0.9, sound.y);

    let nudge = 0.6 * (hash(vec2<f32>(column + 3.0, seed)) - 0.5);
    let across = abs(fract(p.x * columns) - 0.5 - nudge) / columns;
    let pixel = 2.0 / min(u_rune.pixel_size.x, u_rune.pixel_size.y);
    let thin = max(0.004 * 12.0 / columns, 0.7 * pixel) + blur;
    let line = exp(-across * across / (thin * thin));
    let haze = exp(-across * columns * 6.0) * (0.02 + 0.22 * glow);
    let warm = vec3<f32>(1.0, 0.3, 0.08);
    let aqua = vec3<f32>(0.02, 0.62, 0.6);
    let tint = mix(warm, aqua, smoothstep(0.1, 0.45, band));
    return (tint * drop * (line * (0.6 + 1.8 * glow) + haze)
        + (tint + 0.5) * tip * line * (0.3 + 1.0 * glow)) * memory(age);
}

fn rain(p: vec2<f32>, blur: f32) -> vec3<f32> {
    let fall = mix(130.0, 55.0, control(1u));
    return sheet(p, 14.0, 3.0, fall, blur) + 0.4 * sheet(p, 23.0, 17.0, fall * 1.35, blur);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * vec2<f32>(1.0, -1.0);
    let glow = control(3u);
    let below = WATER - p.y;

    // Low notes run outward along the water from the middle.
    let away = length(vec2<f32>(p.x, 3.0 * max(below, 0.0))) * 75.0;
    let swell = smoothstep(0.1, 0.9, heard(away, 0.06).y) * memory(away);

    var light: vec3<f32>;
    if below < 0.0 {
        light = rain(p, 0.0);
    } else {
        // The reflection, broken up by small waves that widen towards the viewer.
        let near = below / (0.12 + below);
        let wave = sin(below * 70.0 / (0.3 + below) + turn(20.0)) + 0.6 * sin(p.x * 5.0 + below * 38.0 - turn(13.0));
        let shake = (0.006 + 0.02 * swell) * near * wave;
        light = rain(vec2<f32>(p.x + shake, WATER + below * 1.5), 0.005 * near) * (0.42 + 0.2 * wave * near) * exp(-below * 1.8);
        light += vec3<f32>(0.6, 0.2, 0.08) * swell * swell * (0.02 + 0.12 * glow) * exp(-below * 7.0) * (0.6 + 0.4 * wave);
    }
    let shore = exp(-abs(below) * 60.0) * (0.03 + (0.1 + 0.5 * glow) * swell * swell) + exp(-abs(below) * 7.0) * (0.004 + 0.03 * glow);
    light += mix(vec3<f32>(0.03, 0.55, 0.65), vec3<f32>(1.0, 0.4, 0.15), 0.8 * swell) * shore;
    return finish(light + vec3<f32>(0.0004, 0.0012, 0.0018), in.pos.xy);
}
