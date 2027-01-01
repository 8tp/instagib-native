// Stone over everything somebody is and wears, which breaks off (`game/intros/defs/statue.ts`). Put into
// the shaders of robots and guns for the intros: `lamp_at` is then its colour and how rough it is, and
// `line` the light in its cracks and how far they are, 0 whole and 1 all off.

fn stone_chance(at: vec3f) -> vec3f {
    var p = fract(at * vec3f(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

// How near the seam between two pieces, and which piece this is.
fn stone_cell(p: vec3f) -> vec2f {
    let i = floor(p);
    let f = fract(p);
    var id = vec3f(0.0);
    var a = 9.0;
    var b = 9.0;
    for (var n = 0; n < 27; n++) {
        let g = vec3f(f32(n % 3), f32((n / 3) % 3), f32(n / 9)) - 1.0;
        let o = g + stone_chance(i + g) - f;
        let d = dot(o, o);
        if d < a {
            b = a;
            a = d;
            id = i + g;
        } else if d < b {
            b = d;
        }
    }
    return vec2f(sqrt(b) - sqrt(a), stone_chance(id + 7.0).x);
}

fn in_stone(rest: vec3f, normal: vec3f, pixel: vec2f) -> vec4f {
    let eye = normalize(frame.eye.xyz - rest);
    let out = normalize(normal);
    let front = dot(out, eye) > 0.0;
    let n = select(-out, out, front);
    let go = frame.line.w;
    let w = rest + 0.05 * sin(rest.yzx * 9.0);
    let big = stone_cell(w * 5.5);
    let small = stone_cell(w * 13.0);
    let vein = sin(rest.x * 9.0 + 4.0 * sin(rest.y * 5.0 + rest.z * 7.0));
    let color = frame.lamp_at.rgb * mix(0.8, 1.05, smoothstep(-1.0, -0.2, vein)) * (0.93 + 0.1 * small.y);
    let s = surface(color, frame.lamp_at.w, 0.0, n);
    // From the heart outward.
    let here = distance(rest, vec3f(0.0, 1.95, 0.0)) * 0.75 + big.y * 0.18;
    let open = smoothstep(here, here + 0.35, go + 0.3);
    if go > here + 0.45 + small.y * 0.25 {
        discard;
    }
    let crack = (1.0 - smoothstep(0.015 + 0.02 * open, 0.05 + 0.04 * open, big.x)) * open
        + 0.5 * (1.0 - smoothstep(0.02, 0.09, small.x)) * smoothstep(0.4, 1.0, open);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(rest, n, pixel).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let strength = frame.range.w;
    let around = ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    let c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + around.diffuse + around.gloss + hemisphere(n) * s.diffuse / PI
        + frame.line.rgb * select(0.35 * open, crack, front);
    return vec4f(fogged(c, rest), 1.0);
}
