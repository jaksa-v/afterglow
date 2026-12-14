// Tunnel: a flight through a lit grid.
// Controls: Speed (phase), Twist, Lights, Glow.

const SIDES: f32 = 14.0;
const CELLS: f32 = 160.0;

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = centered(in.uv);
    let twist = (control(1u) - 0.5) * 2.2;
    let lights = control(2u);
    let glow = control(3u);

    let radius = max(length(p), 0.012);
    let depth = 0.75 / radius;
    let around = (atan2(p.y, p.x) / TAU + 0.5 + twist * 0.12 * depth) * SIDES + 0.5 * SIDES;
    let along = depth * 1.6 + steps(CELLS);
    let grid = vec2<f32>(around, along);

    // Lines keep their width on screen, so the far end stays clean instead of shimmering.
    let width = vec2<f32>(SIDES / (TAU * radius), 1.2 / (radius * radius)) / (0.5 * min(u_rune.pixel_size.x, u_rune.pixel_size.y));
    let to_line = 0.5 - abs(fract(grid) - 0.5);
    let core = 1.0 - smoothstep(vec2<f32>(0.0), width * 1.6 + 0.012, to_line);
    let halo = exp(-to_line * (15.0 - 9.0 * glow));
    let fog = exp(-depth * 0.17) * smoothstep(0.03, 0.22, radius);

    let cell = floor(grid);
    let id = vec2<f32>(cell.x - SIDES * floor(cell.x / SIDES), cell.y - CELLS * floor(cell.y / CELLS));
    let dice = hash(id + 3.7);
    let lit = smoothstep(1.0 - 0.75 * lights, 1.06 - 0.75 * lights, dice + 0.03);
    let inside = smoothstep(0.02, 0.16, to_line.x) * smoothstep(0.02, 0.16, to_line.y);

    let lime = vec3<f32>(0.3, 0.9, 0.015);
    let coral = vec3<f32>(1.0, 0.07, 0.03);
    var light = lime * max(core.x, core.y) * (0.14 + 0.8 * glow);
    light += lime * max(halo.x, halo.y) * (0.006 + 0.09 * glow);
    light += mix(lime, coral, step(0.55, hash(id + 91.1))) * lit * inside * (0.25 + 1.0 * glow);
    light *= fog;
    light += vec3<f32>(0.3, 0.8, 0.06) * exp(-radius * 16.0) * (0.05 + 1.6 * glow * glow);
    return finish(light + vec3<f32>(0.0004, 0.0012, 0.001), in.pos.xy);
}
