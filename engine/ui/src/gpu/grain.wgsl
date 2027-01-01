fn hash(p: vec2f) -> f32 {
    let q = fract(vec3f(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn effect(e: Effect) -> vec4f {
    let step = floor(e.time * e.params.x) % 64.0;
    let a = e.a.a * hash(floor(e.pos / max(floor(e.scale), 1.0)) + step * 17.0);
    return vec4f(e.a.rgb * a, a);
}
