// Ridge: the front line draws the sound as it is now, low notes in the middle of each range and
// high ones between them. Every moment then rolls away as a row of mountains.
// Controls: Drift (phase), Height, Width, Glow.

const ROWS: i32 = 32;
// Columns of sound from one row to the next. COLUMNS must be a multiple of it.
const APART: f32 = 7.0;

fn depth_of(ahead: f32) -> f32 {
    return 0.98 + 0.15 * ahead;
}

// How much closer together the far rows look, which is less than they really would, to keep each
// range readable.
fn squeeze_of(ahead: f32) -> f32 {
    return 0.98 + 0.045 * ahead;
}

fn band_at(x: f32, width: f32) -> f32 {
    let along = fract(x / width + 0.5);
    // Mirrored, so that the ranges join up however far the row reaches.
    return abs(2.0 * along - 1.0);
}

// The swell between bands as a smooth curve, and its slope. Straight lines from one band to the
// next would make every summit a corner.
fn curve(age: f32, band: f32) -> vec2<f32> {
    let at = band * (BANDS - 1.0);
    let middle = round(at);
    let f = at - middle;
    // A row is one moment, so it always falls on a whole column. Mirrored at both ends, like the
    // ranges.
    let column = round(age - rune_param(5u));
    let last = BANDS - 1.0;
    let three = plain(vec3<f32>(
        stored(column, abs(middle - 1.0)).z,
        stored(column, middle).z,
        stored(column, last - abs(last - middle - 1.0)).z,
    ));
    let below = three.x;
    let here = three.y;
    let above = three.z;
    let left = 0.5 - f;
    let right = 0.5 + f;
    return vec2<f32>(
        0.5 * left * left * below + (0.75 - f * f) * here + 0.5 * right * right * above,
        (right * above - 2.0 * f * here - left * below) * (BANDS - 1.0),
    );
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * vec2<f32>(1.0, -1.0);
    let height = 0.2 + 1.3 * control(1u);
    let width = 2.4 + 2.6 * control(2u);
    let glow = control(3u);
    let ice = vec3<f32>(0.16, 0.2, 1.0);
    let pink = vec3<f32>(1.0, 0.16, 0.62);
    let pixel = 2.0 / min(u_rune.pixel_size.x, u_rune.pixel_size.y);

    let since_row = fract(steps(COLUMNS / APART));
    var light = vec3<f32>(0.0);
    // Front to back: the first row that covers this pixel hides everything behind it. Row 0 is
    // the present, and stays where it is while the others leave it.
    for (var n = 0; n < ROWS; n++) {
        let ahead = select(f32(n) - 1.0 + since_row, 0.0, n == 0);
        let depth = depth_of(ahead);
        let floor_y = 0.4 - 1.12 / depth;
        // Nothing of this row reaches so high.
        if p.y > floor_y + (height + 0.3) / depth {
            continue;
        }
        let squeeze = squeeze_of(ahead);
        let x = p.x * squeeze;
        let age = ahead * APART;
        let band = band_at(x, width);
        let sound = curve(age, band);
        let level = sound.x;
        let gentle = 1.0 - 0.35 * band;
        let h = level * level * gentle;
        let y = floor_y + height * h / depth;
        let slope = height * 2.0 * level * gentle * sound.y * 2.0 / width * squeeze / depth;
        let d = abs(p.y - y) / sqrt(1.0 + slope * slope);

        let far = ahead / f32(ROWS - 2);
        let fog = (1.0 - far) * (1.0 - 0.5 * far) * select(1.0, 1.5, n == 0);
        let line = max(0.0026 / depth, 0.6 * pixel);
        let core = 1.0 - smoothstep(line * 0.4, line * 1.7, d);
        let haze = exp(-abs(p.y - y) * depth * 11.0) * (0.01 + 0.14 * glow) * (0.25 + 1.5 * h);
        light += mix(ice, pink, smoothstep(0.08, 0.6, h)) * (core * (0.25 + 0.6 * glow + 1.2 * h) + haze) * max(fog, 0.0);
        if p.y < y {
            break;
        }
    }
    let horizon = exp(-abs(p.y - 0.2) * 5.0) * (0.004 + 0.02 * glow);
    light += vec3<f32>(0.3, 0.1, 0.8) * horizon;
    return finish(light + vec3<f32>(0.0008, 0.0006, 0.0025), in.pos.xy);
}
