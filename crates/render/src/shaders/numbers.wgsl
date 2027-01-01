// The numbers on the blocks of the podium (`pedestals` in `studio.ts`).

struct Number {
    // Its middle; w: how wide and high.
    at: vec4f,
    // w: which of them.
    ink: vec4f,
}

@group(1) @binding(0) var<storage, read> numbers: array<Number>;
// One under the other.
@group(1) @binding(1) var shapes: texture_2d<f32>;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) on: vec2f,
    @location(2) @interpolate(flat) ink: vec3f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Out {
    let n = numbers[one];
    // Counterclockwise: two triangles.
    let on = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u));
    let p = n.at.xyz + vec3f((on - 0.5) * n.at.w, 0.0);
    return Out(frame.view_proj * vec4f(p, 1.0), p, vec2f(on.x, (1.0 - on.y + n.ink.w) / f32(arrayLength(&numbers))), n.ink.rgb);
}

@fragment
fn fragment(v: Out) -> @location(0) vec4f {
    let n = vec3f(0.0, 0.0, 1.0);
    let eye = normalize(frame.eye.xyz - v.world);
    let s = surface(v.ink, 0.7, 0.0, n);
    let key = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let rim = rim_light(s, n, eye);
    let strength = frame.range.w;
    let around =
        ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    let light = key.diffuse + key.gloss + fill.diffuse + fill.gloss + rim.diffuse + rim.gloss + around.diffuse
        + around.gloss + hemisphere(n) * s.diffuse / PI;
    let a = textureSample(shapes, smooth_clamp, v.on).r;
    return vec4f(light * a, a);
}
