// The frame around a custom shader. The shader supplies
//     fn effect(e: Effect) -> vec4f      // premultiplied, sRGB-encoded

struct Effect {
    /// Pixels from the top left of the quad.
    p: vec2f,
    size: vec2f,
    /// 0..1 across the quad.
    uv: vec2f,
    /// Pixels in the target, for noise that must not swim.
    pos: vec2f,
    time: f32,
    /// Device pixels per logical pixel.
    scale: f32,
    params: vec4f,
    a: vec4f,
    b: vec4f,
}

@fragment
fn fs_effect(v: V) -> @location(0) vec4f {
    var e: Effect;
    e.p = v.p;
    e.size = v.size;
    e.uv = v.p / v.size;
    e.pos = v.pos.xy;
    e.time = v.uv.x;
    e.scale = v.uv.y;
    e.params = v.params;
    e.a = unpack4x8unorm(v.data.x);
    e.b = unpack4x8unorm(v.data.y);
    let c = effect(e) * cover(shape_distance(v.p, v.size, v.corners), ctxs[v.data.w].scale);
    return c * ctxs[v.data.w].opacity * clip_cover(v.data.w, v.pos.xy);
}
