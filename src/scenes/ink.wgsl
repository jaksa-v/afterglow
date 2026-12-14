// Ink: slow liquid folding over itself, with embers along the folds.
// Controls: Flow (phase), Fold, Ember, Glow.

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv) * 0.9;
    let fold = 0.5 + 3.2 * control(1u);
    let ember = control(2u);
    let glow = control(3u);

    let a = circle(turn(5.0));
    let b = circle(-turn(7.0));
    let q = vec2<f32>(fbm(p + a), fbm(p + vec2<f32>(5.2, 1.3) + b));
    let r = vec2<f32>(
        fbm(p + fold * q + vec2<f32>(1.7, 9.2) + 0.6 * b),
        fbm(p + fold * q + vec2<f32>(8.3, 2.8) + 0.6 * a),
    );
    let depth = fbm(p + fold * r);

    let body = smoothstep(0.22, 0.75, depth);
    let crease = pow(1.0 - abs(2.0 * r.x - 1.0), 7.0);
    // Embers catch only where two folds meet, so most of the frame stays dark.
    let heat = smoothstep(0.7 - 0.2 * ember, 0.98 - 0.2 * ember, depth * 0.7 + r.y * 0.45) * (0.25 + 0.75 * crease);

    var light = mix(vec3<f32>(0.0008, 0.003, 0.005), vec3<f32>(0.003, 0.05, 0.06), body);
    light += vec3<f32>(0.012, 0.15, 0.15) * crease * body * (0.2 + 0.9 * glow);
    // Embers burn the ink away rather than adding to it, which would turn both to milk.
    light = mix(light, mix(vec3<f32>(0.35, 0.02, 0.002), vec3<f32>(1.5, 0.42, 0.06), heat * heat) * (0.45 + 1.9 * glow), smoothstep(0.0, 0.55, heat));

    let edge = length(centered(in.uv)) * 0.55;
    return finish(light * (1.0 - 0.55 * smoothstep(0.5, 1.3, edge)), in.pos.xy);
}
