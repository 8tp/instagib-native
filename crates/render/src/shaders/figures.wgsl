// The players: one body, posed by a list of bones for each, and the gun in its hand.

struct Person {
    // The colour of the armour; w: safe from shots
    color: vec4f,
    // The gun, from its own space to the world.
    gun: mat4x4f,
    charge: Charge,
    // Light from a body that is breaking; w: how burnt it is
    fate: vec4f,
}

@group(1) @binding(0) var<storage, read> people: array<Person>;
// Three rows a bone, from the resting body to the world.
@group(1) @binding(1) var<storage, read> bones: array<mat3x4f>;
@group(1) @binding(2) var<uniform> finish: Finish;

const BONES = 21u;

struct Body {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // How much it takes the player's colour, roughness, metal, glow
    @location(3) look: vec4f,
    @location(4) edge: vec3f,
    @location(5) bone: f32,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) look: vec4f,
    @location(4) edge: vec3f,
    @location(5) corner: vec3f,
    @location(6) rest_y: f32,
    @location(7) @interpolate(flat) who: u32,
}

fn posed(v: Body, who: u32) -> array<vec3f, 2> {
    let m = bones[who * BONES + u32(v.bone + 0.5)];
    return array(vec4f(v.pos, 1.0) * m, vec4f(v.normal, 0.0) * m);
}

@vertex
fn body_vertex(v: Body, @builtin(vertex_index) i: u32, @builtin(instance_index) who: u32) -> Out {
    let p = posed(v, who);
    let k = i % 3u;
    let corner = vec3f(f32(k == 0u), f32(k == 1u), f32(k == 2u));
    return Out(frame.view_proj * vec4f(p[0], 1.0), p[0], p[1], v.color, v.look, v.edge, corner, v.pos.y, who);
}

@vertex
fn body_shadow(v: Body, @builtin(instance_index) who: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(posed(v, who)[0], 1.0);
}

