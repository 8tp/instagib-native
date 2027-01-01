// A soft round shadow under a robot that stands on a picture (`screens/stage/places.ts`).

struct Out {
    @builtin(position) at: vec4f,
    @location(0) out: vec2f,
}

// The colour of it, rgb(30, 14, 42).
const DARK = vec3f(0.01298, 0.00439, 0.02315);

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u)) * 2.0 - 1.0;
    return Out(frame.view_proj * vec4f(p.x * 0.75, 0.0, p.y * 0.6, 1.0), p);
}

@fragment
fn fragment(v: Out) -> @location(0) vec4f {
    let r = length(v.out);
    let a = select(mix(0.34, 0.0, saturate(r * 2.0 - 1.0)), mix(0.62, 0.34, r * 2.0), r < 0.5);
    return vec4f(DARK * a, a);
}
