fn effect(e: Effect) -> vec4f {
    let width = max(e.params.y * e.scale, 1.0);
    // The cut leans two down for one across.
    let x = e.p.x + e.p.y * 0.5;
    let reach = e.size.x + e.size.y * 0.5 + 2.0 * width;
    let d = abs(x + width - e.params.x * reach) / width;
    let a = e.a.a * smoothstep(1.0, 0.0, d);
    return vec4f(e.a.rgb * a, a);
}
