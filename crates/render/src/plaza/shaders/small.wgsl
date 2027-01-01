// Small things, each at its place and in its tint.

struct Thing {
    // Three rows
    at: mat3x4f,
    color: vec4f,
}

@group(1) @binding(0) var<storage, read> things: array<Thing>;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) color: vec3f,
}

@vertex
fn small(@location(0) pos: vec3f, @location(1) color: vec3f, @builtin(instance_index) one: u32) -> Out {
    let world = vec4f(pos, 1.0) * things[one].at;
    return Out(frame.view_proj * vec4f(world, 1.0), world, color * things[one].color.rgb);
}

@fragment
fn flat_light(v: Out) -> @location(0) vec4f {
    return vec4f(fogged(v.color, v.world), 1.0);
}
