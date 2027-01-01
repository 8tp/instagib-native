// Hats, masks, things on the back, capes, and what a taunt holds. What they are made of comes from
// `made/wear.wgsl`.

struct Worn {
    // The colour of its owner, or the one it was painted in; w: how much it lights up by itself
    accent: vec4f,
    // w: 1 when it was painted
    tint: vec4f,
    // The visor's light; w: 1 when all of it takes the colour of a side
    eye: vec4f,
    // Where its places begin, and its corners when it is a cape
    first: vec4u,
}

@group(1) @binding(0) var<storage, read> worn: array<Worn>;
// Three rows each: the whole thing, then its loose parts.
@group(1) @binding(1) var<storage, read> places: array<mat3x4f>;
// Where a corner of a cape is, and its normal.
@group(1) @binding(2) var<storage, read> corners: array<array<vec4f, 2>>;

var<private> which: u32;
var<private> made: vec4f;
var<private> rest: vec3f;
var<private> diffuseColor: vec4f;
var<private> glow: vec3f;
var<private> rough: f32;
var<private> metal: f32;

struct Corner {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // Whose colour it takes, and how it shines: with its roughness, metal, glow
    @location(3) made: vec4f,
    // Which of the places is its own
    @location(4) part: f32,
}

struct Cloth {
    @location(0) color: vec3f,
    @location(1) made: vec4f,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) made: vec4f,
    @location(4) rest: vec3f,
    @location(5) @interpolate(flat) which: u32,
}

fn placed(pos: vec3f, normal: vec3f, color: vec3f, make: vec4f, place: u32, one: u32) -> Out {
    let m = places[place];
    let world = vec4f(pos, 1.0) * m;
    return Out(frame.view_proj * vec4f(world, 1.0), world, vec4f(normal, 0.0) * m, color, make, pos, one);
}

@vertex
fn vertex(v: Corner, @builtin(instance_index) one: u32) -> Out {
    return placed(v.pos, v.normal, v.color, v.made, worn[one].first.x + u32(v.part + 0.5), one);
}

@vertex
fn cape(v: Cloth, @builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Out {
    let c = corners[worn[one].first.y + i];
    return placed(c[0].xyz, c[1].xyz, v.color, v.made, worn[one].first.x, one);
}

@vertex
fn shadow(v: Corner, @builtin(instance_index) one: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(vec4f(v.pos, 1.0) * places[worn[one].first.x + u32(v.part + 0.5)], 1.0);
}

@vertex
fn cape_shadow(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> @builtin(position) vec4f {
    let c = corners[worn[one].first.y + i];
    return frame.view_proj * vec4f(vec4f(c[0].xyz, 1.0) * places[worn[one].first.x], 1.0);
}

struct Line {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
}

// The line around a cape is the cape, moved eight ways.
@vertex
fn cape_line(@builtin(vertex_index) i: u32, @builtin(instance_index) copy: u32) -> Line {
    let one = worn[copy / 8u].first;
    let world = vec4f(corners[one.y + i][0].xyz, 1.0) * places[one.x];
    let turn = f32(copy % 8u) * PI / 4.0;
    // The ways are even in the picture, which is wider than high.
    let way = vec2f(cos(turn) / frame.sun_dir.w, sin(turn));
    return Line(beside(frame.view_proj * vec4f(world, 1.0), way), world);
}

@fragment
fn line_fragment(v: Line) -> @location(0) vec4f {
    return vec4f(fogged(frame.line.rgb, v.world), solid());
}

@fragment
fn fragment(v: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let n = normalize(v.normal) * select(-1.0, 1.0, front);
    which = v.which;
    made = v.made;
    rest = v.rest;
    diffuseColor = vec4f(v.color, 1.0);
    wearLooks();
    let s = surface(diffuseColor.rgb, rough, metal, n);
    let eye = normalize(frame.eye.xyz - v.world);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(v.world, n, v.at.xy).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let rim = rim_light(s, n, eye);
    let own = spot(s, n, eye, v.world);
    let strength = frame.range.w;
    var around = ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    let c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + rim.diffuse + rim.gloss + own.diffuse + own.gloss
        + pulses(s, n, v.world) + around.diffuse + around.gloss + glow;
    return vec4f(fogged(c, v.world), solid());
}
