// What our end does to the picture of the world, while it is still light: `replay-grade.ts` and
// `swallow.ts` of the web game.

struct Numbers {
    gone: f32,
    fly: f32,
    pull: f32,
    aspect: f32,
}
@group(0) @binding(0) var<uniform> n: Numbers;
@group(1) @binding(0) var world: texture_2d<f32>;
@group(1) @binding(1) var smoothly: sampler;

struct Spot {
    @builtin(position) at: vec4f,
    // Up is up.
    @location(0) uv: vec2f,
}

@vertex fn vertex(@builtin(vertex_index) i: u32) -> Spot {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Spot(vec4f(p * 2.0 - 1.0, 0.0, 1.0), p);
}

// How bright it stays here: a dark edge while the camera flies, everything a little less.
fn light(uv: vec2f) -> f32 {
    let r = length((uv - 0.5) / vec2f(0.62, 0.68));
    return pow((1.0 - 0.28 * n.fly) * (1.0 - 0.75 * n.fly * saturate((r - 0.3) / 0.7)), 2.2);
}

@fragment fn rich(s: Spot) -> @location(0) vec4f {
    var c = textureLoad(world, vec2u(s.at.xy), 0).rgb;
    let l = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    c = mix(c, vec3f(l), 0.85 * n.gone);
    c *= mix(1.0, pow(clamp(l / 0.18, 0.05, 4.0), 0.15), n.gone);
    return vec4f(c * light(s.uv), 1.0);
}

@fragment fn plain(s: Spot) -> @location(0) vec4f {
    return vec4f(vec3f(light(s.uv)), 1.0);
}

// The whole picture is drawn into a hole in its middle, turning, and comes back out of it.
@fragment fn swallow(s: Spot) -> @location(0) vec4f {
    let p = (s.uv - 0.5) * vec2f(n.aspect, 1.0);
    let r = length(p);
    let near = exp(-r * 2.3);
    let hole = 0.2 * n.pull;
    let a = n.pull * near * near * 9.0 + n.pull * 0.5;
    let q = vec2f(cos(a) * p.x + sin(a) * p.y, cos(a) * p.y - sin(a) * p.x) * (1.0 + n.pull * (0.35 + 1.5 * near));
    let uv = q / vec2f(n.aspect, 1.0) + 0.5;
    let out = max(abs(uv - 0.5) - 0.5, vec2f(0.0));
    // Past the edge it goes on as in a mirror.
    let at = 1.0 - abs(1.0 - abs(uv));
    var c = textureSampleLevel(world, smoothly, vec2f(at.x, 1.0 - at.y), 0.0).rgb;
    let arm = 0.5 + 0.5 * sin(atan2(p.y, p.x) * 3.0 + log(r + 0.03) * 7.0 + n.pull * 5.0);
    c *= mix(1.0, 0.45 + 0.75 * arm, n.pull * (1.0 - smoothstep(0.2, 0.75, r)));
    c *= exp(-length(out) * 5.0) * smoothstep(hole * 0.55, hole * 1.5, r);
    c += vec3f(0.35, 0.2, 0.75) * n.pull * 0.35 * smoothstep(hole * 0.6, hole, r) * (1.0 - smoothstep(hole, hole * 2.2, r));
    return vec4f(c, 1.0);
}

@fragment fn copy(s: Spot) -> @location(0) vec4f {
    return textureLoad(world, vec2u(s.at.xy), 0);
}
