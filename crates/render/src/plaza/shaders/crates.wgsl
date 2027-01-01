// The case of a battle, piece by piece.

struct Look {
    // w: how rough
    paints: array<vec4f, 6>,
    // x: how much of a metal
    metal: array<vec4f, 6>,
}

@group(1) @binding(0) var<storage, read> places: array<mat3x4f>;
// Of each case: its first place, and its kind.
@group(1) @binding(1) var<storage, read> which: array<vec2u>;
@group(1) @binding(2) var<storage, read> looks: array<Look>;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) @interpolate(flat) paint: vec2u,
}

@vertex
fn piece(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) own: vec2f,
    @builtin(instance_index) one: u32,
) -> Out {
    let m = places[which[one].x + u32(own.x + 0.5)];
    let world = vec4f(pos, 1.0) * m;
    let paint = vec2u(which[one].y, u32(own.y + 0.5));
    return Out(frame.view_proj * vec4f(world, 1.0), world, vec4f(normal, 0.0) * m, paint);
}

@vertex
fn piece_shadow(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) own: vec2f,
    @builtin(instance_index) one: u32,
) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(vec4f(pos, 1.0) * places[which[one].x + u32(own.x + 0.5)], 1.0);
}

@fragment
fn painted(v: Out) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let paint = looks[v.paint.x].paints[v.paint.y];
    let s = surface(paint.rgb, paint.w, looks[v.paint.x].metal[v.paint.y].x, n);
    let eye = normalize(frame.eye.xyz - v.world);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(v.world, n, v.at.xy).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let strength = frame.range.w;
    var around = ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    let c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + pulses(s, n, v.world) + around.diffuse + around.gloss;
    return vec4f(fogged(c, v.world), 1.0);
}
