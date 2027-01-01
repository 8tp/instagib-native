// The players: four bodies, posed by a list of bones for each. What they are made of comes from
// `made/body_skin.wgsl`.

struct Person {
    // The colour of the armour; w: safe from shots
    color: vec4f,
    // The middle of the visor; w: how much the plates light up by themselves
    core: vec4f,
    slits: vec4f,
    // w: how strong
    rim: vec4f,
    // Light from a body that is breaking; w: how burnt it is
    fate: vec4f,
    // Its dye: which, how fast, how large, and where its spots are
    dye: vec4f,
    // Roughness and metal, when not below 0
    finish: vec4f,
    // w of these three: `far`
    dye_a: vec4f,
    dye_b: vec4f,
    dye_c: vec4f,
    // What is under a hat is flat: above which height, how that falls to the front and the back, and
    // how wide it is there
    press: vec4f,
}

@group(1) @binding(0) var<storage, read> people: array<Person>;
// Three rows a bone, from the resting body to the world.
@group(1) @binding(1) var<storage, read> bones: array<mat3x4f>;

// Of a whole robot; of two arms there are more.
override BONES: u32 = 21u;
const WHOLE = 21u;
const HEAD = 5u;
// Our own arms, half a metre from our eye.
override OWN: bool = false;

var<private> who: u32;
var<private> made: vec4f;
var<private> creases: vec3f;
var<private> corner: vec3f;
var<private> rest: vec3f;
var<private> to_eye: vec3f;
var<private> seen_normal: vec3f;
var<private> diffuseColor: vec4f;
var<private> glow: vec3f;
var<private> rough: f32;
var<private> metal: f32;
var<private> coat: f32;
var<private> cloth: f32;
// The rim of somebody far away, as `FarEdge` says: how strong, whether dark, how white or black
var<private> far: vec3f;
// What comes over all light, and w: how much of that stays
var<private> ink: vec4f = vec4f(0.0, 0.0, 0.0, 1.0);

struct Body {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // How much it takes the player's colour, roughness, metal, glow
    @location(3) made: vec4f,
    // Its bone; 32, 64, 128: the sides of its triangle that are no edges of the plate
    @location(4) bits: u32,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) made: vec4f,
    @location(4) creases: vec3f,
    @location(5) corner: vec3f,
    @location(6) rest: vec3f,
    @location(7) @interpolate(flat) who: u32,
}

fn posed(v: Body, one: u32) -> array<vec3f, 2> {
    return moved(v.pos, v.normal, v.bits & 31u, one);
}

fn moved(pos: vec3f, normal: vec3f, bone: u32, one: u32) -> array<vec3f, 2> {
    var p = pos;
    if bone == HEAD && BONES == WHOLE {
        let press = people[one].press;
        let wide = length(p.xz);
        let k = mix(1.0, min(1.0, press.w / max(wide, 0.001)), smoothstep(press.x - 0.007, press.x + 0.008, p.y));
        p = vec3f(p.x * k, p.y, p.z * k);
        p.y = min(p.y, press.x - p.z * select(press.z, press.y, p.z < 0.0));
    }
    let m = bones[one * BONES + bone];
    return array(vec4f(p, 1.0) * m, vec4f(normal, 0.0) * m);
}

