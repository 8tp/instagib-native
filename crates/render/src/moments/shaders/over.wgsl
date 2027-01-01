// What whoever got us leaves on our picture (`ui/kill-screen.css` of the web game): flat pictures, one
// over the other, in the colours of the screen.

struct Layer {
    // The corner at the top left, and from there to the right end.
    at: vec4f,
    // From the corner to the foot; how much of it there is; how it is mixed.
    down: vec4f,
    color: vec4f,
}
@group(0) @binding(0) var<storage, read> layers: array<Layer>;
@group(1) @binding(0) var art: texture_2d<f32>;
@group(1) @binding(1) var smooth_or_not: sampler;

struct Spot {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) which: u32,
}

@vertex fn vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Spot {
    let uv = vec2f(f32(i & 1u), f32(i >> 1u));
    let l = layers[which];
    let p = l.at.xy + l.at.zw * uv.x + l.down.xy * uv.y;
    return Spot(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), uv, which);
}

fn hard_light(under: vec3f, grey: f32) -> vec3f {
    return select(1.0 - 2.0 * (1.0 - grey) * (1.0 - under), 2.0 * grey * under, grey <= 0.5);
}

@fragment fn fragment(s: Spot) -> @location(0) vec4f {
    let l = layers[s.which];
    let there = l.down.z;
    let c = textureSample(art, smooth_or_not, s.uv);
    if l.down.w < 0.5 {
        return c * there;
    }
    if l.down.w < 1.5 {
        // Paint: the picture is grey, and the colour is that of whoever shot.
        let paint = mix(l.color.rgb, hard_light(l.color.rgb, c.r / max(c.a, 0.004)), c.a);
        return vec4f(paint, 1.0) * c.a * there;
    }
    // Mixed with what is under it: light where it is light, dark where it is dark.
    let keeps = select(2.0 * (1.0 - c.r), 2.0 * c.r, c.r <= 0.5);
    return vec4f(vec3f(max(2.0 * c.r - 1.0, 0.0)) * there, there * (1.0 - keeps));
}

// A blink: so dark, and nothing else.
@fragment fn blink(s: Spot) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, layers[s.which].down.z);
}
