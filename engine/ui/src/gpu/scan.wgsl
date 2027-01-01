fn effect(e: Effect) -> vec4f {
    let pitch = max(round(e.params.x * e.scale), 2.0);
    let thick = max(round(e.params.y * e.scale), 1.0);
    // Away from the edges, where one graphics card rounds up and another down.
    let y = floor(e.p.y + e.time * e.params.z * e.scale + 0.25);
    let on = select(0.0, 1.0, y - floor((y + 0.5) / pitch) * pitch < thick);
    let a = e.a.a * on;
    return vec4f(e.a.rgb * a, a);
}
