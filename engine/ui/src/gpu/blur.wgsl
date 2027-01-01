// Dual-filter blur: shrink with a five-tap filter, grow with an eight-tap one.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
// How far apart the taps are, in x.
@group(0) @binding(2) var<uniform> spread: vec4f;

struct V {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) n: u32) -> V {
    let uv = vec2f(f32((n << 1u) & 2u), f32(n & 2u));
    return V(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, smooth_sampler, uv, 0.0).rgb;
}

@fragment
fn down(v: V) -> @location(0) vec4f {
    let h = spread.x / vec2f(textureDimensions(source));
    let corners = tap(v.uv - h) + tap(v.uv + h) + tap(v.uv + vec2f(h.x, -h.y)) + tap(v.uv - vec2f(h.x, -h.y));
    return vec4f((tap(v.uv) * 4.0 + corners) / 8.0, 1.0);
}

@fragment
fn up(v: V) -> @location(0) vec4f {
    let h = 0.5 * spread.x / vec2f(textureDimensions(source));
    let sides = tap(v.uv + vec2f(-h.x * 2.0, 0.0)) + tap(v.uv + vec2f(h.x * 2.0, 0.0))
        + tap(v.uv + vec2f(0.0, h.y * 2.0)) + tap(v.uv + vec2f(0.0, -h.y * 2.0));
    let corners = tap(v.uv - h) + tap(v.uv + h) + tap(v.uv + vec2f(h.x, -h.y)) + tap(v.uv - vec2f(h.x, -h.y));
    return vec4f((sides + corners * 2.0) / 12.0, 1.0);
}
