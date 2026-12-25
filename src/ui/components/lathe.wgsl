// Turns the flat rings of the dial into lathed metal, and adds the shadows of the plate and the knob.
// Parameters: center x, y; radii of the plate, the rim, the scale and the knob; size of the drawing.

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.5453);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size - vec2<f32>(rune_param(0u), rune_param(1u));
    let r = length(p);
    let plate = rune_param(2u);
    let size = rune_param(6u);
    let flat_color = rune_sample_srgb(in.uv);

    var shine = 0.3;
    var groove = 0.5;
    if (r > rune_param(3u)) {
        shine = 0.8;
        groove = 1.0;
    } else if (r > rune_param(4u)) {
        groove = 0.35;
    }
    let turned = r / size;
    let line = mix(hash(floor(turned)), hash(floor(turned * 0.31) + 7.0), 0.5) - 0.5;
    let a = atan2(p.x, -p.y);
    let light = pow(max(0.0, cos((a + 0.38) * 2.0)), 10.0) + 0.55 * pow(max(0.0, cos((a - 0.5) * 2.0)), 26.0);
    var c = flat_color.rgb * (1.0 - 0.16 * shine + line * 0.12 * groove);
    c += vec3<f32>(1.0, 0.985, 0.96) * light * shine * (0.24 + line * 0.3 * groove);
    c *= 1.0 - 0.4 * smoothstep(20.0 * size, 0.0, r - rune_param(5u));

    let shadow = 0.25 * pow(clamp(1.0 - (r - plate) / (24.0 * size), 0.0, 1.0), 2.0);
    let metal = vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * flat_color.a, flat_color.a);
    let dark = vec4<f32>(vec3<f32>(0.153), 1.0) * shadow * (1.0 - flat_color.a);
    let all = metal + dark;
    return rune_from_srgb(vec4<f32>(all.rgb / max(all.a, 0.001), all.a));
}
