// Rain: threads of light falling onto still water.
// Controls: Fall (phase), Length, Drops, Glow.

const WATER: f32 = -0.52;

// One sheet of rain, `columns` to a unit. Nearer sheets are wider apart and fall faster.
fn sheet(p: vec2<f32>, columns: f32, seed: f32, blur: f32) -> vec3<f32> {
    let reach = 0.05 + 0.5 * control(1u);
    let drops = control(2u);
    let glow = control(3u);

    let column = floor(p.x * columns);
    let dice = hash(vec2<f32>(column, seed));
    // A whole number of drops per phase loop, so that nothing jumps when it wraps.
    let count = floor(30.0 + 26.0 * dice);
    let along = p.y * 0.5 + steps(count) + 7.0 * hash(vec2<f32>(seed, column + 40.0));
    let cell = floor(along);
    let id = cell - count * floor(cell / count);
    let up = along - cell;

    let chance = hash(vec2<f32>(id + 0.5, column * 1.7 + seed));
    let here = smoothstep(chance - 0.06, chance + 0.06, 0.12 + 0.8 * drops);
    let across = abs(fract(p.x * columns) - 0.5) / columns;
    let pixel = 2.0 / min(u_rune.pixel_size.x, u_rune.pixel_size.y);
    let width = max(0.0045 * 8.0 / columns, 0.7 * pixel) + blur;

    // Bright at the tip, fading up the tail. The tail ends before the next drop's tip.
    let tail = exp(-up / (0.3 * reach)) * smoothstep(0.0, 0.004 + blur, up) * smoothstep(1.0, 0.8, up);
    let tip = exp(-up * 90.0) * smoothstep(0.0, 0.004 + blur, up);
    let bloom = exp(-up / (0.3 * reach)) * smoothstep(0.0, 0.07, up) * smoothstep(1.0, 0.8, up);
    let line = exp(-across * across / (width * width));
    let haze = exp(-across * columns * 7.0) * (0.02 + 0.2 * glow);
    let aqua = vec3<f32>(0.02, 0.62, 0.6);
    let warm = vec3<f32>(1.0, 0.36, 0.12);
    let tint = mix(aqua, warm, step(0.86, hash(vec2<f32>(column + 9.0, seed))));
    return (tint * (tail * line * (0.5 + 1.6 * glow) + bloom * haze) + vec3<f32>(0.8, 0.95, 1.0) * tip * line * (0.3 + 1.2 * glow)) * here;
}

fn rain(p: vec2<f32>, blur: f32) -> vec3<f32> {
    return sheet(p, 9.0, 3.0, blur)
        + 0.5 * sheet(p * 1.5, 11.0, 17.0, blur)
        + 0.25 * sheet(p * 2.3, 13.0, 31.0, blur);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * vec2<f32>(1.0, -1.0);
    let glow = control(3u);
    let below = WATER - p.y;

    var light: vec3<f32>;
    if below < 0.0 {
        light = rain(p, 0.0);
    } else {
        // The reflection, broken up by small waves that widen towards the viewer.
        let near = below / (0.12 + below);
        let wave = sin(below * 70.0 / (0.3 + below) + turn(20.0)) + 0.6 * sin(p.x * 5.0 + below * 38.0 - turn(13.0));
        let mirrored = vec2<f32>(p.x + 0.011 * near * wave, WATER + below * 1.5);
        light = rain(mirrored, 0.005 * near) * (0.42 + 0.2 * wave * near) * exp(-below * 1.8);
    }
    let shore = exp(-abs(below) * 42.0) * (0.02 + 0.22 * glow) + exp(-abs(below) * 7.0) * (0.004 + 0.04 * glow);
    light += vec3<f32>(0.03, 0.55, 0.65) * shore;
    return finish(light + vec3<f32>(0.0004, 0.0012, 0.0018), in.pos.xy);
}
