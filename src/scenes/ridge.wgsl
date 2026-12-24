// Ridge: a mountain range drawn in single lines, drifting towards you.
// Controls: Drift (phase), Height, Peaks, Glow.

const ROWS: f32 = 60.0;
const SHOWN: i32 = 30;

// A row of sharp summits, rounded just enough for the line to stay smooth.
fn crest(a: f32) -> f32 {
    let s = sin(a);
    return 1.0 - sqrt(s * s + 0.004);
}

// Built from waves that fit the loop a whole number of times, so the range never has a seam.
fn ground(x: f32, row: f32, peaks: f32) -> f32 {
    let z = TAU * row / ROWS;
    let broad = 0.5 + 0.5 * sin(1.3 * x + 3.0 * z) * cos(0.7 * x - 2.0 * z + 1.0);
    let sharp = crest(2.1 * x - 5.0 * z + 1.3 * sin(0.9 * x + 4.0 * z));
    let fine = crest(5.3 * x + 7.0 * z + sin(2.0 * x));
    return broad * (0.35 + sharp * sharp * (0.4 + 0.9 * peaks) + 0.45 * fine * peaks);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * vec2<f32>(1.0, -1.0);
    let height = 0.1 + 0.95 * control(1u);
    let peaks = control(2u);
    let glow = control(3u);
    let ice = vec3<f32>(0.16, 0.2, 1.0);
    let pink = vec3<f32>(1.0, 0.16, 0.62);
    let pixel = 2.0 / min(u_rune.pixel_size.x, u_rune.pixel_size.y);

    let travelled = steps(ROWS);
    let first = floor(travelled);
    var light = vec3<f32>(0.0);
    // Front to back: the first row that covers this pixel hides everything behind it.
    for (var n = 0; n < SHOWN; n++) {
        let ahead = f32(n) + 1.0 - (travelled - first);
        let depth = 0.72 + 0.17 * ahead;
        let row = first + f32(n);
        let x = p.x * depth;
        let h = ground(x, row, peaks);
        // The nearest rows sink and dim until they are below the screen, so none ever pops out.
        let tall = height * smoothstep(0.0, 3.5, ahead);
        let y = 0.36 + (tall * h - 1.05) / depth;
        let slope = tall * (ground(x + 0.01, row, peaks) - h) / 0.01;
        let d = abs(p.y - y) / sqrt(1.0 + slope * slope);

        let far = ahead / f32(SHOWN);
        let fog = (1.0 - far) * (1.0 - far * far) * smoothstep(0.0, 1.0, ahead);
        let width = max(0.0024 / depth, 0.6 * pixel);
        let core = 1.0 - smoothstep(width * 0.4, width * 1.7, d);
        // Measured straight up and down: the slope would cut the glow off beside every summit.
        let haze = exp(-abs(p.y - y) * depth * (16.0 - 8.0 * glow)) * (0.015 + 0.22 * glow);
        let tint = mix(ice, pink, smoothstep(0.25, 0.95, h));
        light += tint * (core * (0.3 + 1.5 * glow) + haze) * fog;
        if p.y < y {
            break;
        }
    }
    let horizon = exp(-abs(p.y - 0.22) * 5.0) * (0.004 + 0.05 * glow);
    light += vec3<f32>(0.3, 0.1, 0.8) * horizon;
    return finish(light + vec3<f32>(0.0008, 0.0006, 0.0025), in.pos.xy);
}
