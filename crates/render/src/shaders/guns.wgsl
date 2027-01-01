// The guns: ours, everybody else's, and those shown on a page. What the standard one is made of
// comes from `made/gun_skin.wgsl`, what makes a custom one its own from its file.

struct Finish {
    colors: array<vec4f, 9>,
    // Roughness and metal.
    surfaces: array<vec4f, 9>,
    // w: how bright a stain stays
    edge: vec4f,
    // w: the pattern
    accent: vec4f,
    accent_hot: vec4f,
    pattern_a: vec4f,
    pattern_b: vec4f,
    stains: array<vec4f, 2>,
    // Body, metal, light metal: the paints of a custom gun.
    paints: array<vec4f, 3>,
}

// One gun now.
struct GunNow {
    // Into the world of the frame.
    place: mat4x4f,
    coils: array<vec4f, 4>,
    core: vec4f,
    // w: how full
    window: vec4f,
    cap: vec4f,
    // Light of the discharge on the barrel.
    flash: vec4f,
    heat: vec4f,
    // seconds, marked coils, finish, how wide the sheen is
    info: vec4f,
    // breech, pump, trigger, prongs
    moves: vec4f,
    // How far each coil is turned.
    spin: vec4f,
    // The colour of its shots; w: the pulse of one at the muzzle
    rail: vec4f,
    // charge, firing, seconds since the shot, streak
    state: vec4f,
    // seconds of a custom gun, its phase, how many sparks it has, how bright the energy is
    pace: vec4f,
    // w: how strong
    sheen: vec4f,
    // The flare at our muzzle and how it is turned; that at theirs; how bright its lit parts are, 0: as a rule
    flare: vec4f,
}

@group(1) @binding(0) var<storage, read> guns: array<GunNow>;
@group(1) @binding(1) var<storage, read> finishes: array<Finish>;

var<private> which: u32;
var<private> wears: u32;

fn take(gun: u32) {
    which = gun;
    wears = u32(guns[gun].info.z);
}

struct Stuff {
    albedo: vec3f,
    rough: f32,
    metal: f32,
    ao: f32,
    emit: vec3f,
}

fn lit_gun(k: Stuff, n: vec3f, flat_n: vec3f, world: vec3f, pixel: vec2f) -> vec3f {
    let s = surface(k.albedo, k.rough, k.metal, flat_n);
    let eye = normalize(frame.eye.xyz - world);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(world, flat_n, pixel).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let rim = rim_light(s, n, eye);
    let own = spot(s, n, eye, world);
    let strength = frame.range.w;
    var around = ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    var gloss = sun.gloss + fill.gloss + rim.gloss + own.gloss;
    let stays = kept(gloss + around.gloss);
    // A hot sun on a bright edge stays a highlight.
    gloss = gloss * stays / (1.0 + gloss * stays * 0.9);
    return sun.diffuse + fill.diffuse + rim.diffuse + own.diffuse + pulses(s, n, world) + gloss
        + (around.diffuse + around.gloss * stays) * k.ao + k.emit;
}

// A band of light that runs along the gun of somebody on a streak.
fn sheened(c: vec3f, n: vec3f, world: vec3f) -> vec3f {
    let sheen = guns[which].sheen;
    if sheen.w <= 0.0 {
        return c;
    }
    let calm = frame.forward.w;
    let m = guns[which].place;
    let long = dot(m[2].xyz, m[2].xyz);
    let s = -dot(world - m[3].xyz, m[2].xyz) / long;
    let at = mix(mix(-0.75, 1.2, fract(frame.eye.w * 0.43)), 0.3, calm);
    let wide = guns[which].info.w;
    let d = (s - at) / wide;
    let d2 = (s - (at - 0.6)) / (wide * 1.7);
    let rim = pow(1.0 - abs(dot(n, normalize(frame.eye.xyz - world))), 2.0);
    let k = sheen.w * (exp(-d * d) * (0.55 + 0.7 * rim) + exp(-d2 * d2) * 0.3 * 0.6 + 0.25 * (0.4 + rim));
    let a = clamp(k * 1.15, 0.0, 0.8);
    let deep = dot(world - frame.eye.xyz, frame.forward.xyz);
    return c * (1.0 - a) + sheen.rgb * a * 1.05 * (1.0 - smoothstep(frame.range.x, frame.range.y, deep));
}