@fragment
fn body_fragment(v: Out) -> @location(0) vec4f {
    let d = mix(vec3f(1.0), v.corner, v.edge);
    let m = min(min(d.x, d.y), d.z);
    let w = max(fwidth(m), 1e-4);
    let to_eye = frame.eye.xyz - v.world;
    let far = length(to_eye);
    let eye = to_eye / far;
    let n = normalize(v.normal);
    let person = &people[v.who];
    let color = (*person).color.rgb;
    let plate = v.look.x;

    // Bevels catch the light, close enough to see them.
    let edge = (1.0 - smoothstep(w * 0.6, w * 1.8, m)) * (1.0 - smoothstep(6.0, 14.0, far));
    let tint = color * 1.12;
    var albedo = v.color * mix(vec3f(1.0), tint, plate);
    albedo = mix(albedo, min(albedo * 1.7 + 0.1, vec3f(1.0)), edge * 0.65);
    let burnt = (*person).fate.w;
    let alive = 1.0 - 0.85 * burnt;
    albedo *= 1.0 - 0.72 * burnt;
    let s = surface(albedo, clamp(v.look.y - edge * 0.15 + burnt * 0.3, 0.05, 1.0), v.look.z * (1.0 - 0.5 * burnt), n);

    let sun_dir = frame.sun_dir.xyz;
    let sun_color = frame.sun.rgb * sunlight(v.world, n, v.at.xy).x;
    let sun = lamp(s, n, eye, sun_dir, sun_color);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    var own = spot(s, n, eye, v.world);
    own.diffuse += pulses(s, n, v.world);
    let strength = frame.range.w;
    let soft = studio_diffuse(n) * strength;
    var around = ambient(s, n, eye, vec3f(soft), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    // Flat plates mirror a low sun with their whole face at once.
    var c = sun.diffuse + fill.diffuse + own.diffuse + min(sun.gloss + fill.gloss + own.gloss, vec3f(0.9)) + around.diffuse + around.gloss;

    // The suit's cloth.
    let cloth = vec3f(0.102, 0.122, 0.168) * (1.0 - plate) * (1.0 - step(0.5, v.look.z)) * (1.0 - step(0.01, v.look.w));
    let nv = saturate(dot(n, eye));
    c = c * (1.0 - 0.157 * cloth.b) + cloth * (saturate(dot(n, sun_dir)) * sun_color + hemisphere(n) + soft * PI) * pow(1.0 - nv, 3.0) * 0.16;

    // Lacquer over the plates.
    let coat = 0.55 * plate * (1.0 - burnt);
    var lacquer: Surface;
    lacquer.f0 = vec3f(0.04);
    lacquer.rough = 0.38;
    let shine = min(lamp(lacquer, n, eye, sun_dir, sun_color).gloss + lamp(lacquer, n, eye, frame.fill_dir.xyz, frame.fill.rgb).gloss, vec3f(0.6));
    let ab = dfg(0.38, nv);
    let mirrored = studio_gloss(n, eye, 0.38) * strength * (0.04 * ab.x + ab.y);

    // Visor: a hot core in the player's colour. Slits glow with it alone.
    let y = saturate(abs(v.rest_y - 1.656) / 0.023);
    let edge_light = color * 2.0;
    let visor = mix(edge_light * (1.0 - 0.45 * y * y), mix(color, vec3f(1.0), 0.8) * 2.6, 1.0 - smoothstep(0.08, 0.6, y));
    c += select(edge_light * v.look.w * 0.8, visor, v.look.w >= 0.95) * alive;
    c += min(color, vec3f(1.0)) * plate * 0.22 * alive;
    let rim = 1.0 - nv;
    c += mix(color, vec3f(1.0), 0.15) * 1.15 * rim * rim * (0.4 + 0.6 * rim) * 1.15 * (0.55 + 0.45 * plate) * (1.0 - burnt) * alive;
    c += (*person).fate.rgb * (edge * 1.1 + rim * rim * 1.6 + 0.22 * (1.0 - plate));

    c = c * (1.0 - coat * schlick(vec3f(0.04), nv).x) + (shine + mirrored) * coat;
    // Fresh from the spawn: a shimmer says that shots pass.
    c += (*person).color.w * vec3f(0.5, 0.8, 1.0) * rim * rim * (0.9 + 0.5 * sin(frame.eye.w * 9.0));
    return vec4f(fogged(c, v.world), 1.0);
}

struct GunOut {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) gun: vec3f,
    @location(3) gun_normal: vec3f,
    @location(4) @interpolate(flat) part_who: vec2u,
    @location(5) edge_axis: vec2f,
}

@vertex
fn gun_vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) info: vec3f, @builtin(instance_index) who: u32) -> GunOut {
    let world = people[who].gun * vec4f(pos, 1.0);
    let n = (people[who].gun * vec4f(normal, 0.0)).xyz;
    return GunOut(frame.view_proj * world, world.xyz, n, pos, normal, vec2u(u32(info.x + 0.5), who), info.yz);
}

@vertex
fn gun_shadow(@location(0) pos: vec3f, @builtin(instance_index) who: u32) -> @builtin(position) vec4f {
    return frame.view_proj * people[who].gun * vec4f(pos, 1.0);
}

@fragment
fn gun_fragment(v: GunOut) -> @location(0) vec4f {
    let px = max(length(fwidth(v.gun)), 1e-6);
    let gn = normalize(v.gun_normal);
    let n = normalize(v.normal);
    let eye = normalize(frame.eye.xyz - v.world);
    let part = i32(v.part_who.x);
    let k = gun_skin(v.gun, gn, part, v.edge_axis.x, v.edge_axis.y, abs(dot(n, eye)), px, people[v.part_who.y].charge);
    let s = surface(k.albedo * mix(1.0, k.ao, 0.55), k.rough, k.metal, n);
    let shade = sunlight(v.world, n, v.at.xy).x;
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * shade);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    var around = ambient(s, n, eye, vec3f(studio_diffuse(n) * frame.range.w), vec3f(studio_gloss(n, eye, s.rough) * frame.range.w));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    var own = spot(s, n, eye, v.world);
    own.diffuse += pulses(s, n, v.world);
    let c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + own.diffuse + own.gloss + (around.diffuse + around.gloss) * k.ao + k.emit;
    return vec4f(fogged(c, v.world), 1.0);
}
