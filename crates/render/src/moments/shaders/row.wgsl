// The row of the results: the blocks everyone stands on, what they and the blocks throw on the floor
// of the map, and the paper that flies for whoever won (`row-stage.ts`, `confetti.ts`).

struct Block {
    // Its middle and its size.
    at: vec4f,
    size: vec4f,
    color: vec4f,
}

struct Flake {
    // Three rows, from the piece to the row.
    x: vec4f,
    y: vec4f,
    z: vec4f,
    color: vec4f,
}

struct Floor {
    // The colour of a shadow; w: how dark.
    ink: vec4f,
    // Left, back, width and depth of what it falls on.
    part: vec4f,
}

@group(1) @binding(0) var<storage, read> blocks: array<Block>;
@group(1) @binding(1) var<storage, read> flakes: array<Flake>;
@group(1) @binding(2) var<uniform> ground: Floor;

// Counterclockwise, from -1 to 1.
const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
);

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
}

// 1 along that axis. Written as `n[axis] = 1.0` it is no shader to Windows.
fn along(axis: u32) -> vec3f {
    return select(vec3f(0.0), vec3f(1.0), vec3u(0u, 1u, 2u) == vec3u(axis));
}

fn corner(i: u32, one: u32) -> array<vec3f, 2> {
    let face = i / 6u;
    let axis = face % 3u;
    let side = select(-1.0, 1.0, face < 3u);
    let c = CORNERS[i % 6u];
    let n = along(axis) * side;
    let p = n + along((axis + 1u) % 3u) * c.x + along((axis + 2u) % 3u) * (c.y * side);
    return array(blocks[one].at.xyz + p * 0.5 * blocks[one].size.xyz, n);
}

@vertex
fn block_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Out {
    let p = corner(i, one);
    return Out(frame.view_proj * vec4f(p[0], 1.0), p[0], p[1], blocks[one].color.rgb);
}

@vertex
fn block_shadow(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(corner(i, one)[0], 1.0);
}

@fragment
fn block_fragment(v: Out) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let eye = normalize(frame.eye.xyz - v.world);
    let s = surface(v.color, 0.95, 0.0, n);
    let key = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(v.world, n, v.at.xy).x);
    let rim = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    // (Only the podium has a third one.)
    let third = rim_light(s, n, eye);
    let strength = frame.range.w;
    let around =
        ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    let light = key.diffuse + key.gloss + rim.diffuse + rim.gloss + third.diffuse + third.gloss
        + around.diffuse + around.gloss + hemisphere(n) * s.diffuse / PI;
    return vec4f(light, 1.0);
}

struct Patch {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    // 0 to 1 over what it falls on.
    @location(1) on: vec2f,
}

@vertex
fn floor_vertex(@builtin(vertex_index) i: u32) -> Patch {
    let on = CORNERS[i] * 0.5 + 0.5;
    let p = vec3f(ground.part.x + on.x * ground.part.z, 0.01, ground.part.y + (1.0 - on.y) * ground.part.w);
    return Patch(frame.view_proj * vec4f(p, 1.0), p, on);
}

@fragment
fn floor_fragment(v: Patch) -> @location(0) vec4f {
    let a = ground.ink.a * (1.0 - sunlight(v.world, vec3f(0.0, 1.0, 0.0), v.at.xy).x);
    return vec4f(ground.ink.rgb * a, a);
}

// Without shadows: one soft dark patch under the whole row.
@fragment
fn soft_fragment(v: Patch) -> @location(0) vec4f {
    let edge = vec2f(0.8 / ground.part.z, 0.32);
    let e = smoothstep(vec2f(0.0), edge, v.on) * smoothstep(vec2f(0.0), edge, 1.0 - v.on);
    let a = ground.ink.a * e.x * e.y;
    return vec4f(ground.ink.rgb * a, a);
}

struct Scrap {
    @builtin(position) at: vec4f,
    @location(0) color: vec3f,
}

@vertex
fn flake_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Scrap {
    let f = flakes[one];
    let p = vec4f(CORNERS[i] * 0.5, 0.0, 1.0);
    return Scrap(frame.view_proj * vec4f(dot(f.x, p), dot(f.y, p), dot(f.z, p), 1.0), f.color.rgb);
}

@fragment
fn flake_fragment(v: Scrap) -> @location(0) vec4f {
    return vec4f(v.color, 1.0);
}