@vertex
fn body_vertex(v: Body, @builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Out {
    let p = posed(v, one);
    let k = i % 3u;
    let at = vec3f(f32(k == 0u), f32(k == 1u), f32(k == 2u));
    let edge = vec3f(f32((v.bits >> 5u) & 1u), f32((v.bits >> 6u) & 1u), f32((v.bits >> 7u) & 1u));
    return Out(frame.view_proj * vec4f(p[0], 1.0), p[0], p[1], v.color, v.made, edge, at, v.pos, one);
}

@vertex
fn body_shadow(v: Body, @builtin(instance_index) one: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(posed(v, one)[0], 1.0);
}

struct Line {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
}

@vertex
fn line_vertex(
    @location(0) pos: vec3f, @location(1) way: vec3f, @location(4) bone: u32, @builtin(instance_index) one: u32,
) -> Line {
    let p = moved(pos, way, bone, one);
    return Line(beside(frame.view_proj * vec4f(p[0], 1.0), (frame.view_proj * vec4f(p[1], 0.0)).xy), p[0]);
}

@fragment
fn line_fragment(v: Line) -> @location(0) vec4f {
    return vec4f(fogged(frame.line.rgb, v.world), solid());
}

// Where a dye's pattern is looked up. It is made for a whole body, where one cloud of a nebula is as
// large as a forearm; on our own arms it is finer, but for stripes.
fn patterned(rest: vec3f, dye: f32) -> vec3f {
    if !OWN || (dye > 1.5 && dye < 2.5) {
        return rest;
    }
    let middle = vec3f(0.0, 0.95, 0.0);
    return (rest - middle) * 3.2 + middle;
}

@fragment
fn body_fragment(v: Out) -> @location(0) vec4f {
    let way = frame.eye.xyz - v.world;
    let eye = normalize(way);
    let n = normalize(v.normal);
    who = v.who;
    made = v.made;
    creases = v.creases;
    corner = v.corner;
    rest = patterned(v.rest, people[who].dye.x);
    to_eye = (frame.view * vec4f(way, 0.0)).xyz;
    seen_normal = (frame.view * vec4f(n, 0.0)).xyz;
    diffuseColor = vec4f(v.color, 1.0);
    let them = &people[who];
    far = vec3f((*them).dye_a.w, (*them).dye_b.w, (*them).dye_c.w);
    bodyLooks();
    let s = surface(diffuseColor.rgb, rough, metal, n);

    let sun_dir = frame.sun_dir.xyz;
    let sun_color = frame.sun.rgb * sunlight(v.world, n, v.at.xy).x;
    let sun = lamp(s, n, eye, sun_dir, sun_color);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let edge = rim_light(s, n, eye);
    var own = spot(s, n, eye, v.world);
    own.diffuse += pulses(s, n, v.world);
    let strength = frame.range.w;
    let soft = studio_diffuse(n) * strength;
    var around = ambient(s, n, eye, vec3f(soft), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    // Flat plates mirror a low sun with their whole face at once.
    let gloss = min(sun.gloss + fill.gloss + edge.gloss + own.gloss, vec3f(0.9)) + around.gloss;

    // Lacquer over the plates.
    let nv = saturate(dot(n, eye));
    let over = 0.55 * coat;
    var lacquer: Surface;
    lacquer.f0 = vec3f(0.04);
    lacquer.rough = 0.38;
    let shine = lamp(lacquer, n, eye, sun_dir, sun_color).gloss + lamp(lacquer, n, eye, frame.fill_dir.xyz, frame.fill.rgb).gloss
        + rim_light(lacquer, n, eye).gloss;
    let ab = dfg(0.38, nv);
    let room = studio_gloss(n, eye, 0.38) * strength * (0.04 * ab.x + ab.y);
    let lacquered = (min(shine, vec3f(0.6)) + room) * over;
    let stays = kept(gloss + lacquered);

    var c = sun.diffuse + fill.diffuse + edge.diffuse + own.diffuse + around.diffuse + gloss * stays;
    // The suit's cloth.
    let fuzz = vec3f(0.102, 0.122, 0.168) * cloth;
    c = c * (1.0 - 0.157 * fuzz.b)
        + fuzz * (saturate(dot(n, sun_dir)) * sun_color + hemisphere(n) + soft * PI) * pow(1.0 - nv, 3.0) * 0.16;
    c += glow;
    c = c * (1.0 - over * schlick(vec3f(0.04), nv).x) + lacquered * stays;
    c = ink.rgb + c * ink.a;
    // Fresh from the spawn: a shimmer says that shots pass.
    let rim = 1.0 - nv;
    c += people[who].color.w * vec3f(0.5, 0.8, 1.0) * rim * rim * (0.9 + 0.5 * sin(frame.eye.w * 9.0));
    let peak = max(c.r, max(c.g, c.b));
    if OWN && peak > 0.8 {
        // Nothing on our arms may glow, whatever the sun, the lacquer or a dye does.
        c *= (0.8 + 0.45 * (1.0 - exp(-(peak - 0.8) * 1.4))) / peak;
    }
    return vec4f(fogged(c, v.world), solid());
}
