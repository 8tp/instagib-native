// Where a wall goes on unseen. Of world/edge.rs.

struct Edge {
    near: vec4f,
    area: vec4f,
    high: vec4f,
    hits: array<vec4f, 6>,
}

@group(1) @binding(0) var<uniform> edge: Edge;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    // 1 where the wall runs along x.
    @location(1) @interpolate(flat) along: u32,
}

@vertex
fn wall(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Out {
    let corner = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u));
    let y = mix(edge.high.x, edge.high.y, corner.y);
    let p = mix(edge.area.xy, edge.area.zw, corner.x);
    let end = select(edge.area.xy, edge.area.zw, (which & 1u) == 1u);
    let world = select(vec3f(end.x, y, p.y), vec3f(p.x, y, end.y), which > 1u);
    return Out(frame.view_proj * vec4f(world, 1.0), world, u32(which > 1u));
}

@fragment
fn grid(v: Out) -> @location(0) vec4f {
    let p = v.world;
    let q = vec2f(select(p.z, p.x, v.along == 1u), p.y);
    let w = fwidth(q);
    let l = smoothstep(vec2f(0.5 - 0.02) - w, vec2f(0.5), abs(fract(q) - 0.5));
    let line = max(l.x, l.y);
    let r = distance(p, edge.near.xyz);
    var a = edge.near.w * (1.0 - smoothstep(0.6, 5.2, r))
        * (0.05 + line * (0.4 + 0.14 * sin(q.y * 2.0 - edge.high.z * 5.0)));
    for (var i = 0; i < 6; i++) {
        let h = edge.hits[i];
        if h.w >= 1.0 {
            continue;
        }
        let d = distance(p, h.xyz);
        let at = 0.25 + h.w * 2.4;
        let fade = (1.0 - h.w) * (1.0 - h.w);
        a += fade * ((1.0 - smoothstep(0.0, 0.16 + h.w * 0.2, abs(d - at))) * 0.55
            + line * (1.0 - smoothstep(at * 0.3, at, d)) * 0.5 + 1.0 - smoothstep(0.0, 0.2, d));
    }
    if a < 0.004 {
        discard;
    }
    // #bfe6ff
    return vec4f(vec3f(0.521, 0.791, 1.0) * min(a, 1.0), 1.0);
}
