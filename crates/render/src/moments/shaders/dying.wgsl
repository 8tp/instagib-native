// A robot that burns, freezes, dissolves or is cut into slices. It is lit as a living one
// (`figures.wgsl`, whose `body_fragment` is called `body_lit` here); what is done to it is in
// `made/dying_skin.wgsl`.

struct Dying {
    // Seconds since it was hit; calm; the height above which nothing glows after half a second; how
    // whether it glows in all colours
    since: vec4f,
    // The glow of whatever eats it; w: burnt to ash
    edge: vec4f,
    // Glass; w: how much of it
    crystal: vec4f,
    // Lightning over it; w: how much
    arc: vec4f,
    // Which way it dissolves, and how much of that is chance
    way: vec4f,
    // How much is dissolved; how high it is charred; how high a slice is, and how far out they are
    cut: vec4f,
    // The way the slices slide; w: how strongly it glows in all colours
    aside: vec4f,
    // When each is gone, and how far it slides
    bands: array<vec4f, 8>,
}

@group(1) @binding(2) var<storage, read> dying: array<Dying>;

var<private> bone_of: f32;
var<private> height: f32;

struct DyingOut {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) made: vec4f,
    @location(4) creases: vec3f,
    @location(5) corner: vec3f,
    @location(6) rest: vec3f,
    @location(7) @interpolate(flat) who: u32,
    @location(8) @interpolate(flat) bone: u32,
}

fn slid(v: Body, one: u32) -> array<vec3f, 2> {
    var p = posed(v, one);
    let d = &dying[one];
    if (*d).cut.z > 0.0 {
        let band = clamp(i32(floor(v.pos.y / (*d).cut.z)), 0, 7);
        p[0] += (*d).aside.xyz * (*d).bands[band].y * (*d).cut.w;
    }
    return p;
}

@vertex
fn dying_vertex(v: Body, @builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> DyingOut {
    let p = slid(v, one);
    let k = i % 3u;
    let at = vec3f(f32(k == 0u), f32(k == 1u), f32(k == 2u));
    let edge = vec3f(f32((v.bits >> 5u) & 1u), f32((v.bits >> 6u) & 1u), f32((v.bits >> 7u) & 1u));
    return DyingOut(frame.view_proj * vec4f(p[0], 1.0), p[0], p[1], v.color, v.made, edge, at, v.pos, one, v.bits & 31u);
}

@vertex
fn dying_shadow(v: Body, @builtin(instance_index) one: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(slid(v, one)[0], 1.0);
}

@fragment
fn dying_fragment(v: DyingOut) -> @location(0) vec4f {
    bone_of = f32(v.bone);
    height = v.world.y;
    return body_lit(Out(v.at, v.world, v.normal, v.color, v.made, v.creases, v.corner, v.rest, v.who));
}
