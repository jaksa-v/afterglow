// Halo: rings of cold light that swell, ripple and split into colour.
// Controls: Spin (phase), Size, Ripple, Glow.

fn ring(radius: f32, angle: f32, i: f32, size: f32, ripple: f32) -> f32 {
    let lobes = 3.0 + i;
    let direction = select(-1.0, 1.0, i % 2.0 < 0.5);
    let wave = sin(lobes * angle + direction * turn(9.0 + 2.0 * i) + i * 1.7)
        + 0.5 * sin((2.0 * lobes + 1.0) * angle - direction * turn(13.0 + i));
    let rest = size * (0.62 + 0.075 * i);
    return abs(radius - rest - 0.13 * ripple * wave * (0.6 + 0.12 * i));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv);
    let size = 0.22 + 0.72 * control(1u);
    let ripple = control(2u);
    let glow = control(3u);
    let radius = length(p);
    let angle = atan2(p.y, p.x);

    var light = vec3<f32>(0.0);
    for (var n = 0; n < 6; n++) {
        let i = f32(n);
        // The colours drift apart as the ring ripples, like light through a lens.
        let split = 0.004 + 0.022 * ripple;
        let d = vec3<f32>(
            ring(radius + split, angle, i, size, ripple),
            ring(radius, angle, i, size, ripple),
            ring(radius - split, angle, i, size, ripple),
        );
        let core = 0.0026 / (d + 0.002);
        let haze = exp(-d * (34.0 - 18.0 * glow)) * (0.03 + 0.17 * glow);
        let tint = mix(vec3<f32>(0.16, 0.55, 1.0), vec3<f32>(1.0, 0.3, 0.12), smoothstep(3.4, 5.0, i));
        light += (core * (0.35 + 0.9 * glow) + haze) * tint * (1.0 - 0.1 * i);
    }
    let inner = exp(-radius * radius / (size * size * 0.22)) * (0.01 + 0.14 * glow * glow);
    light += vec3<f32>(0.06, 0.25, 0.7) * inner;
    return finish(light + vec3<f32>(0.0005, 0.001, 0.003), in.pos.xy);
}
