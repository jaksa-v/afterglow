// Strings: a sheet of fine threads, swaying and twisting across the width of the screen.
// Controls: Flow (phase), Sway, Twist, Glow.

const THREADS: i32 = 22;

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv);
    let sway = 0.12 + 0.75 * control(1u);
    let twist = control(2u);
    let glow = control(3u);
    let blue = vec3<f32>(0.1, 0.32, 1.0);
    let rose = vec3<f32>(1.0, 0.1, 0.3);

    var light = vec3<f32>(0.0);
    for (var n = 0; n < THREADS; n++) {
        let t = f32(n) / f32(THREADS - 1) - 0.5;
        let a = 1.15 * p.x + turn(6.0) + t * (0.5 + 2.4 * twist);
        let b = 2.3 * p.x - turn(9.0) + t * (0.8 + 4.2 * twist);
        // Where this passes through zero the sheet turns over and the threads meet.
        let c = 0.8 * p.x + turn(4.0) + 1.1;
        let fan = 0.3 + 0.5 * twist;
        let y = sway * (0.6 * sin(a) + 0.26 * sin(b)) + t * fan * sin(c);
        let slope = sway * (0.69 * cos(a) + 0.598 * cos(b)) + t * fan * 0.8 * cos(c);
        // Dividing by the slope keeps a thread as thin on a steep stretch as on a flat one.
        let d = abs(p.y - y) / sqrt(1.0 + slope * slope);

        // Squared, so that the light of so many threads doesn't add up to a fog between them.
        let near = 0.0032 / (d + 0.0028);
        let core = near * near;
        let haze = exp(-d * (30.0 - 14.0 * glow)) * (0.004 + 0.045 * glow);
        let edge = 0.45 + 1.1 * abs(t);
        light += mix(blue, rose, smoothstep(-0.4, 0.4, t)) * (core * (0.3 + 1.0 * glow) * edge + haze);
    }
    return finish(light + vec3<f32>(0.0006, 0.0006, 0.002), in.pos.xy);
}
