// From what was painted for a screen to light, and from one size to the next.

@group(0) @binding(0) var before: texture_2d<f32>;
@group(0) @binding(1) var smooth_edge: sampler;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn all(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

// Its colours carry their alpha already, but as a screen mixes them.
@fragment
fn lay(v: Out) -> @location(0) vec4f {
    let c = textureLoad(before, vec2i(v.at.xy), 0);
    let s = c.rgb / max(c.a, 1e-4);
    let light = select(pow((s + 0.055) / 1.055, vec3f(2.4)), s / 12.92, s <= vec3f(0.04045));
    return vec4f(light * c.a, c.a);
}

@fragment
fn halve(v: Out) -> @location(0) vec4f {
    return textureSampleLevel(before, smooth_edge, v.uv, 0.0);
}
