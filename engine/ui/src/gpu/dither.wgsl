fn bayer2(p: vec2f) -> f32 {
    let q = floor(p);
    return fract(q.x * 0.5 + q.y * q.y * 0.75);
}

fn bayer8(p: vec2f) -> f32 {
    return (bayer2(p * 0.25) * 0.25 + bayer2(p * 0.5)) * 0.25 + bayer2(p);
}

fn effect(e: Effect) -> vec4f {
    let cell = max(round(e.params.x * e.scale), 1.0);
    let at = floor(e.p / cell);
    let y = 1.0 - (at.y + 0.5) * cell / e.size.y;
    let level = saturate((y - e.params.y) / max(e.params.z, 0.01) + 0.5);
    let c = select(e.a, e.b, level > bayer8(at) + 0.0078);
    return vec4f(c.rgb * c.a, c.a);
}
